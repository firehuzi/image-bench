//! `meta` output (SPEC §9.2, §9.3, §9.5, §9.6).

use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct MetaData {
    pub inputs: Vec<String>,
    pub recursive: bool,
    pub truncated: bool,
    pub count: usize,
    pub items: Vec<MetaItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetaItem {
    pub path: String,
    pub format: Option<&'static str>,
    pub mime: Option<&'static str>,
    pub size_bytes: u64,
    pub mtime: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub bit_depth: Option<u16>,
    pub bit_depth_basis: &'static str,
    pub has_alpha: Option<bool>,
    pub animated: Option<bool>,
    pub frame_count: Option<u32>,
    pub damaged: bool,
    pub consistent: bool,
    pub metadata: MetadataOutput,
}

/// `metadata.supported = false` omits every segment and carries only a reason
/// (SPEC §9.3, §9.4).
#[derive(Debug, Clone, Serialize)]
pub struct MetadataOutput {
    pub supported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exif: Option<ExifOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gps: Option<GpsOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icc: Option<PresenceOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xmp: Option<PresenceOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iptc: Option<PresenceOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<TextOutput>,
}

impl MetadataOutput {
    pub fn unsupported(reason: &'static str) -> Self {
        Self {
            supported: false,
            reason: Some(reason),
            exif: None,
            gps: None,
            icc: None,
            xmp: None,
            iptc: None,
            text: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExifOutput {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub captured_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposure: Option<ExposureOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub software: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixel_dimensions: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_space: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CameraOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub make: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExposureOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub f_number: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iso: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focal_length_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GpsOutput {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub altitude_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresenceOutput {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

/// Text entries are emitted as a JSON object (SPEC §9.2). Duplicate keys
/// collapse to the last value in file order; key order is deterministic.
#[derive(Debug, Clone, Serialize)]
pub struct TextOutput {
    pub state: &'static str,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_omits_segments_and_keeps_reason() {
        let output = MetadataOutput::unsupported("not_an_image");
        let value = serde_json::to_value(&output).expect("json");
        assert_eq!(value["supported"], false);
        assert_eq!(value["reason"], "not_an_image");
        assert!(value.get("exif").is_none());
        assert!(value.get("text").is_none());
    }

    #[test]
    fn exif_missing_fields_are_omitted() {
        let output = MetadataOutput {
            supported: true,
            reason: None,
            exif: Some(ExifOutput {
                state: "parsed",
                camera: Some(CameraOutput {
                    make: Some("Canon".to_string()),
                    model: None,
                    lens: None,
                }),
                captured_at: None,
                orientation: None,
                exposure: None,
                software: None,
                pixel_dimensions: None,
                color_space: None,
            }),
            gps: None,
            icc: None,
            xmp: None,
            iptc: None,
            text: None,
        };
        let value = serde_json::to_value(&output).expect("json");
        assert!(value.get("reason").is_none());
        assert_eq!(value["exif"]["camera"]["make"], "Canon");
        assert!(value["exif"]["camera"].get("model").is_none());
        assert!(value["exif"].get("captured_at").is_none());
        assert!(value["exif"].get("exposure").is_none());
        // Optional segments are absent, not null, when supported but not filled.
        assert!(value.get("gps").is_none());
    }

    #[test]
    fn text_entries_are_an_object() {
        let mut entries = BTreeMap::new();
        entries.insert("Software".to_string(), "Firmware 1.0".to_string());
        let output = TextOutput {
            state: "parsed",
            entries,
        };
        let value = serde_json::to_value(&output).expect("json");
        assert_eq!(value["entries"]["Software"], "Firmware 1.0");
    }
}
