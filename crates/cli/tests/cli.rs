//! Black-box CLI tests (SPEC §13.2). Every fixture is generated in a fresh
//! temporary directory; nothing is written to the repository.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

use serde_json::Value;

static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        let unique = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "image-bench-cli-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(&path, bytes).expect("write fixture");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    Command::new(env!("CARGO_BIN_EXE_image-bench"))
        .args(args)
        .output()
        .expect("run image-bench")
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8")
}

fn json(output: &Output) -> Value {
    let text = stdout_text(output);
    serde_json::from_str(&text).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON: {error}\nstdout:\n{text}\nstderr:\n{}",
            stderr_text(output)
        )
    })
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}

fn png(width: u32, height: u32, color_type: u8, extra: &[u8]) -> Vec<u8> {
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8);
    ihdr.push(color_type);
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(extra);
    out.extend(png_chunk(b"IEND", &[]));
    out
}

fn jpeg_with_make(make: &str) -> Vec<u8> {
    // TIFF little endian, IFD0 with a single ASCII Make tag.
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\x00");
    tiff.extend_from_slice(&8u32.to_le_bytes());
    tiff.extend_from_slice(&1u16.to_le_bytes());
    let value_offset: u32 = 8 + 2 + 12 + 4;
    tiff.extend_from_slice(&271u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&((make.len() + 1) as u32).to_le_bytes());
    tiff.extend_from_slice(&value_offset.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(make.as_bytes());
    tiff.push(0);

    let mut app1 = b"Exif\x00\x00".to_vec();
    app1.extend_from_slice(&tiff);
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&app1);
    out.extend_from_slice(&[0xFF, 0xC0]);
    out.extend_from_slice(&17u16.to_be_bytes());
    out.push(8);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&2u16.to_be_bytes());
    out.extend_from_slice(&[3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn jpeg_with_corrupt_exif() -> Vec<u8> {
    let mut app1 = b"Exif\x00\x00".to_vec();
    app1.extend_from_slice(b"junk");
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&app1);
    out.extend_from_slice(&[0xFF, 0xC0]);
    out.extend_from_slice(&17u16.to_be_bytes());
    out.push(8);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&2u16.to_be_bytes());
    out.extend_from_slice(&[3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn tiff_with_gps() -> Vec<u8> {
    let ifd0_count = 3u16;
    let ifd0_offset = 8u32;
    let gps_offset = ifd0_offset + 2 + ifd0_count as u32 * 12 + 4;
    let gps_count = 4u16;
    let after_gps = gps_offset + 2 + gps_count as u32 * 12 + 4;
    let lat_offset = after_gps;
    let lon_offset = lat_offset + 24;

    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\x00");
    tiff.extend_from_slice(&ifd0_offset.to_le_bytes());
    tiff.extend_from_slice(&ifd0_count.to_le_bytes());
    tiff.extend_from_slice(&256u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&2u32.to_le_bytes());
    tiff.extend_from_slice(&257u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&34853u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&gps_offset.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(&gps_count.to_le_bytes());
    // LatitudeRef ASCII, count 2, inline "N\0"
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&2u32.to_le_bytes());
    tiff.extend_from_slice(b"N\x00\x00\x00");
    // Latitude 3 rationals
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&5u16.to_le_bytes());
    tiff.extend_from_slice(&3u32.to_le_bytes());
    tiff.extend_from_slice(&lat_offset.to_le_bytes());
    // LongitudeRef
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&2u32.to_le_bytes());
    tiff.extend_from_slice(b"E\x00\x00\x00");
    // Longitude 3 rationals
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&5u16.to_le_bytes());
    tiff.extend_from_slice(&3u32.to_le_bytes());
    tiff.extend_from_slice(&lon_offset.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    for (numerator, denominator) in [
        (31u32, 1u32),
        (13, 1),
        (4944, 100),
        (121, 1),
        (28, 1),
        (2532, 100),
    ] {
        tiff.extend_from_slice(&numerator.to_le_bytes());
        tiff.extend_from_slice(&denominator.to_le_bytes());
    }
    tiff
}

fn bmp() -> Vec<u8> {
    let mut out = vec![0u8; 54];
    out[0] = b'B';
    out[1] = b'M';
    out[2..6].copy_from_slice(&54u32.to_le_bytes());
    out[10..14].copy_from_slice(&54u32.to_le_bytes());
    out[14..18].copy_from_slice(&40u32.to_le_bytes());
    out[18..22].copy_from_slice(&2i32.to_le_bytes());
    out[22..26].copy_from_slice(&1i32.to_le_bytes());
    out[26..28].copy_from_slice(&1u16.to_le_bytes());
    out[28..30].copy_from_slice(&24u16.to_le_bytes());
    out
}

#[test]
fn version_and_help_are_text_with_exit_zero() {
    let version = run(["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert!(stdout_text(&version).contains("image-bench 0.1.0"));
    assert!(stderr_text(&version).is_empty());

    let help = run(["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout_text(&help).contains("identify"));
    assert!(stdout_text(&help).contains("meta"));
}

#[test]
fn missing_command_emits_invalid_argument_envelope() {
    let output = run(Vec::<&str>::new());
    assert_eq!(output.status.code(), Some(1));
    let value = json(&output);
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["status"], "error");
    assert_eq!(value["command"], Value::Null);
    assert_eq!(value["data"], Value::Null);
    assert_eq!(value["errors"][0]["code"], "INVALID_ARGUMENT");
}

#[test]
fn unknown_flag_emits_invalid_argument_envelope() {
    let output = run(["identify", "--bogus"]);
    assert_eq!(output.status.code(), Some(1));
    let value = json(&output);
    assert_eq!(value["status"], "error");
    assert_eq!(value["command"], "identify");
    assert_eq!(value["errors"][0]["code"], "INVALID_ARGUMENT");
}

#[test]
fn identify_detects_png_stored_as_jpg() {
    let dir = TempDir::new();
    let path = dir.file("photo.jpg", &png(640, 480, 6, &[]));

    let output = run([OsStr::new("identify"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["status"], "success");
    let item = &value["data"]["items"][0];
    assert_eq!(item["declared_extension"], "jpg");
    assert_eq!(item["detected_format"], "png");
    assert_eq!(item["mime"], "image/png");
    assert_eq!(item["is_image"], true);
    assert_eq!(item["confidence"], "certain");
    assert_eq!(item["extension_matches"], false);
    assert_eq!(item["width"], 640);
    assert_eq!(item["height"], 480);
    assert_eq!(item["damaged"], false);
    assert_eq!(item["consistent"], true);
    assert!(stderr_text(&output).is_empty());
}

#[test]
fn identify_unknown_and_empty_files_are_successes() {
    let dir = TempDir::new();
    let empty = dir.file("empty.bin", b"");
    let notes = dir.file("notes.txt", b"hello world");

    let output = run([
        OsStr::new("identify"),
        empty.as_os_str(),
        notes.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["data"]["count"], 2);
    for item in value["data"]["items"].as_array().expect("items") {
        assert_eq!(item["detected_format"], Value::Null);
        assert_eq!(item["confidence"], "none");
        assert_eq!(item["is_image"], false);
        assert_eq!(item["damaged"], false);
    }
}

#[test]
fn incomplete_signature_is_a_file_error() {
    let dir = TempDir::new();
    let path = dir.file("prefix.png", b"\x89PNG");

    let output = run([OsStr::new("identify"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(2));
    let value = json(&output);
    assert_eq!(value["status"], "error");
    assert_eq!(value["data"], Value::Null);
    assert_eq!(value["errors"][0]["code"], "DECODE_FAILED");
}

#[test]
fn damaged_header_is_a_warning_not_an_error() {
    let dir = TempDir::new();
    let path = dir.file("damaged.png", b"\x89PNG\r\n\x1a\n");

    let output = run([OsStr::new("identify"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["status"], "success");
    let item = &value["data"]["items"][0];
    assert_eq!(item["detected_format"], "png");
    assert_eq!(item["damaged"], true);
    assert_eq!(item["width"], Value::Null);
    assert_eq!(value["warnings"][0]["code"], "HEADER_PARSE_FAILED");
    assert!(stderr_text(&output).is_empty());
}

#[test]
fn meta_bmp_reports_not_implemented_without_warnings() {
    let dir = TempDir::new();
    let path = dir.file("simple.bmp", &bmp());

    let output = run([OsStr::new("meta"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    let item = &value["data"]["items"][0];
    assert_eq!(item["format"], "bmp");
    assert_eq!(item["bit_depth"], 24);
    assert_eq!(item["bit_depth_basis"], "bits_per_pixel");
    assert_eq!(item["metadata"]["supported"], false);
    assert_eq!(item["metadata"]["reason"], "format_metadata_not_implemented");
    assert_eq!(value["warnings"], serde_json::json!([]));
}

#[test]
fn meta_unknown_file_is_not_an_image() {
    let dir = TempDir::new();
    let path = dir.file("notes.txt", b"hello");

    let output = run([OsStr::new("meta"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    let item = &value["data"]["items"][0];
    assert_eq!(item["format"], Value::Null);
    assert_eq!(item["metadata"]["supported"], false);
    assert_eq!(item["metadata"]["reason"], "not_an_image");
    assert_eq!(value["warnings"], serde_json::json!([]));
}

#[test]
fn meta_reads_exif_camera_fields() {
    let dir = TempDir::new();
    let path = dir.file("photo.jpg", &jpeg_with_make("Canon"));

    let output = run([OsStr::new("meta"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    let item = &value["data"]["items"][0];
    assert_eq!(item["format"], "jpeg");
    assert_eq!(item["width"], 2);
    assert_eq!(item["height"], 1);
    assert_eq!(item["bit_depth"], 8);
    assert_eq!(item["bit_depth_basis"], "per_channel");
    assert_eq!(item["metadata"]["supported"], true);
    assert_eq!(item["metadata"]["exif"]["state"], "parsed");
    assert_eq!(item["metadata"]["exif"]["camera"]["make"], "Canon");
    assert_eq!(item["metadata"]["gps"]["state"], "absent");
}

#[test]
fn meta_corrupt_exif_keeps_base_fields_and_warns() {
    let dir = TempDir::new();
    let path = dir.file("corrupt.jpg", &jpeg_with_corrupt_exif());

    let output = run([OsStr::new("meta"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    let item = &value["data"]["items"][0];
    assert_eq!(item["width"], 2);
    assert_eq!(item["metadata"]["exif"]["state"], "corrupt");
    assert!(value["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .any(|warning| warning["code"] == "METADATA_PARSE_FAILED"));
}

#[test]
fn meta_reads_gps_and_redacts_on_request() {
    let dir = TempDir::new();
    let path = dir.file("gps.tiff", &tiff_with_gps());

    let plain = run([OsStr::new("meta"), path.as_os_str()]);
    assert_eq!(plain.status.code(), Some(0));
    let value = json(&plain);
    let gps = &value["data"]["items"][0]["metadata"]["gps"];
    assert_eq!(gps["state"], "parsed");
    let latitude = gps["latitude"].as_f64().expect("latitude");
    assert!((latitude - 31.2304).abs() < 1e-6);

    let redacted = run([
        OsStr::new("meta"),
        path.as_os_str(),
        OsStr::new("--redact"),
        OsStr::new("gps"),
    ]);
    assert_eq!(redacted.status.code(), Some(0));
    let value = json(&redacted);
    let gps = &value["data"]["items"][0]["metadata"]["gps"];
    assert_eq!(gps["state"], "redacted");
    assert!(gps.get("latitude").is_none());
    assert!(gps.get("longitude").is_none());
    assert!(stderr_text(&redacted).is_empty());
}

#[test]
fn table_redaction_hides_coordinates() {
    let dir = TempDir::new();
    let path = dir.file("gps.tiff", &tiff_with_gps());

    let output = run([
        OsStr::new("meta"),
        path.as_os_str(),
        OsStr::new("--redact"),
        OsStr::new("gps"),
        OsStr::new("--format"),
        OsStr::new("table"),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout_text(&output);
    assert!(text.contains("redacted"));
    assert!(!text.contains("31.2304"));
    assert!(!text.contains("121.4737"));
}

#[test]
fn max_files_truncates_after_sorting() {
    let dir = TempDir::new();
    for name in ["d.png", "b.png", "c.png", "a.png"] {
        dir.file(name, &png(2, 1, 6, &[]));
    }

    let output = run([
        OsStr::new("identify"),
        dir.path().as_os_str(),
        OsStr::new("--max-files"),
        OsStr::new("2"),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["data"]["truncated"], true);
    assert_eq!(value["data"]["count"], 2);
    let paths: Vec<String> = value["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| item["path"].as_str().expect("path").to_string())
        .collect();
    assert!(paths[0].ends_with("/a.png"));
    assert!(paths[1].ends_with("/b.png"));
    assert!(value["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .any(|warning| warning["code"] == "SCAN_TRUNCATED"));
}

#[test]
fn duplicate_inputs_are_preserved() {
    let dir = TempDir::new();
    let path = dir.file("a.png", &png(2, 1, 6, &[]));

    let output = run([
        OsStr::new("identify"),
        path.as_os_str(),
        path.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["data"]["count"], 2);
    assert_eq!(value["data"]["inputs"].as_array().expect("inputs").len(), 2);
}

#[test]
fn partial_status_when_one_input_fails() {
    let dir = TempDir::new();
    let good = dir.file("a.png", &png(2, 1, 6, &[]));
    let missing = dir.path().join("missing.png");

    let output = run([
        OsStr::new("identify"),
        good.as_os_str(),
        missing.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(3));
    let value = json(&output);
    assert_eq!(value["status"], "partial");
    assert_eq!(value["data"]["count"], 1);
    assert_eq!(value["errors"][0]["code"], "FILE_NOT_FOUND");
}

#[test]
fn directory_recursion_is_opt_in() {
    let dir = TempDir::new();
    dir.file("root.png", &png(2, 1, 6, &[]));
    dir.file("sub/child.png", &png(2, 1, 6, &[]));

    let shallow = run([OsStr::new("identify"), dir.path().as_os_str()]);
    let value = json(&shallow);
    assert_eq!(value["data"]["count"], 1);

    let deep = run([
        OsStr::new("identify"),
        dir.path().as_os_str(),
        OsStr::new("--recursive"),
    ]);
    let value = json(&deep);
    assert_eq!(value["data"]["count"], 2);
}

#[test]
fn table_output_is_plain_text() {
    let dir = TempDir::new();
    let path = dir.file("a.png", &png(2, 1, 6, &[]));

    let output = run([
        OsStr::new("identify"),
        path.as_os_str(),
        OsStr::new("--format"),
        OsStr::new("table"),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout_text(&output);
    assert!(text.starts_with("PATH\tFORMAT"));
    assert!(serde_json::from_str::<Value>(&text).is_err());
}

#[test]
fn table_argument_errors_keep_stdout_empty() {
    let output = run([
        OsStr::new("identify"),
        OsStr::new("--bogus"),
        OsStr::new("--format"),
        OsStr::new("table"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(stderr_text(&output).contains("unexpected argument"));
}

#[test]
fn meta_reads_png_text_entries() {
    let dir = TempDir::new();
    let text_chunk = png_chunk(b"tEXt", b"Software\x00Firmware 1.0");
    let path = dir.file("text.png", &png(2, 1, 6, &text_chunk));

    let output = run([OsStr::new("meta"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    let text = &value["data"]["items"][0]["metadata"]["text"];
    assert_eq!(text["state"], "parsed");
    assert_eq!(text["entries"]["Software"], "Firmware 1.0");
}

#[test]
fn max_depth_truncates_nested_directories() {
    let dir = TempDir::new();
    dir.file("a.png", &png(2, 1, 6, &[]));
    dir.file("sub/b.png", &png(2, 1, 6, &[]));
    dir.file("sub/deep/c.png", &png(2, 1, 6, &[]));

    let output = run([
        OsStr::new("identify"),
        dir.path().as_os_str(),
        OsStr::new("--recursive"),
        OsStr::new("--max-depth"),
        OsStr::new("1"),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["data"]["count"], 2);
    assert_eq!(value["data"]["truncated"], true);
    assert!(value["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .any(|warning| warning["code"] == "SCAN_TRUNCATED"));
}

#[cfg(unix)]
#[test]
fn symlinks_are_skipped_with_a_warning() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new();
    let target = dir.file("target.png", &png(2, 1, 6, &[]));
    symlink(&target, dir.path().join("link.png")).expect("create symlink");

    let output = run([OsStr::new("identify"), dir.path().as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["data"]["count"], 1);
    assert!(value["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .any(|warning| warning["code"] == "LINK_SKIPPED"));
}

#[test]
fn oversized_file_is_a_file_error() {
    let dir = TempDir::new();
    let path = dir.path().join("huge.png");
    let file = fs::File::create(&path).expect("create");
    file.set_len(300 * 1024 * 1024).expect("set length");

    let output = run([OsStr::new("identify"), path.as_os_str()]);
    assert_eq!(output.status.code(), Some(2));
    let value = json(&output);
    assert_eq!(value["status"], "error");
    assert_eq!(value["errors"][0]["code"], "FILE_TOO_LARGE");
}

#[test]
fn empty_directory_is_a_success_with_zero_items() {
    let dir = TempDir::new();

    let output = run([OsStr::new("identify"), dir.path().as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    assert_eq!(value["status"], "success");
    assert_eq!(value["data"]["count"], 0);
    assert_eq!(value["data"]["items"], serde_json::json!([]));
}

#[test]
fn relative_input_paths_are_reported_as_absolute() {
    let dir = TempDir::new();
    dir.file("a.png", &png(2, 1, 6, &[]));

    let output = Command::new(env!("CARGO_BIN_EXE_image-bench"))
        .current_dir(dir.path())
        .args(["identify", "a.png"])
        .output()
        .expect("run image-bench");
    assert_eq!(output.status.code(), Some(0));
    let value = json(&output);
    let reported = value["data"]["items"][0]["path"]
        .as_str()
        .expect("path")
        .to_string();
    assert!(reported.starts_with('/') || reported.contains(":/"));
    assert!(!reported.contains('\\'));
    assert!(reported.ends_with("/a.png"));
}

#[test]
fn concurrent_modification_reports_inconsistent_with_warning() {
    // Semi-automatic: a writer thread toggles the file size while `meta` runs.
    // The invariant is checked on every item that is produced; the test only
    // claims detection when it actually observes `consistent == false`. If the
    // race never lands (file cannot be opened for writing, or the filesystem's
    // mtime granularity is too coarse), the test passes with a note rather than
    // failing, matching the "may skip" requirement for this case.
    let dir = TempDir::new();

    // A valid JPEG padded past the 4 KiB detection prefix so the last-byte
    // toggling never shortens anything the parser reads.
    let mut bytes = jpeg_with_make("Concurrency");
    bytes.resize(8192, 0);
    let path = dir.file("racy.jpg", &bytes);
    let size = fs::metadata(&path).expect("metadata").len();

    let writer = match fs::OpenOptions::new().write(true).open(&path) {
        Ok(file) => file,
        Err(error) => {
            eprintln!(
                "note: cannot open fixture for writing ({error}); skipping concurrency check"
            );
            return;
        }
    };

    let stop = Arc::new(AtomicBool::new(false));
    let writer_thread = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let mut grown = false;
            while !stop.load(Ordering::Relaxed) {
                let target = if grown { size } else { size + 1 };
                if writer.set_len(target).is_err() {
                    break;
                }
                grown = !grown;
            }
        })
    };

    let mut observed = false;
    let mut violation: Option<String> = None;
    for _ in 0..12 {
        let output = run([OsStr::new("meta"), path.as_os_str()]);
        let stdout = stdout_text(&output);
        // A clean run — success, partial, or a per-file error — still prints a
        // JSON envelope. Anything else (a panic exits 101 with empty stdout, a
        // kill leaves no envelope) is a crash while the file was being
        // modified, and must fail the test rather than be counted as "not
        // observed" by the skip path below.
        let Ok(value) = serde_json::from_str::<Value>(&stdout) else {
            panic!(
                "image-bench did not print a JSON envelope while the file was modified \
                 (exit {:?}):\nstdout:\n{stdout}\nstderr:\n{}",
                output.status.code(),
                stderr_text(&output)
            );
        };
        let Some(item) = value["data"]["items"]
            .as_array()
            .and_then(|items| items.first())
        else {
            continue;
        };
        let consistent = item["consistent"].as_bool().unwrap_or(true);
        let warned = value["warnings"]
            .as_array()
            .map(|warnings| {
                warnings
                    .iter()
                    .any(|warning| warning["code"] == "FILE_CHANGED_DURING_READ")
            })
            .unwrap_or(false);
        // `consistent` must be exactly the negation of the warning's presence.
        if (consistent && warned) || (!consistent && !warned) {
            violation = Some(format!(
                "consistent={consistent}, FILE_CHANGED_DURING_READ={warned}"
            ));
            break;
        }
        if !consistent {
            observed = true;
            eprintln!("note: observed consistent=false with FILE_CHANGED_DURING_READ");
            break;
        }
    }

    stop.store(true, Ordering::Relaxed);
    let _ = writer_thread.join();

    if let Some(message) = violation {
        panic!("consistency flag and warning disagree: {message}");
    }
    if !observed {
        eprintln!("note: concurrent modification not observed in 12 attempts; treated as skipped");
    }
}

#[test]
fn unreadable_input_reports_permission_denied_or_skips() {
    // Semi-automatic, like the concurrent-modification case: Windows applies a
    // deny-read ACL with `icacls`; Unix drops the file mode to 000. If the
    // environment can still read the file (root / elevated token) or the ACL
    // cannot be applied, the test prints a note and passes rather than
    // claiming the permission path was exercised.
    let dir = TempDir::new();
    let path = dir.file("locked.jpg", &jpeg_with_make("Locked"));

    if !lock_read(&path) {
        eprintln!("note: could not make the fixture unreadable; skipping permission check");
        return;
    }
    let output = run([OsStr::new("identify"), path.as_os_str()]);
    unlock_read(&path);

    let value = json(&output);
    if value["status"] == "success" {
        eprintln!("note: fixture stayed readable (elevated token?); skipped permission check");
        return;
    }
    assert_eq!(
        output.status.code(),
        Some(2),
        "one unreadable input should be a plain error"
    );
    assert_eq!(value["status"], "error");
    assert_eq!(value["data"], Value::Null);
    let errors = value["errors"].as_array().expect("errors");
    assert!(
        errors
            .iter()
            .any(|issue| issue["code"] == "PERMISSION_DENIED"),
        "expected PERMISSION_DENIED, got {errors:?}"
    );
    assert!(value["warnings"].as_array().expect("warnings").is_empty());
}

/// Make a fixture unreadable by the current process. Returns false when the
/// platform cannot do it, so the caller can skip instead of failing.
#[cfg(unix)]
fn lock_read(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).is_ok()
}

#[cfg(unix)]
fn unlock_read(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(windows)]
fn windows_user() -> Option<String> {
    let user = std::env::var("USERNAME").ok().filter(|user| !user.is_empty())?;
    Some(match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.is_empty() => format!("{domain}\\{user}"),
        _ => user,
    })
}

#[cfg(windows)]
fn lock_read(path: &Path) -> bool {
    let Some(user) = windows_user() else {
        return false;
    };
    Command::new("icacls")
        .arg(path)
        .arg("/deny")
        .arg(format!("{user}:(R)"))
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn unlock_read(path: &Path) {
    if let Some(user) = windows_user() {
        let _ = Command::new("icacls")
            .arg(path)
            .arg("/remove:d")
            .arg(user)
            .output();
    }
}

#[cfg(not(any(unix, windows)))]
fn lock_read(_path: &Path) -> bool {
    false
}

#[cfg(not(any(unix, windows)))]
fn unlock_read(_path: &Path) {}
