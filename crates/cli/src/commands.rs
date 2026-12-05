//! Command execution: open, detect, parse, and shape output items.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::time::SystemTime;

use image_bench_core::detection::{detect, Confidence, Detection, Format};
use image_bench_core::headers::{parse_header, HeaderResult};
use image_bench_core::metadata::{
    self, ExifSegment, GpsSegment, MetadataScan, Presence, SegmentState, TextSegment,
};
use image_bench_core::models::{
    CameraOutput, ExifOutput, ExposureOutput, GpsOutput, IdentifyItem, Issue, MetaItem,
    MetadataOutput, PresenceOutput, TextOutput,
};
use image_bench_core::reader::{BoundedReader, Limits};
use image_bench_core::BenchError;

use crate::paths::{declared_extension, is_reparse_point, Candidate};
use crate::timefmt;
use crate::walk::{push_unique, WalkResult};

/// Files larger than the detection prefix are only sniffed from the first
/// 4 KiB; the SVG heuristic and every fixed signature fit comfortably.
const DETECTION_PREFIX: u64 = 4096;

pub struct CommandResult<T> {
    pub inputs: Vec<String>,
    pub recursive: bool,
    pub truncated: bool,
    pub items: Vec<T>,
    pub warnings: Vec<Issue>,
    pub errors: Vec<Issue>,
}

pub fn identify(walk: WalkResult, recursive: bool, verbose: bool) -> CommandResult<IdentifyItem> {
    let WalkResult {
        inputs,
        candidates,
        truncated,
        warnings,
        errors,
    } = walk;
    let mut result = CommandResult {
        inputs,
        recursive,
        truncated,
        items: Vec::new(),
        warnings,
        errors,
    };

    for candidate in candidates {
        let mut file_warnings = Vec::new();
        match prepare(&candidate, &mut file_warnings) {
            Prepared::Skipped => {
                merge_warnings(&mut result.warnings, file_warnings);
            }
            Prepared::Failed(issue) => {
                result.errors.push(issue);
                merge_warnings(&mut result.warnings, file_warnings);
            }
            Prepared::Ready(opened) => {
                header_warnings(opened.header.as_ref(), &candidate.display, &mut file_warnings);
                let consistent = finish_consistency(
                    &candidate,
                    opened.size_bytes,
                    opened.modified,
                    &mut file_warnings,
                );
                if verbose {
                    eprintln!(
                        "image-bench: identify: {}: read {} bytes of {}",
                        candidate.display,
                        opened.reader.used(),
                        opened.size_bytes
                    );
                }
                result
                    .items
                    .push(identify_item(&candidate, &opened, consistent));
                merge_warnings(&mut result.warnings, file_warnings);
            }
        }
    }

    result
}

pub fn meta(
    walk: WalkResult,
    recursive: bool,
    redact_gps: bool,
    verbose: bool,
) -> CommandResult<MetaItem> {
    let WalkResult {
        inputs,
        candidates,
        truncated,
        warnings,
        errors,
    } = walk;
    let mut result = CommandResult {
        inputs,
        recursive,
        truncated,
        items: Vec::new(),
        warnings,
        errors,
    };

    for candidate in candidates {
        let mut file_warnings = Vec::new();
        match prepare(&candidate, &mut file_warnings) {
            Prepared::Skipped => {
                merge_warnings(&mut result.warnings, file_warnings);
            }
            Prepared::Failed(issue) => {
                result.errors.push(issue);
                merge_warnings(&mut result.warnings, file_warnings);
            }
            Prepared::Ready(mut opened) => {
                header_warnings(opened.header.as_ref(), &candidate.display, &mut file_warnings);
                let metadata = match metadata_output(
                    &mut opened,
                    redact_gps,
                    &candidate.display,
                    &mut file_warnings,
                ) {
                    Ok(output) => output,
                    Err(issue) => {
                        result.errors.push(issue);
                        merge_warnings(&mut result.warnings, file_warnings);
                        continue;
                    }
                };
                let consistent = finish_consistency(
                    &candidate,
                    opened.size_bytes,
                    opened.modified,
                    &mut file_warnings,
                );
                if verbose {
                    eprintln!(
                        "image-bench: meta: {}: read {} bytes of {}",
                        candidate.display,
                        opened.reader.used(),
                        opened.size_bytes
                    );
                }
                result
                    .items
                    .push(meta_item(&candidate, &opened, consistent, metadata));
                merge_warnings(&mut result.warnings, file_warnings);
            }
        }
    }

    result
}

