//! Human-readable tables. Columns are not a stable contract (SPEC §7.1).

use std::fmt::Write as _;

use image_bench_core::models::{IdentifyItem, MetaItem};

pub fn identify(items: &[IdentifyItem]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "PATH\tFORMAT\tEXT_OK\tWIDTH\tHEIGHT\tDAMAGED\tCONSISTENT"
    );
    for item in items {
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            cell(&item.path),
            item.detected_format.unwrap_or("-"),
            match item.extension_matches {
                Some(true) => "yes",
                Some(false) => "no",
                None => "-",
            },
            number(item.width),
            number(item.height),
            yes_no(item.damaged),
            yes_no(item.consistent),
        );
    }
    out
}

pub fn meta(items: &[MetaItem]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "PATH\tFORMAT\tSIZE\tWIDTHxHEIGHT\tBIT\tBASIS\tALPHA\tFRAMES\tEXIF\tGPS\tCAPTURED\tCAMERA"
    );
    for item in items {
        let exif = item.metadata.exif.as_ref();
        let gps = item.metadata.gps.as_ref();
        let gps_cell = match gps {
            Some(gps) => {
                if gps.state == "parsed" {
                    match (gps.latitude, gps.longitude) {
                        (Some(latitude), Some(longitude)) => {
                            format!("parsed:{latitude:.6},{longitude:.6}")
                        }
                        _ => "parsed".to_string(),
                    }
                } else {
                    gps.state.to_string()
                }
            }
            None => "-".to_string(),
        };
        let captured = exif
            .and_then(|exif| exif.captured_at.as_deref())
            .unwrap_or("-");
        let camera = camera_cell(exif);
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            cell(&item.path),
            item.format.unwrap_or("-"),
            item.size_bytes,
            dimensions(item.width, item.height),
            number(item.bit_depth.map(u32::from)),
            item.bit_depth_basis,
            tri_state(item.has_alpha),
            number(item.frame_count),
            exif.map(|exif| exif.state).unwrap_or("-"),
            gps_cell,
            cell(captured),
            cell(&camera),
        );
    }
    out
}

fn camera_cell(exif: Option<&image_bench_core::models::ExifOutput>) -> String {
    let Some(camera) = exif.and_then(|exif| exif.camera.as_ref()) else {
        return "-".to_string();
    };
    let mut parts: Vec<&str> = Vec::new();
    if let Some(make) = camera.make.as_deref() {
        parts.push(make);
    }
    if let Some(model) = camera.model.as_deref() {
        parts.push(model);
    }
    if parts.is_empty() {
        "-".to_string()
    } else {
        parts.join(" ")
    }
}

fn cell(value: &str) -> String {
    value
        .chars()
        .map(|character| match character {
            '\t' | '\n' | '\r' => ' ',
            other => other,
        })
        .collect()
}

fn number(value: Option<u32>) -> String {
    value.map(|value| value.to_string()).unwrap_or_else(|| "-".to_string())
}

fn dimensions(width: Option<u32>, height: Option<u32>) -> String {
    match (width, height) {
        (Some(width), Some(height)) => format!("{width}x{height}"),
        _ => "-".to_string(),
    }
}

fn tri_state(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "yes",
        Some(false) => "no",
        None => "-",
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_in_values_are_replaced() {
        assert_eq!(cell("a\tb\nc"), "a b c");
    }
}
