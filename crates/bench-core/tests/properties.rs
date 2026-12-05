//! Deterministic property tests for the public parsing entry points.
//!
//! These tests do not add a property-testing dependency: a small SplitMix64
//! generator produces random inputs and mutations of signature-seeded inputs.
//! Every failure message carries the case index and a hex dump, so a failing
//! run is reproducible by rerunning the test (the seed is fixed per test).
//!
//! The properties are intentionally weak but total: for any byte string the
//! public entry points must not panic, must respect the reader budget, and
//! must return only documented states and error codes.

use image_bench_core::detection::{detect, Confidence, Detection, Format};
use image_bench_core::headers::parse_header;
use image_bench_core::metadata;
use image_bench_core::reader::{BoundedReader, Limits};

const CASES: usize = 2048;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() % bound as u64) as usize
        }
    }

    fn byte(&mut self) -> u8 {
        (self.next_u64() & 0xFF) as u8
    }

    fn bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = self.below(max_len + 1);
        (0..len).map(|_| self.byte()).collect()
    }
}

fn hex_prefix(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(64)
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Minimal prefixes that make `detect` return `Known` for each format family.
fn signature_corpus() -> Vec<Vec<u8>> {
    vec![
        b"\x89PNG\r\n\x1a\n".to_vec(),
        b"\xFF\xD8\xFF\xE0".to_vec(),
        b"GIF89a".to_vec(),
        b"RIFF\x00\x00\x00\x00WEBP".to_vec(),
        b"II*\x00".to_vec(),
        b"MM\x00*".to_vec(),
        b"BM\x00\x00".to_vec(),
        b"\x00\x00\x01\x00".to_vec(),
        b"\x00\x00\x02\x00".to_vec(),
        b"\x00\x00\x00\x18ftypavifavif".to_vec(),
        b"\x00\x00\x00\x18ftypheicheic".to_vec(),
        b"\x00\x00\x00\x18ftypmif1mif1".to_vec(),
        b"8BPS\x00\x01".to_vec(),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\">".to_vec(),
        b"II*\x00\x10\x00\x00\x00CR\x02\x00".to_vec(),
        b"IIRO".to_vec(),
        b"IIU\x00".to_vec(),
        b"FUJIFILMCCD-RAW 0201".to_vec(),
    ]
}

fn mutate(rng: &mut Rng, base: &[u8]) -> Vec<u8> {
    let mut out = base.to_vec();
    let operations = 1 + rng.below(6);
    for _ in 0..operations {
        match rng.below(6) {
            0 => {
                let position = rng.below(out.len() + 1);
                out.insert(position, rng.byte());
            }
            1 => {
                if !out.is_empty() {
                    let keep = rng.below(out.len());
                    out.truncate(keep);
                }
            }
            2 => {
                if !out.is_empty() {
                    let position = rng.below(out.len());
                    out[position] ^= 1 << rng.below(8);
                }
            }
            3 => {
                let count = 1 + rng.below(64);
                for _ in 0..count {
                    out.push(rng.byte());
                }
            }
            4 => {
                if !out.is_empty() {
                    let position = rng.below(out.len());
                    out[position] = rng.byte();
                }
            }
            _ => {
                let count = rng.below(32);
                let chunk: Vec<u8> = (0..count).map(|_| rng.byte()).collect();
                let position = rng.below(out.len() + 1);
                out.splice(position..position, chunk);
            }
        }
    }
    out
}

fn seeded_reader(bytes: Vec<u8>) -> BoundedReader<std::io::Cursor<Vec<u8>>> {
    BoundedReader::from_bytes(bytes, Limits::default()).expect("reader accepts the input size")
}

fn detect_prefix(
    reader: &mut BoundedReader<std::io::Cursor<Vec<u8>>>,
    max_len: usize,
) -> Vec<u8> {
    reader
        .read_prefix(max_len)
        .expect("prefix read stays within the default budget")
}

fn is_documented_parse_error(code: &str) -> bool {
    matches!(
        code,
        "DECODE_FAILED" | "METADATA_LIMIT_REACHED" | "IO_ERROR" | "FILE_TOO_LARGE"
    )
}

#[test]
fn detection_is_total_and_self_consistent() {
    let mut rng = Rng::new(0x1000_0001);
    for case in 0..CASES {
        let bytes = rng.bytes(4096);
        let detection = detect(&bytes);
        let context = format!("case {case}: {}", hex_prefix(&bytes));
        match detection {
            Detection::Known { format, confidence } => {
                assert!(
                    !format.name().is_empty() && !format.mime().is_empty(),
                    "known format must name itself; {context}"
                );
                assert_ne!(confidence, Confidence::None, "known format needs confidence; {context}");
            }
            Detection::Unknown | Detection::IncompleteSignature => {
                assert_eq!(detection.format(), None, "unconfirmed format; {context}");
                assert_eq!(detection.confidence(), Confidence::None, "unconfirmed confidence; {context}");
            }
        }
    }
}

#[test]
fn known_detection_survives_any_suffix() {
    let mut rng = Rng::new(0x1000_0002);
    for case in 0..CASES {
        let prefix = rng.bytes(256);
        let suffix = rng.bytes(256);
        if let Detection::Known { format, .. } = detect(&prefix) {
            let mut joined = prefix.clone();
            joined.extend_from_slice(&suffix);
            let context = format!("case {case}: {}", hex_prefix(&joined));
            assert_eq!(
                detect(&joined).format(),
                Some(format),
                "appending bytes must not erase a confirmed signature; {context}"
            );
        }
    }
}

#[test]
fn read_at_never_leaves_the_file_or_budget() {
    let mut rng = Rng::new(0x1000_0003);
    let budget = Limits::default().max_metadata_bytes;
    for case in 0..CASES {
        let bytes = rng.bytes(4096);
        let file_len = bytes.len() as u64;
        let offset = rng.next_u64() % (file_len + 64);
        let len = rng.below(300);
        let context = format!("case {case}: len {file_len}, offset {offset}, read {len}");
        let mut reader = seeded_reader(bytes);
        match reader.read_at(offset, len) {
            Ok(out) => {
                assert_eq!(out.len(), len, "successful read returns requested length; {context}");
                assert!(
                    offset + len as u64 <= file_len,
                    "successful read stays inside the file; {context}"
                );
                assert!(reader.used() <= budget, "reader budget respected; {context}");
            }
            Err(error) => {
                assert!(is_documented_parse_error(error.code), "unexpected error code {}; {context}", error.code);
            }
        }
    }
}

#[test]
fn header_parsing_is_total_on_mutated_signatures() {
    let mut rng = Rng::new(0x1000_0004);
    let corpus = signature_corpus();
    for case in 0..CASES {
        let seed = &corpus[rng.below(corpus.len())];
        let bytes = mutate(&mut rng, seed);
        let mut reader = seeded_reader(bytes);
        let prefix = detect_prefix(&mut reader, 4096);
        if let Some(format) = detect(&prefix).format() {
            let context = format!("case {case}, format {format:?}, prefix {}", hex_prefix(&prefix));
            match parse_header(format, &mut reader) {
                Ok(_header) => {}
                Err(error) => {
                    assert!(is_documented_parse_error(error.code), "unexpected header error {}; {context}", error.code);
                }
            }
        }
    }
}

#[test]
fn metadata_scanning_is_total_on_mutated_signatures() {
    let mut rng = Rng::new(0x1000_0005);
    let corpus = signature_corpus();
    for case in 0..CASES {
        let seed = &corpus[rng.below(corpus.len())];
        let bytes = mutate(&mut rng, seed);
        let mut reader = seeded_reader(bytes);
        let prefix = detect_prefix(&mut reader, 4096);
        if let Some(format) = detect(&prefix).format() {
            let context = format!("case {case}, format {format:?}, prefix {}", hex_prefix(&prefix));
            match metadata::scan(format, &mut reader) {
                Ok(scan) => {
                    for warning in scan.warnings {
                        assert!(
                            warning.code == metadata::WARN_PARSE_FAILED
                                || warning.code == metadata::WARN_LIMIT_REACHED,
                            "unexpected metadata warning {}; {context}",
                            warning.code
                        );
                    }
                    assert_eq!(scan.supported, scan.reason.is_none(), "reason only for unsupported formats; {context}");
                }
                Err(error) => {
                    assert!(is_documented_parse_error(error.code), "unexpected metadata error {}; {context}", error.code);
                }
            }
        }
    }
}

#[test]
fn extension_matching_is_total_and_case_insensitive() {
    let mut rng = Rng::new(0x1000_0006);
    for case in 0..CASES {
        let format = Format::ALL[rng.below(Format::ALL.len())];
        let name: String = (0..rng.below(16)).map(|_| rng.byte() as char).collect();
        let context = format!("case {case}, format {format:?}, name {name:?}");
        assert!(
            format.extension_matches(Some(&name)).is_some(),
            "a present extension always has a verdict; {context}"
        );
        let canonical = format.extensions()[rng.below(format.extensions().len())];
        let upper = canonical.to_ascii_uppercase();
        assert_eq!(
            format.extension_matches(Some(&upper)),
            Some(true),
            "canonical extension compares case-insensitively; {context}"
        );
    }
    assert_eq!(Format::Png.extension_matches(None), None, "missing extension has no verdict");
}
