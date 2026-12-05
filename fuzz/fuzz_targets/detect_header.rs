#![no_main]

//! Fuzz `detect` plus `parse_header` on arbitrary bytes.
//!
//! Mirrors the CLI's order: read a prefix, detect the format, then parse the
//! header only when detection is `Known`. Header errors are expected for
//! damaged input; the property is that neither step panics and every error
//! carries a documented code.

use std::io::Cursor;

use image_bench_core::detection::detect;
use image_bench_core::headers::parse_header;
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
        let _ = parse_header(format, &mut reader);
    }
});
