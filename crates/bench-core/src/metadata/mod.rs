//! Metadata parsing: EXIF / TIFF IFD, GPS, PNG text, GIF comment, and
//! container metadata presence.
//!
//! Every read goes through [`BoundedReader`]. This layer never redacts: it
//! returns raw values. `--redact gps` is a CLI concern (SPEC §9.3, §11).
//!
//! State rules (SPEC §9.3): per-segment states are `parsed`, `partial`,
//! `absent`, `corrupt`, `present`, `limit`, `redacted`. Only the CLI may
//! produce `redacted`.

use std::io::{Read, Seek};

use crate::detection::Format;
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub mod container_metadata;
pub mod exif;
pub mod gps;
pub mod png_text;

use container_metadata::ContainerMeta;

/// Per-segment state (SPEC §9.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentState {
    Parsed,
    Partial,
    Absent,
    Corrupt,
    Present,
    Limit,
    /// Produced only by the CLI, never by this crate.
    Redacted,
}

impl SegmentState {
    pub fn as_str(self) -> &'static str {
        match self {
            SegmentState::Parsed => "parsed",
            SegmentState::Partial => "partial",
            SegmentState::Absent => "absent",
            SegmentState::Corrupt => "corrupt",
            SegmentState::Present => "present",
            SegmentState::Limit => "limit",
            SegmentState::Redacted => "redacted",
        }
    }
}

impl Default for SegmentState {
    fn default() -> Self {
        SegmentState::Absent
    }
}

/// Presence of an ICC / XMP / IPTC segment. Content is never parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Presence {
    pub state: PresenceState,
    /// Payload bytes, excluding the identifying header. `None` when unknown.
    pub bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceState {
    Absent,
    Present,
    Limit,
}

impl Default for PresenceState {
    fn default() -> Self {
        PresenceState::Absent
    }
}

impl Presence {
    pub fn absent() -> Self {
        Self::default()
    }

    pub fn present(bytes: u64) -> Self {
        Self {
            state: PresenceState::Present,
            bytes: Some(bytes),
        }
    }

    pub fn limit(bytes: Option<u64>) -> Self {
        Self {
            state: PresenceState::Limit,
            bytes,
        }
    }

    pub fn is_absent(self) -> bool {
        self.state == PresenceState::Absent
    }
}

/// A warning the CLI should emit. Messages are built by the CLI; this layer
/// only carries stable codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetaWarning {
    pub code: &'static str,
}

pub const WARN_PARSE_FAILED: &str = "METADATA_PARSE_FAILED";
pub const WARN_LIMIT_REACHED: &str = "METADATA_LIMIT_REACHED";

/// Camera fields. Missing fields are `None` and are omitted by the CLI.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Camera {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
}

impl Camera {
    pub fn is_empty(&self) -> bool {
        self.make.is_none() && self.model.is_none() && self.lens.is_none()
    }
}

/// Exposure fields. Values are raw; formatting happens in the CLI.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Exposure {
    /// Reduced rational form, for example `1/125`.
    pub time: Option<String>,
    pub f_number: Option<f64>,
    pub iso: Option<u32>,
    pub focal_length_mm: Option<f64>,
}

impl Exposure {
    pub fn is_empty(&self) -> bool {
        self.time.is_none()
            && self.f_number.is_none()
            && self.iso.is_none()
            && self.focal_length_mm.is_none()
    }
}

/// Normalized EXIF fields (SPEC §9.6). Unknown tags are dropped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExifData {
    pub camera: Camera,
    /// `YYYY-MM-DDTHH:MM:SS`, no time zone.
    pub captured_at: Option<String>,
    pub orientation: Option<u16>,
    pub exposure: Exposure,
    pub software: Option<String>,
    pub pixel_dimensions: Option<(u32, u32)>,
    /// `sRGB` / `uncalibrated`; other values are omitted.
    pub color_space: Option<String>,
}

