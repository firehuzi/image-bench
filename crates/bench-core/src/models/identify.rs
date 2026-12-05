//! `identify` output (SPEC §8.3, §8.4).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct IdentifyData {
    pub inputs: Vec<String>,
    pub recursive: bool,
    pub truncated: bool,
    pub count: usize,
    pub items: Vec<IdentifyItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdentifyItem {
    pub path: String,
    pub declared_extension: Option<String>,
    pub detected_format: Option<&'static str>,
    pub mime: Option<&'static str>,
    pub is_image: bool,
    pub confidence: &'static str,
    pub extension_matches: Option<bool>,
    pub size_bytes: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub damaged: bool,
    pub consistent: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_item_keeps_null_fields() {
        let item = IdentifyItem {
            path: "D:/a.txt".to_string(),
            declared_extension: Some("txt".to_string()),
            detected_format: None,
            mime: None,
            is_image: false,
            confidence: "none",
            extension_matches: None,
            size_bytes: 12,
            width: None,
            height: None,
            damaged: false,
            consistent: true,
        };
        let value = serde_json::to_value(&item).expect("json");
        assert_eq!(value["detected_format"], serde_json::Value::Null);
        assert_eq!(value["mime"], serde_json::Value::Null);
        assert_eq!(value["extension_matches"], serde_json::Value::Null);
        assert_eq!(value["width"], serde_json::Value::Null);
        assert_eq!(value["height"], serde_json::Value::Null);
        assert_eq!(value["confidence"], "none");
    }
}
