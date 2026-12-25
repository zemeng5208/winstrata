//! 一次读取 Pulse 已发布帧和已附着队列。健康检查不写报告，限额预览不更改调节状态。

use std::collections::BTreeMap;
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;

use super::{PULSE_PLUGIN, PluginError, PluginHost, Subscription, budget, check_time, denied, health, invalid};
use crate::plugins::{pulse_frame, unix_ns};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcePreview {
    pub source_pid: u32,
    pub health_pid: u32,
    pub budget_pid: u32,
    pub requests: usize,
    pub sequence: String,
    pub sampled_ns: String,
    pub checked_ns: String,
    pub health: BTreeMap<String, String>,
    pub budget: BTreeMap<String, String>,
}

// 只暴露数值和既定状态，不将原始响应、插件目标或未核验字段传入页面。
fn fields(input: &str) -> Result<BTreeMap<&str, &str>, PluginError> {
    let mut result = BTreeMap::new();
    for token in input.split(' ') {
        let (name, value) = token.split_once('=').ok_or_else(invalid)?;
        if value.is_empty() || name.is_empty() || result.insert(name, value).is_some() {
            return Err(invalid());
        }
    }
    Ok(result)
}

fn select(
    input: &BTreeMap<&str, &str>, keys: &[&str], absent: bool,
) -> Result<BTreeMap<String, String>, PluginError> {
    keys.iter().map(|&name| {
        let value = *input.get(name).ok_or_else(invalid)?;
        if !(absent && value == "absent") && value.parse::<u64>().ok().is_none_or(|n| n.to_string() != value) {
            return Err(invalid());
        }
        Ok((name.to_owned(), value.to_owned()))
    }).collect()
}

fn measurements(rows: &[Value]) -> Result<(usize, usize, String), PluginError> {
    let measured = rows.iter().filter(|row| row["status"] == "measured").count();
    let cached = rows.iter().filter(|row| row["status"] == "cached").count();
    let read = |id: &str| rows.iter().find(|r| r["id"] == id && r["status"] == "measured")
        .map(|row| row["value"].as_u64().ok_or_else(invalid)).transpose();
    let memory = match (read("memory.used.bytes")?, read("memory.total.bytes")?) {
        (Some(used), Some(total)) if total > 0 && used <= total => format!("{used},{total}"),
        (Some(_), Some(_)) => return Err(invalid()),
        _ => "absent".to_owned(),
    };
    Ok((measured, cached, memory))
}

impl PluginHost {
    pub(super) fn resource_access(&mut self, ids: [u32; 3]) -> Result<Subscription, PluginError> {
        self.trust_access(false)?;
        self.reap_activity_providers()?;
        let scope = self.trust_scope()?;
        let saved = crate::onboarding::read_at(&self.trust_storage.user)?;
        if !self.trust_storage.host_restricted || !saved.complete
            || scope != self.collection_scope || scope != saved.scope
        {
            return Err(denied());
        }
        for (id, pid) in [PULSE_PLUGIN, health::PLUGIN, budget::PLUGIN].into_iter().zip(ids) {
            let current = self.monitor_candidate(id)?;
            if !current.enabled || !saved.opted_in.iter().any(|v| v == id)
                || current.phase != "running" || current.pid != Some(pid)
            {
                return Err(denied());
            }
        }
        Ok(Subscription { source_pid: ids[0], consumer_pid: ids[1], graph_generation: 0, scope })
    }

    pub(super) fn preview_resources(
        &mut self, ids: [u32; 3], requests: usize, previous: Option<budget::CpuBase>, started: Instant,
    ) -> Result<(ResourcePreview, Option<budget::CpuBase>), PluginError> {
        check_time(started)?;
        let detail = self.invoke_raw(PULSE_PLUGIN, "pulse.observe", "live-v1")?;
        let frame = pulse_frame(&detail).ok_or_else(invalid)?;
        let (sequence, sampled_ns) = frame.measured.ok_or_else(||
            PluginError::new("unavailable", "no identified Pulse sample yet"))?;
        let (measured, cached, memory) = measurements(&frame.readings)?;
        let counters = self.attached_counters();
        let checked = unix_ns();
        let (cpu, next) = budget::sample_cpu(previous.as_ref());
        let pressure = self.pressure_payload(&budget::parse_limits("")?, cpu, counters)?;
        let status = health::snapshot_text(checked, self.plugin_faults(), counters.bus, counters.scheduler);
        check_time(started)?;
        let observation = self.invoke_raw(health::PLUGIN, "health.observe",
            &format!("preview-v1/{measured}/{cached}/{status}"))?;
        check_time(started)?;
        let proposal = self.invoke_raw(budget::PLUGIN, "budget.regulate",
            &format!("preview-v1/{memory}/{pressure}"))?;
        let status = fields(&observation)?;
        let health = select(&status, &["faults", "queues", "loss", "measured", "cached", "unavailable"], true)?;
        if status.get("measured") != Some(&measured.to_string().as_str())
            || status.get("cached") != Some(&cached.to_string().as_str())
            || status.get("unavailable") != Some(&(8 - measured - cached).to_string().as_str())
        {
            return Err(invalid());
        }
        // 验证原决定格式，但不把预览送进 apply_budget。
        let (decision, _) = proposal.rsplit_once(" system_mem_ppm=").ok_or_else(invalid)?;
        budget::parse_decision(decision)?;
        let input = fields(&proposal)?;
        let mut budget = select(&input, &["cpu_ppm", "mem_kib", "queue"], false)?;
        budget.extend(select(&input, &["system_mem_ppm"], true)?);
        for key in ["action", "reason"] {
            budget.insert(key.into(), input[key].to_owned());
        }
        for (state, number) in [("rss", "rss_kib"), ("cpu", "cpu_used_ppm")] {
            let value = *input.get(state).ok_or_else(invalid)?;
            match value {
                "measured" => budget.extend(select(&input, &[number], false)?),
                "absent" => {}
                "baseline" if state == "cpu" => {}
                _ => return Err(invalid()),
            }
            budget.insert(state.into(), value.to_owned());
        }
        Ok((ResourcePreview {
            source_pid: ids[0], health_pid: ids[1], budget_pid: ids[2], requests,
            sequence: sequence.to_string(), sampled_ns: sampled_ns.to_string(),
            checked_ns: checked.to_string(), health, budget,
        }, next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_keeps_cached_temperatures_out_of_the_measured_count() {
        let frame = pulse_frame(r#"[7,90,"live_only",[["memory.used.bytes","measured",12,"bytes","memory",null],["memory.total.bytes","measured",40,"bytes","memory",null],["cpu.temperature.millic","cached",42000,"millic","sensor","42"]]]"#).unwrap();
        assert_eq!(measurements(&frame.readings).unwrap(), (2, 1, "12,40".into()));
        assert_eq!(measurements(&frame.readings[1..]).unwrap(), (1, 1, "absent".into()));
        assert!(fields("queued=1 queued=1").is_err());
    }
}