impl ExifData {
    pub fn is_empty(&self) -> bool {
        self.camera.is_empty()
            && self.captured_at.is_none()
            && self.orientation.is_none()
            && self.exposure.is_empty()
            && self.software.is_none()
            && self.pixel_dimensions.is_none()
            && self.color_space.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExifSegment {
    pub state: SegmentState,
    pub data: ExifData,
    pub limit_hit: bool,
    pub parse_failed: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GpsSegment {
    pub state: SegmentState,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub altitude_m: Option<f64>,
    pub limit_hit: bool,
    pub parse_failed: bool,
}

/// One text key/value pair, preserving file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextSegment {
    pub state: SegmentState,
    pub entries: Vec<TextEntry>,
    pub limit_hit: bool,
    pub parse_failed: bool,
}

/// Everything `meta` needs from the metadata layers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetadataScan {
    /// Whether this format has a metadata parser in V0.1.
    pub supported: bool,
    /// `format_metadata_not_implemented` when unsupported. Unknown files are
    /// handled by the CLI as `not_an_image`.
    pub reason: Option<&'static str>,
    pub exif: ExifSegment,
    pub gps: GpsSegment,
    pub icc: Presence,
    pub xmp: Presence,
    pub iptc: Presence,
    pub text: TextSegment,
    pub warnings: Vec<MetaWarning>,
}

impl MetadataScan {
    pub fn unsupported(reason: &'static str) -> Self {
        Self {
            supported: false,
            reason: Some(reason),
            ..Self::default()
        }
    }
}

/// Entry point used by the CLI. Returns an error only for real I/O failures;
/// damaged or absent metadata is reported through segment states. Never
/// returns `METADATA_LIMIT_REACHED`: a budget hit is recorded on the affected
/// segment (`state` / `limit_hit` / warning) and scanning continues.
pub fn scan<R: Read + Seek>(
    format: Format,
    reader: &mut BoundedReader<R>,
) -> Result<MetadataScan, BenchError> {
    match format {
        Format::Jpeg => scan_jpeg(reader),
        Format::Png => scan_png(reader),
        Format::Gif => scan_gif(reader),
        Format::Webp => scan_webp(reader),
        Format::Tiff | Format::Cr2 | Format::Orf | Format::Rw2 => scan_tiff(reader),
        _ => Ok(MetadataScan::unsupported(
            "format_metadata_not_implemented",
        )),
    }
}

fn scan_jpeg<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
) -> Result<MetadataScan, BenchError> {
    let container = container_metadata::scan_jpeg(reader)?;
    let exif_range = container.exif;
    let mut scan = from_container(container, true);
    if let Some((base, len)) = exif_range {
        read_exif(reader, base, len, &mut scan)?;
    }
    push_state_warnings(&mut scan);
    Ok(scan)
}

fn scan_png<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<MetadataScan, BenchError> {
    let png = png_text::scan(reader)?;
    let exif_range = png.exif;
    let mut scan = MetadataScan {
        supported: true,
        icc: png.icc,
        xmp: png.xmp,
        text: png_text_segment(&png),
        ..MetadataScan::default()
    };
    if png.corrupt {
        if scan.text.state == SegmentState::Absent {
            scan.text.state = SegmentState::Corrupt;
            scan.text.parse_failed = true;
        } else if scan.text.state == SegmentState::Parsed {
            scan.text.state = SegmentState::Partial;
            scan.text.parse_failed = true;
        }
    }
    if let Some((base, len)) = exif_range {
        read_exif(reader, base, len, &mut scan)?;
    }
    push_state_warnings(&mut scan);
    Ok(scan)
}

fn png_text_segment(png: &png_text::PngMeta) -> TextSegment {
    let state = if png.text.is_empty() {
        if png.text_partial || png.corrupt {
            SegmentState::Partial
        } else {
            SegmentState::Absent
        }
    } else if png.text_partial || png.text_limit {
        SegmentState::Partial
    } else {
        SegmentState::Parsed
    };
    TextSegment {
        state,
        entries: png
            .text
            .iter()
            .map(|(key, value)| TextEntry {
                key: key.clone(),
                value: value.clone(),
            })
            .collect(),
        limit_hit: png.text_limit,
        parse_failed: png.text_partial && !png.text_limit,
    }
}

fn scan_gif<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<MetadataScan, BenchError> {
    let container = container_metadata::scan_gif(reader)?;
    let corrupt = container.corrupt;
    let comment_limit = container.limit_hit;
    let comment = container.comment.clone();
    let comment_partial = container.comment_partial;
    let mut scan = from_container(container, false);
    match comment {
        Some(comment) => {
            scan.text = TextSegment {
                state: if comment_partial || comment_limit {
                    SegmentState::Partial
                } else {
                    SegmentState::Parsed
                },
                entries: vec![TextEntry {
                    key: "Comment".to_string(),
                    value: comment,
                }],
                limit_hit: comment_limit,
                parse_failed: comment_partial && !comment_limit,
            };
        }
        None if corrupt => {
            scan.text.state = SegmentState::Corrupt;
            scan.text.parse_failed = true;
        }
        None => {}
    }
    push_state_warnings(&mut scan);
    Ok(scan)
}

fn scan_webp<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<MetadataScan, BenchError> {
    let container = container_metadata::scan_webp(reader)?;
    let exif_range = container.exif;
    let mut scan = from_container(container, true);
    if let Some((base, len)) = exif_range {
        read_exif(reader, base, len, &mut scan)?;
    }
    push_state_warnings(&mut scan);
    Ok(scan)
}

fn scan_tiff<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<MetadataScan, BenchError> {
    let len = reader.len();
    let mut scan = MetadataScan {
        supported: true,
        ..MetadataScan::default()
    };
    read_exif(reader, 0, len, &mut scan)?;
    push_state_warnings(&mut scan);
    Ok(scan)
}