struct Opened {
    size_bytes: u64,
    modified: Option<SystemTime>,
    format: Option<Format>,
    confidence: Confidence,
    header: Option<HeaderResult>,
    reader: BoundedReader<File>,
}

enum Prepared {
    Ready(Opened),
    /// A link or reparse point: warned and left out, not an error.
    Skipped,
    Failed(Issue),
}

fn prepare(candidate: &Candidate, warnings: &mut Vec<Issue>) -> Prepared {
    match fs::symlink_metadata(&candidate.path) {
        Ok(metadata)
            if metadata.file_type().is_symlink() || is_reparse_point(&metadata) =>
        {
            push_unique(
                warnings,
                Issue::with_path(
                    "LINK_SKIPPED",
                    "link or reparse point skipped",
                    &candidate.display,
                ),
            );
            return Prepared::Skipped;
        }
        Ok(_) => {}
        Err(error) => return Prepared::Failed(io_issue(&error, &candidate.display)),
    }

    let pre = match fs::metadata(&candidate.path) {
        Ok(metadata) => metadata,
        Err(error) => return Prepared::Failed(io_issue(&error, &candidate.display)),
    };
    let size_bytes = pre.len();
    let modified = pre.modified().ok();

    let file = match File::open(&candidate.path) {
        Ok(file) => file,
        Err(error) => return Prepared::Failed(io_issue(&error, &candidate.display)),
    };
    let mut reader = match BoundedReader::new(file, size_bytes, Limits::default()) {
        Ok(reader) => reader,
        Err(error) => return Prepared::Failed(bench_issue(&error, &candidate.display)),
    };

    let prefix_len = size_bytes.min(DETECTION_PREFIX) as usize;
    let prefix = match reader.read_prefix(prefix_len) {
        Ok(prefix) => prefix,
        Err(error) => return Prepared::Failed(bench_issue(&error, &candidate.display)),
    };

    match detect(&prefix) {
        Detection::Unknown => Prepared::Ready(Opened {
            size_bytes,
            modified,
            format: None,
            confidence: Confidence::None,
            header: None,
            reader,
        }),
        Detection::IncompleteSignature => Prepared::Failed(Issue::with_path(
            "DECODE_FAILED",
            "signature prefix is incomplete; the format cannot be confirmed",
            &candidate.display,
        )),
        Detection::Known { format, confidence } => {
            let header = match parse_header(format, &mut reader) {
                Ok(header) => header,
                Err(error) => {
                    if error.code == "IO_ERROR" || error.code == "FILE_TOO_LARGE" {
                        return Prepared::Failed(bench_issue(&error, &candidate.display));
                    }
                    // A structurally unreadable header is a warning-level
                    // damaged result, not a file failure (SPEC §8.2).
                    let mut header = HeaderResult::empty();
                    header.damaged = true;
                    header.limit_hit = error.code == "METADATA_LIMIT_REACHED";
                    header
                }
            };
            Prepared::Ready(Opened {
                size_bytes,
                modified,
                format: Some(format),
                confidence,
                header: Some(header),
                reader,
            })
        }
    }
}

fn identify_item(candidate: &Candidate, opened: &Opened, consistent: bool) -> IdentifyItem {
    let declared = declared_extension(&candidate.path);
    let format = opened.format;
    let info = opened.header.as_ref().map(|header| &header.info);
    IdentifyItem {
        path: candidate.display.clone(),
        detected_format: format.map(|format| format.name()),
        mime: format.map(|format| format.mime()),
        is_image: format.is_some(),
        confidence: opened.confidence.as_str(),
        extension_matches: format.and_then(|format| format.extension_matches(declared.as_deref())),
        declared_extension: declared,
        size_bytes: opened.size_bytes,
        width: info.and_then(|info| info.width),
        height: info.and_then(|info| info.height),
        damaged: opened.header.as_ref().map(|header| header.damaged).unwrap_or(false),
        consistent,
    }
}

