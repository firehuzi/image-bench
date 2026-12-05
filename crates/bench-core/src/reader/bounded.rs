//! A bounded reader that every parser must use.
//!
//! It enforces the file-size, per-read, and total-metadata budgets before any
//! bytes are allocated or read. Offsets are explicit; there is no hidden
//! cursor, so skipping a segment costs nothing.

use std::io::{Cursor, Read, Seek, SeekFrom};

use super::limits::Limits;
use crate::errors::{decode_error, io_error, limit_error, BenchError};

/// A reader constrained by [`Limits`].
pub struct BoundedReader<R> {
    inner: R,
    file_len: u64,
    limits: Limits,
    used: u64,
}

impl<R: Read + Seek> BoundedReader<R> {
    /// Wrap a reader. Fails immediately when the file exceeds the limit.
    pub fn new(inner: R, file_len: u64, limits: Limits) -> Result<Self, BenchError> {
        let limits = limits.clamped();
        if file_len > limits.max_file_bytes {
            return Err(BenchError::new(
                "FILE_TOO_LARGE",
                format!(
                    "file is {file_len} bytes; limit is {} bytes",
                    limits.max_file_bytes
                ),
            ));
        }
        Ok(Self {
            inner,
            file_len,
            limits,
            used: 0,
        })
    }

    pub fn len(&self) -> u64 {
        self.file_len
    }

    pub fn is_empty(&self) -> bool {
        self.file_len == 0
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    pub fn used(&self) -> u64 {
        self.used
    }

    pub fn remaining_budget(&self) -> u64 {
        self.limits.max_metadata_bytes.saturating_sub(self.used)
    }

    /// Read exactly `len` bytes at `offset`.
    pub fn read_at(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, BenchError> {
        if len == 0 {
            if offset > self.file_len {
                return Err(decode_error("zero-length read past end of file"));
            }
            return Ok(Vec::new());
        }

        let end = offset
            .checked_add(len as u64)
            .ok_or_else(|| decode_error("offset overflow"))?;
        if end > self.file_len {
            return Err(decode_error("read past end of file"));
        }
        if len > self.limits.max_read_chunk {
            return Err(limit_error("single read exceeds the chunk limit"));
        }
        if self.used.saturating_add(len as u64) > self.limits.max_metadata_bytes {
            return Err(limit_error("metadata read budget exhausted"));
        }

        self.inner
            .seek(SeekFrom::Start(offset))
            .map_err(|error| io_error(error.to_string()))?;
        let mut buffer = vec![0u8; len];
        self.inner
            .read_exact(&mut buffer)
            .map_err(|error| io_error(error.to_string()))?;
        self.used += len as u64;
        Ok(buffer)
    }

    /// Read up to `max_len` bytes from the start of the file, never past EOF.
    pub fn read_prefix(&mut self, max_len: usize) -> Result<Vec<u8>, BenchError> {
        if self.limits.max_read_chunk == 0 {
            return Err(limit_error("chunk limit is zero"));
        }
        let take = (max_len as u64).min(self.file_len) as usize;
        let mut out = Vec::new();
        while out.len() < take {
            let remaining = take - out.len();
            let chunk = remaining.min(self.limits.max_read_chunk);
            let offset = out.len() as u64;
            let part = self.read_at(offset, chunk)?;
            out.extend_from_slice(&part);
        }
        Ok(out)
    }

    pub fn u8_at(&mut self, offset: u64) -> Result<u8, BenchError> {
        Ok(self.read_at(offset, 1)?[0])
    }

    pub fn u16_be_at(&mut self, offset: u64) -> Result<u16, BenchError> {
        let bytes = self.read_at(offset, 2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn u16_le_at(&mut self, offset: u64) -> Result<u16, BenchError> {
        let bytes = self.read_at(offset, 2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    pub fn u32_be_at(&mut self, offset: u64) -> Result<u32, BenchError> {
        let bytes = self.read_at(offset, 4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn u32_le_at(&mut self, offset: u64) -> Result<u32, BenchError> {
        let bytes = self.read_at(offset, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn u64_be_at(&mut self, offset: u64) -> Result<u64, BenchError> {
        let bytes = self.read_at(offset, 8)?;
        Ok(u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }
}

impl BoundedReader<Cursor<Vec<u8>>> {
    /// Wrap an in-memory buffer. Useful for tests and for callers that already
    /// hold the bytes.
    pub fn from_bytes(bytes: Vec<u8>, limits: Limits) -> Result<Self, BenchError> {
        let file_len = bytes.len() as u64;
        BoundedReader::new(Cursor::new(bytes), file_len, limits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(bytes: Vec<u8>) -> BoundedReader<Cursor<Vec<u8>>> {
        BoundedReader::from_bytes(bytes, Limits::default()).expect("reader")
    }

    #[test]
    fn reads_exact_range() {
        let mut reader = reader(vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(reader.read_at(2, 3).unwrap(), vec![2, 3, 4]);
        assert_eq!(reader.used(), 3);
    }

    #[test]
    fn rejects_read_past_end() {
        let mut reader = reader(vec![0, 1, 2]);
        let error = reader.read_at(2, 2).unwrap_err();
        assert_eq!(error.code, "DECODE_FAILED");
    }

    #[test]
    fn enforces_total_budget() {
        let limits = Limits {
            max_metadata_bytes: 4,
            ..Limits::default()
        };
        let mut reader =
            BoundedReader::from_bytes(vec![0; 16], limits).expect("reader");
        reader.read_at(0, 3).unwrap();
        let error = reader.read_at(3, 2).unwrap_err();
        assert_eq!(error.code, "METADATA_LIMIT_REACHED");
    }

    #[test]
    fn enforces_single_read_limit() {
        let limits = Limits {
            max_read_chunk: 2,
            ..Limits::default()
        };
        let mut reader =
            BoundedReader::from_bytes(vec![0; 16], limits).expect("reader");
        let error = reader.read_at(0, 3).unwrap_err();
        assert_eq!(error.code, "METADATA_LIMIT_REACHED");
    }

    #[test]
    fn rejects_oversized_file_before_reading() {
        let limits = Limits {
            max_file_bytes: 4,
            ..Limits::default()
        };
        let result = BoundedReader::new(Cursor::new(Vec::<u8>::new()), 5, limits);
        let error = match result {
            Ok(_) => panic!("expected FILE_TOO_LARGE"),
            Err(error) => error,
        };
        assert_eq!(error.code, "FILE_TOO_LARGE");
    }

    #[test]
    fn hard_caps_clamp_caller_limits() {
        let limits = Limits {
            max_file_bytes: u64::MAX,
            ..Limits::default()
        };
        let result = BoundedReader::new(Cursor::new(Vec::<u8>::new()), 2 * 1024 * 1024 * 1024, limits);
        let error = match result {
            Ok(_) => panic!("expected FILE_TOO_LARGE"),
            Err(error) => error,
        };
        assert_eq!(error.code, "FILE_TOO_LARGE");
    }

    #[test]
    fn prefix_stops_at_eof() {
        let mut reader = reader(vec![1, 2, 3]);
        assert_eq!(reader.read_prefix(10).unwrap(), vec![1, 2, 3]);
    }

    #[test]
    fn prefix_spans_multiple_chunks() {
        let mut reader = reader(vec![7; 10]);
        assert_eq!(reader.read_prefix(10).unwrap().len(), 10);
    }
}
