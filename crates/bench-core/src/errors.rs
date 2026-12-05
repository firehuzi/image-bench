//! Stable error type shared by the core and the CLI.

use thiserror::Error;

/// A machine-readable error with a stable code and a human-readable message.
#[derive(Debug, Error)]
#[error("{code}: {message}")]
pub struct BenchError {
    /// Stable error code, for example `INVALID_ARGUMENT` or `DECODE_FAILED`.
    pub code: &'static str,
    /// Human-readable message. Must not contain metadata values.
    pub message: String,
}

impl BenchError {
    /// Build an error from a stable code and a message.
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// A damaged or unreadable header. The CLI maps this to `DECODE_FAILED`.
pub fn decode_error(message: impl Into<String>) -> BenchError {
    BenchError::new("DECODE_FAILED", message)
}

/// A resource limit was reached. The CLI maps this to a warning when a
/// partial result is still useful.
pub fn limit_error(message: impl Into<String>) -> BenchError {
    BenchError::new("METADATA_LIMIT_REACHED", message)
}

/// An I/O failure while reading a file.
pub fn io_error(message: impl Into<String>) -> BenchError {
    BenchError::new("IO_ERROR", message)
}

#[cfg(test)]
mod tests {
    use super::BenchError;

    #[test]
    fn error_exposes_code_and_message() {
        let error = BenchError::new("INVALID_ARGUMENT", "missing path");
        assert_eq!(error.code, "INVALID_ARGUMENT");
        assert_eq!(error.to_string(), "INVALID_ARGUMENT: missing path");
    }
}