fn meta_item(
    candidate: &Candidate,
    opened: &Opened,
    consistent: bool,
    metadata: MetadataOutput,
) -> MetaItem {
    let format = opened.format;
    let info = opened.header.as_ref().map(|header| &header.info);
    MetaItem {
        path: candidate.display.clone(),
        format: format.map(|format| format.name()),
        mime: format.map(|format| format.mime()),
        size_bytes: opened.size_bytes,
        mtime: opened.modified.and_then(timefmt::iso8601_utc),
        width: info.and_then(|info| info.width),
        height: info.and_then(|info| info.height),
        bit_depth: info.and_then(|info| info.bit_depth),
        bit_depth_basis: info
            .map(|info| info.bit_depth_basis.as_str())
            .unwrap_or("unknown"),
        has_alpha: info.and_then(|info| info.has_alpha),
        animated: info.and_then(|info| info.animated),
        frame_count: info.and_then(|info| info.frame_count),
        damaged: opened.header.as_ref().map(|header| header.damaged).unwrap_or(false),
        consistent,
        metadata,
    }
}

fn metadata_output(
    opened: &mut Opened,
    redact_gps: bool,
    path: &str,
    warnings: &mut Vec<Issue>,
) -> Result<MetadataOutput, Issue> {
    let format = match opened.format {
        Some(format) => format,
        None => return Ok(MetadataOutput::unsupported("not_an_image")),
    };

    if opened
        .header
        .as_ref()
        .map(|header| header.damaged)
        .unwrap_or(false)
    {
        return Ok(MetadataOutput::unsupported("header_damaged"));
    }

    match metadata::scan(format, &mut opened.reader) {
        Ok(scan) => {
            for warning in &scan.warnings {
                push_unique(warnings, meta_issue(warning.code, path));
            }
            if !scan.supported {
                return Ok(MetadataOutput::unsupported(
                    scan.reason.unwrap_or("format_metadata_not_implemented"),
                ));
            }
            Ok(build_metadata(&scan, redact_gps))
        }
        Err(error) => metadata_failure(&error, path, warnings),
    }
}

/// Only a real I/O failure aborts the item. A limit hit keeps the base fields
/// and marks the affected segment (SPEC §9.1).
fn metadata_failure(
    error: &BenchError,
    path: &str,
    warnings: &mut Vec<Issue>,
) -> Result<MetadataOutput, Issue> {
    if error.code == "IO_ERROR" || error.code == "FILE_TOO_LARGE" {
        return Err(bench_issue(error, path));
    }
    // Defensive: bench-core currently converts a metadata limit into segment
    // state / `limit_hit` and returns Ok, so this branch is unreachable from
    // today's parsers. Kept so a future parser that propagates
    // `METADATA_LIMIT_REACHED` still degrades to `limit`, not `corrupt`.
    let limit = error.code == "METADATA_LIMIT_REACHED";
    push_unique(
        warnings,
        meta_issue(
            if limit {
                "METADATA_LIMIT_REACHED"
            } else {
                "METADATA_PARSE_FAILED"
            },
            path,
        ),
    );
    Ok(degraded_metadata(if limit { "limit" } else { "corrupt" }))
}

fn build_metadata(scan: &MetadataScan, redact_gps: bool) -> MetadataOutput {
    MetadataOutput {
        supported: true,
        reason: None,
        exif: Some(exif_output(&scan.exif)),
        gps: Some(gps_output(&scan.gps, redact_gps)),
        icc: Some(presence_output(scan.icc)),
        xmp: Some(presence_output(scan.xmp)),
        iptc: Some(presence_output(scan.iptc)),
        text: Some(text_output(&scan.text)),
    }
}

/// Fallback when the metadata layer stopped on a limit or structural error
/// before producing a full scan. Base fields are still reported.
fn degraded_metadata(state: &'static str) -> MetadataOutput {
    MetadataOutput {
        supported: true,
        reason: None,
        exif: Some(ExifOutput {
            state,
            camera: None,
            captured_at: None,
            orientation: None,
            exposure: None,
            software: None,
            pixel_dimensions: None,
            color_space: None,
        }),
        gps: Some(GpsOutput {
            state: "absent",
            latitude: None,
            longitude: None,
            altitude_m: None,
        }),
        icc: Some(PresenceOutput {
            state: "absent",
            bytes: None,
        }),
        xmp: Some(PresenceOutput {
            state: "absent",
            bytes: None,
        }),
        iptc: Some(PresenceOutput {
            state: "absent",
            bytes: None,
        }),
        text: Some(TextOutput {
            state: "absent",
            entries: BTreeMap::new(),
        }),
    }
}

