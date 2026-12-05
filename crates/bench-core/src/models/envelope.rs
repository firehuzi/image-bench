//! The JSON envelope shared by every command (SPEC §7.1).

use serde::Serialize;

/// Envelope schema version. Fixed at `1` for V0.1.
pub const SCHEMA_VERSION: u32 = 1;

/// Overall outcome of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Success,
    Partial,
    Error,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Success => "success",
            Status::Partial => "partial",
            Status::Error => "error",
        }
    }
}

/// One entry in `errors[]` or `warnings[]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Issue {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            path: None,
        }
    }

    pub fn with_path(
        code: impl Into<String>,
        message: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            path: Some(path.into()),
        }
    }
}

/// The top-level JSON document. `data` is `None` when the command produced no
/// usable result; it is then serialized as `null`.
#[derive(Debug, Clone, Serialize)]
pub struct Envelope<T> {
    pub schema_version: u32,
    pub status: Status,
    pub command: Option<String>,
    pub data: Option<T>,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl<T> Envelope<T> {
    pub fn new(
        command: Option<&str>,
        data: Option<T>,
        status: Status,
        errors: Vec<Issue>,
        warnings: Vec<Issue>,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            status,
            command: command.map(str::to_string),
            data,
            errors,
            warnings,
        }
    }

    /// Envelope for a usage error. `data` is always `null`.
    pub fn usage_error(command: Option<&str>, message: impl Into<String>) -> Envelope<()> {
        Envelope::new(
            command,
            None,
            Status::Error,
            vec![Issue::new("INVALID_ARGUMENT", message)],
            Vec::new(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_shape_matches_schema() {
        let envelope = Envelope::new(
            Some("identify"),
            Some(serde_json::json!({ "count": 0 })),
            Status::Success,
            Vec::new(),
            vec![Issue::with_path("SCAN_TRUNCATED", "limit", "D:/a")],
        );
        let value = serde_json::to_value(&envelope).expect("json");
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["status"], "success");
        assert_eq!(value["command"], "identify");
        assert_eq!(value["data"]["count"], 0);
        assert_eq!(value["errors"], serde_json::json!([]));
        assert_eq!(value["warnings"][0]["code"], "SCAN_TRUNCATED");
        assert_eq!(value["warnings"][0]["path"], "D:/a");
        assert!(value["warnings"][0].get("message").is_some());
    }

    #[test]
    fn usage_error_is_error_with_null_data() {
        let envelope = Envelope::<()>::usage_error(None, "no command");
        let value = serde_json::to_value(&envelope).expect("json");
        assert_eq!(value["status"], "error");
        assert_eq!(value["command"], serde_json::Value::Null);
        assert_eq!(value["data"], serde_json::Value::Null);
        assert_eq!(value["errors"][0]["code"], "INVALID_ARGUMENT");
        assert!(value["errors"][0].get("path").is_none());
    }
}
