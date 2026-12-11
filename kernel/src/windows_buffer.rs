//! 对齐的 Win32 输出缓冲区。只在 API 成功后解析，不把向上取整的尾部算进结果。
use std::io::{self, ErrorKind};

pub(crate) struct Buffer {
    words: Vec<u64>,
    bytes: usize,
}

pub(crate) fn invalid() -> io::Error {
    io::Error::new(
        ErrorKind::InvalidData,
        "invalid native table extent or alignment",
    )
}

impl Buffer {
    pub(crate) fn new(bytes: usize) -> Self {
        Self {
            words: vec![0; bytes.div_ceil(8)],
            bytes,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.bytes
    }

    pub(crate) fn as_mut_ptr(&mut self) -> *mut u8 {
        self.words.as_mut_ptr().cast()
    }

    pub(crate) fn as_ptr(&self) -> *const u8 {
        self.words.as_ptr().cast()
    }

    fn offset<T>(&self, ptr: *const T) -> io::Result<usize> {
        ptr.addr()
            .checked_sub(self.as_ptr().addr())
            .filter(|offset| *offset < self.bytes && ptr.is_aligned())
            .ok_or_else(invalid)
    }

    /// # Safety
    /// T 必须是操作系统返回的纯数据类型，所有位模式均有效。
    pub(crate) unsafe fn rows<T>(&self, offset: usize, count: usize) -> io::Result<&[T]> {
        let length = count.checked_mul(size_of::<T>()).ok_or_else(invalid)?;
        if offset
            .checked_add(length)
            .is_none_or(|end| end > self.bytes)
        {
            return Err(invalid());
        }
        // SAFETY: 偏移、乘法和整个区间均已验证。引用的生命周期不超过缓冲区。
        let ptr = unsafe { self.as_ptr().add(offset).cast::<T>() };
        if !ptr.is_aligned() {
            return Err(invalid());
        }
        Ok(unsafe { std::slice::from_raw_parts(ptr, count) })
    }

    /// # Safety
    /// T 与 rows 的要求相同。根据地址计算偏移后从缓冲区本身取值。
    pub(crate) unsafe fn at<T>(&self, ptr: *const T) -> io::Result<&T> {
        Ok(&unsafe { self.rows(self.offset(ptr)?, 1)? }[0])
    }

    pub(crate) fn wide(&self, ptr: *const u16, limit: usize) -> io::Result<String> {
        let offset = self.offset(ptr)?;
        let count = ((self.bytes - offset) / 2).min(limit.saturating_add(1));
        // SAFETY: 任意 u16 值有效，区间和对齐由 rows 校验。
        let text = unsafe { self.rows::<u16>(offset, count)? };
        let end = text.iter().position(|&c| c == 0).ok_or_else(invalid)?;
        Ok(String::from_utf16_lossy(&text[..end]))
    }

    pub(crate) fn ascii(&self, ptr: *const u8, limit: usize) -> io::Result<String> {
        let offset = self.offset(ptr)?;
        let count = (self.bytes - offset).min(limit.saturating_add(1));
        // SAFETY: 任意 u8 值有效，区间由 rows 校验。
        let text = unsafe { self.rows::<u8>(offset, count)? };
        let end = text.iter().position(|&c| c == 0).ok_or_else(invalid)?;
        Ok(String::from_utf8_lossy(&text[..end]).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_views_reject_overflow_misalignment_and_unterminated_names() {
        let mut buffer = Buffer::new(11);
        assert_eq!(buffer.len(), 11);
        assert!(buffer.as_mut_ptr().cast::<u64>().is_aligned());
        let p = buffer.as_ptr();
        // SAFETY: 仅使用无符号整数类型。错误地址只用来验证边界，不能解引用。
        unsafe {
            assert!(buffer.rows::<u32>(4, usize::MAX).is_err());
            assert!(buffer.rows::<u32>(usize::MAX, 1).is_err());
            assert!(buffer.rows::<u32>(4, 2).is_err());
            assert!(buffer.at(p.wrapping_add(1).cast::<u32>()).is_err());
            assert!(buffer.at(p.wrapping_sub(1)).is_err());
            assert_eq!(*buffer.at(p.cast::<u64>()).unwrap(), 0);
        }
        assert!(buffer.wide(p.wrapping_add(10).cast(), 4).is_err());
        assert!(buffer.ascii(p.wrapping_add(11), 4).is_err());
        buffer.words[0] = u64::MAX;
        let p = buffer.as_ptr();
        assert!(buffer.wide(p.cast(), 3).is_err());
        assert!(buffer.ascii(p, 7).is_err());
        assert_eq!(buffer.wide(p.cast(), 4).unwrap().chars().count(), 4);
        assert!(buffer.ascii(p, 8).is_ok());
    }
}