/// Build a scan from container findings. If the container structure was
/// damaged before an EXIF range was found, EXIF cannot be called absent.
fn from_container(container: ContainerMeta, exif_capable: bool) -> MetadataScan {
    let mut scan = MetadataScan {
        supported: true,
        icc: container.icc,
        xmp: container.xmp,
        iptc: container.iptc,
        ..MetadataScan::default()
    };
    if container.limit_hit {
        scan.warnings.push(MetaWarning {
            code: WARN_LIMIT_REACHED,
        });
    }
    if exif_capable && container.corrupt && container.exif.is_none() {
        scan.exif.state = SegmentState::Corrupt;
        scan.exif.parse_failed = true;
    }
    scan
}

fn read_exif<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    base: u64,
    len: u64,
    scan: &mut MetadataScan,
) -> Result<(), BenchError> {
    let result = exif::parse(reader, base, len)?;
    scan.exif = ExifSegment {
        state: result.state,
        data: result.data,
        limit_hit: result.limit_hit,
        parse_failed: result.parse_failed,
    };
    scan.gps = GpsSegment {
        state: result.gps.state,
        latitude: result.gps.latitude,
        longitude: result.gps.longitude,
        altitude_m: result.gps.altitude_m,
        limit_hit: result.gps.limit_hit,
        parse_failed: result.gps.parse_failed,
    };
    Ok(())
}

/// Convert segment states into warning codes. Absent / present never warn.
pub fn push_state_warnings(scan: &mut MetadataScan) {
    let mut codes: Vec<&'static str> = Vec::new();

    warn_segment(
        &mut codes,
        scan.exif.state,
        scan.exif.limit_hit,
        scan.exif.parse_failed,
    );
    warn_segment(
        &mut codes,
        scan.gps.state,
        scan.gps.limit_hit,
        scan.gps.parse_failed,
    );
    warn_segment(
        &mut codes,
        scan.text.state,
        scan.text.limit_hit,
        scan.text.parse_failed,
    );
    for presence in [scan.icc, scan.xmp, scan.iptc] {
        if presence.state == PresenceState::Limit {
            push_code(&mut codes, WARN_LIMIT_REACHED);
        }
    }

    for code in codes {
        if !scan.warnings.iter().any(|warning| warning.code == code) {
            scan.warnings.push(MetaWarning { code });
        }
    }
}

fn warn_segment(codes: &mut Vec<&'static str>, state: SegmentState, limit: bool, parse: bool) {
    match state {
        SegmentState::Limit => push_code(codes, WARN_LIMIT_REACHED),
        SegmentState::Corrupt => push_code(codes, WARN_PARSE_FAILED),
        SegmentState::Partial => {
            if limit {
                push_code(codes, WARN_LIMIT_REACHED);
            }
            if parse || !limit {
                push_code(codes, WARN_PARSE_FAILED);
            }
        }
        _ => {}
    }
}

fn push_code(codes: &mut Vec<&'static str>, code: &'static str) {
    if !codes.contains(&code) {
        codes.push(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Limits;

    #[test]
    fn unsupported_format_reports_reason_without_warnings() {
        let mut reader =
            BoundedReader::from_bytes(vec![0u8; 4], Limits::default()).expect("reader");
        let scan = scan(Format::Bmp, &mut reader).expect("scan");
        assert!(!scan.supported);
        assert_eq!(scan.reason, Some("format_metadata_not_implemented"));
        assert!(scan.warnings.is_empty());
        assert_eq!(scan.exif.state, SegmentState::Absent);
    }

    #[test]
    fn jpeg_scan_combines_container_and_exif() {
        let mut tiff = b"II*\0".to_vec();
        tiff.extend_from_slice(&8u32.to_le_bytes());
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&271u16.to_le_bytes());
        tiff.extend_from_slice(&2u16.to_le_bytes());
        tiff.extend_from_slice(&3u32.to_le_bytes());
        tiff.extend_from_slice(b"AB\0\0");
        tiff.extend_from_slice(&0u32.to_le_bytes());

        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);

        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE1];
        bytes.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(&app1);
        bytes.extend_from_slice(&[0xFF, 0xD9]);

        let mut reader = BoundedReader::from_bytes(bytes, Limits::default()).expect("reader");
        let scan = scan(Format::Jpeg, &mut reader).expect("scan");
        assert!(scan.supported);
        assert_eq!(scan.exif.state, SegmentState::Parsed);
        assert_eq!(scan.exif.data.camera.make.as_deref(), Some("AB"));
        assert_eq!(scan.gps.state, SegmentState::Absent);
        assert!(scan.warnings.is_empty());
    }

    #[test]
    fn warning_codes_are_deduplicated() {
        let mut scan = MetadataScan {
            supported: true,
            exif: ExifSegment {
                state: SegmentState::Corrupt,
                ..ExifSegment::default()
            },
            gps: GpsSegment {
                state: SegmentState::Corrupt,
                ..GpsSegment::default()
            },
            ..MetadataScan::default()
        };
        push_state_warnings(&mut scan);
        assert_eq!(scan.warnings.len(), 1);
        assert_eq!(scan.warnings[0].code, WARN_PARSE_FAILED);
    }
}
