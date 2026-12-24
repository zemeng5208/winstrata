//! 进程和安全插件共用分块边界。只保留正在处理的一次请求，末帧、失败或取消时清除。
use std::mem;

use winstrata_protocols::process_modules::MAX_TRANSFER;

const MAX_SCOPE: usize = 64 * 1024;

#[derive(Default)]
pub struct Transfer {
    scope: String,
    result: String,
    offset: usize,
}

impl Transfer {
    pub fn respond(
        &mut self,
        command: &str,
        measure: impl FnOnce(&str, String) -> Result<String, &'static str>,
    ) -> Result<String, &'static str> {
        let result = self.step(command, measure);
        if result.is_err() { *self = Self::default(); }
        result
    }

    fn step(
        &mut self,
        command: &str,
        measure: impl FnOnce(&str, String) -> Result<String, &'static str>,
    ) -> Result<String, &'static str> {
        if command == "clear" {
            *self = Self::default();
            return Ok("cleared".to_owned());
        }
        if let Some(chunk) = command.strip_prefix("scope/") {
            if chunk.is_empty() || self.scope.len() + chunk.len() > MAX_SCOPE || !self.result.is_empty() {
                return Err("invalid_input");
            }
            self.scope.push_str(chunk);
            return Ok("accepted".to_owned());
        }
        if command == "next" {
            if self.result.is_empty() { return Err("missing"); }
        } else {
            if !self.result.is_empty() { return Err("invalid_input"); }
            self.result = measure(command, mem::take(&mut self.scope))?;
            if self.result.len() > MAX_TRANSFER { return Err("resource_limit"); }
        }

        // 每帧保留一个字节区分续页与末页。末页发出后不留历史游标。
        let end = self.result.floor_char_boundary(self.offset + 1023);
        let more = end < self.result.len();
        let mut part = String::from(if more { "+" } else { "=" });
        part.push_str(&self.result[self.offset..end]);
        if more {
            self.offset = end;
        } else {
            *self = Self::default();
        }
        Ok(part)
    }
}