fn exif_output(segment: &ExifSegment) -> ExifOutput {
    let data = &segment.data;
    let camera = if data.camera.is_empty() {
        None
    } else {
        Some(CameraOutput {
            make: data.camera.make.clone(),
            model: data.camera.model.clone(),
            lens: data.camera.lens.clone(),
        })
    };
    let exposure = if data.exposure.is_empty() {
        None
    } else {
        Some(ExposureOutput {
            time: data.exposure.time.clone(),
            f_number: data.exposure.f_number,
            iso: data.exposure.iso,
            focal_length_mm: data.exposure.focal_length_mm,
        })
    };
    ExifOutput {
        state: segment.state.as_str(),
        camera,
        captured_at: data.captured_at.clone(),
        orientation: data.orientation,
        exposure,
        software: data.software.clone(),
        pixel_dimensions: data.pixel_dimensions.map(|(width, height)| [width, height]),
        color_space: data.color_space.clone(),
    }
}

fn gps_output(segment: &GpsSegment, redact: bool) -> GpsOutput {
    let has_coordinates = segment.latitude.is_some() || segment.longitude.is_some();
    let hide = redact && (segment.state == SegmentState::Parsed || has_coordinates);
    if hide {
        return GpsOutput {
            state: SegmentState::Redacted.as_str(),
            latitude: None,
            longitude: None,
            altitude_m: None,
        };
    }
    GpsOutput {
        state: segment.state.as_str(),
        latitude: segment.latitude,
        longitude: segment.longitude,
        altitude_m: segment.altitude_m,
    }
}

fn presence_output(presence: Presence) -> PresenceOutput {
    PresenceOutput {
        state: match presence.state {
            metadata::PresenceState::Absent => "absent",
            metadata::PresenceState::Present => "present",
            metadata::PresenceState::Limit => "limit",
        },
        bytes: presence.bytes,
    }
}

fn text_output(segment: &TextSegment) -> TextOutput {
    let mut entries = BTreeMap::new();
    for entry in &segment.entries {
        entries.insert(entry.key.clone(), entry.value.clone());
    }
    TextOutput {
        state: segment.state.as_str(),
        entries,
    }
}

fn header_warnings(header: Option<&HeaderResult>, path: &str, warnings: &mut Vec<Issue>) {
    if let Some(header) = header {
        if header.damaged {
            push_unique(
                warnings,
                Issue::with_path(
                    "HEADER_PARSE_FAILED",
                    "header could not be parsed",
                    path,
                ),
            );
        }
        if header.limit_hit {
            push_unique(
                warnings,
                Issue::with_path(
                    "METADATA_LIMIT_REACHED",
                    "header limit reached",
                    path,
                ),
            );
        }
    }
}

fn finish_consistency(
    candidate: &Candidate,
    size_bytes: u64,
    modified: Option<SystemTime>,
    warnings: &mut Vec<Issue>,
) -> bool {
    let unchanged = match fs::metadata(&candidate.path) {
        Ok(post) => {
            let size_same = post.len() == size_bytes;
            let time_same = match (modified, post.modified().ok()) {
                (Some(before), Some(after)) => before == after,
                // If either side cannot report mtime, fall back to size only.
                _ => true,
            };
            size_same && time_same
        }
        Err(_) => false,
    };
    if !unchanged {
        push_unique(
            warnings,
            Issue::with_path(
                "FILE_CHANGED_DURING_READ",
                "file size or modification time changed while reading",
                &candidate.display,
            ),
        );
    }
    unchanged
}

fn merge_warnings(target: &mut Vec<Issue>, warnings: Vec<Issue>) {
    for warning in warnings {
        push_unique(target, warning);
    }
}

fn bench_issue(error: &BenchError, path: &str) -> Issue {
    Issue::with_path(error.code, error.message.clone(), path)
}

fn io_issue(error: &std::io::Error, path: &str) -> Issue {
    let code = match error.kind() {
        std::io::ErrorKind::NotFound => "FILE_NOT_FOUND",
        std::io::ErrorKind::PermissionDenied => "PERMISSION_DENIED",
        _ => "IO_ERROR",
    };
    Issue::with_path(code, error.to_string(), path)
}

