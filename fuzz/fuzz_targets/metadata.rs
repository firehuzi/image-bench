#![no_main]

//! Fuzz `metadata::scan` on arbitrary bytes after detection.
//!
//! The CLI calls `metadata::scan` only for detected formats. The target keeps
//! the same shape so the EXIF / TIFF / PNG text / GIF / WebP scanners see
//! mutated container structures. Damaged metadata is reported through segment
//! states; the target checks that scanning never panics.

use std::io::Cursor;

use image_bench_core::detection::detect;
use image_bench_core::metadata;
use image_bench_core::reader::{BoundedReader, Limits};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let limits = Limits::default();
    let Ok(mut reader) = BoundedReader::new(Cursor::new(data), data.len() as u64, limits) else {
        return;
    };
    let prefix_len = (data.len() as u64).min(65_536) as usize;
    let Ok(prefix) = reader.read_prefix(prefix_len) else {
        return;
    };
    if let Some(format) = detect(&prefix).format() {
        let _ = metadata::scan(format, &mut reader);
    }
});