fn meta_issue(code: &str, path: &str) -> Issue {
    let message = match code {
        "METADATA_PARSE_FAILED" => "metadata could not be fully parsed",
        "METADATA_LIMIT_REACHED" => "metadata limit reached",
        _ => "metadata warning",
    };
    Issue::with_path(code.to_string(), message, path)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime};

    use image_bench_core::errors::{io_error, limit_error};
    use image_bench_core::BenchError;

    use super::*;

    static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new() -> Self {
            let unique = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "image-bench-commands-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.path.join(name);
            fs::write(&path, bytes).expect("write fixture");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn candidate(path: &Path) -> Candidate {
        Candidate::new(path.to_path_buf())
    }

    fn warning_codes(warnings: &[Issue]) -> Vec<&str> {
        warnings.iter().map(|issue| issue.code.as_str()).collect()
    }

    #[test]
    fn unchanged_file_is_consistent() {
        let dir = TempDir::new();
        let path = dir.file("a.png", b"abcd");
        let pre = fs::metadata(&path).expect("metadata");
        let mut warnings = Vec::new();
        let consistent =
            finish_consistency(&candidate(&path), pre.len(), pre.modified().ok(), &mut warnings);
        assert!(consistent);
        assert!(warnings.is_empty());
    }

    #[test]
    fn size_change_marks_file_changed() {
        let dir = TempDir::new();
        let path = dir.file("a.png", b"abcd");
        let pre = fs::metadata(&path).expect("metadata");
        fs::write(&path, b"abcdefgh").expect("grow file");
        let mut warnings = Vec::new();
        let consistent =
            finish_consistency(&candidate(&path), pre.len(), pre.modified().ok(), &mut warnings);
        assert!(!consistent);
        assert_eq!(warning_codes(&warnings), ["FILE_CHANGED_DURING_READ"]);
    }

    #[test]
    fn mtime_change_marks_file_changed() {
        let dir = TempDir::new();
        let path = dir.file("a.png", b"abcd");
        let pre = fs::metadata(&path).expect("metadata");
        let earlier = pre
            .modified()
            .expect("mtime")
            .checked_sub(Duration::from_secs(60))
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let file = File::options().write(true).open(&path).expect("open");
        file.set_modified(earlier).expect("set mtime");
        drop(file);

        let mut warnings = Vec::new();
        let consistent =
            finish_consistency(&candidate(&path), pre.len(), pre.modified().ok(), &mut warnings);
        assert!(!consistent);
        assert_eq!(warning_codes(&warnings), ["FILE_CHANGED_DURING_READ"]);
    }

    #[test]
    fn vanished_file_marks_file_changed() {
        let dir = TempDir::new();
        let path = dir.file("a.png", b"abcd");
        let pre = fs::metadata(&path).expect("metadata");
        fs::remove_file(&path).expect("remove");
        let mut warnings = Vec::new();
        let consistent =
            finish_consistency(&candidate(&path), pre.len(), pre.modified().ok(), &mut warnings);
        assert!(!consistent);
        assert_eq!(warning_codes(&warnings), ["FILE_CHANGED_DURING_READ"]);
    }

    #[test]
    fn metadata_limit_degrades_instead_of_aborting() {
        let error = limit_error("metadata budget exhausted");
        let mut warnings = Vec::new();
        let output =
            metadata_failure(&error, "D:/a.jpg", &mut warnings).expect("degrade to limit");
        let value = serde_json::to_value(&output).expect("json");
        assert_eq!(value["supported"], true);
        assert_eq!(value["exif"]["state"], "limit");
        assert_eq!(value["gps"]["state"], "absent");
        assert_eq!(value["text"]["state"], "absent");
        assert_eq!(warning_codes(&warnings), ["METADATA_LIMIT_REACHED"]);
    }

    #[test]
    fn metadata_parse_failure_degrades_to_corrupt() {
        let error = BenchError::new("METADATA_PARSE_FAILED", "bad structure");
        let mut warnings = Vec::new();
        let output =
            metadata_failure(&error, "D:/a.jpg", &mut warnings).expect("degrade to corrupt");
        let value = serde_json::to_value(&output).expect("json");
        assert_eq!(value["exif"]["state"], "corrupt");
        assert_eq!(warning_codes(&warnings), ["METADATA_PARSE_FAILED"]);
    }

    #[test]
    fn io_failure_aborts_the_item() {
        let error = io_error("disk read failed");
        let mut warnings = Vec::new();
        let issue = metadata_failure(&error, "D:/a.jpg", &mut warnings).expect_err("abort");
        assert_eq!(issue.code, "IO_ERROR");
        assert!(warnings.is_empty());
    }
}
