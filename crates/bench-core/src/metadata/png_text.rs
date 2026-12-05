//! PNG metadata scan: `tEXt` / `iTXt`, `eXIf`, `iCCP`, and XMP presence.
//!
//! One bounded chunk pass. `zTXt` and compressed `iTXt` are never inflated;
//! a compressed entry is skipped and marked partial (SPEC §9.8).

use std::io::{Read, Seek};

use super::Presence;
use crate::errors::BenchError;
use crate::reader::BoundedReader;

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const XMP_KEYWORD: &str = "XML:com.adobe.xmp";

pub struct PngMeta {
    /// Decoded text entries in file order.
    pub text: Vec<(String, String)>,
    pub text_partial: bool,
    pub text_limit: bool,
    pub icc: Presence,
    pub xmp: Presence,
    /// Absolute offset and length of the first `eXIf` payload.
    pub exif: Option<(u64, u64)>,
    pub corrupt: bool,
}

pub fn scan<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<PngMeta, BenchError> {
    let mut meta = PngMeta {
        text: Vec::new(),
        text_partial: false,
        text_limit: false,
        icc: Presence::absent(),
        xmp: Presence::absent(),
        exif: None,
        corrupt: false,
    };

    let limits = *reader.limits();
    let file_len = reader.len();

    if file_len < 8 {
        meta.corrupt = true;
        return Ok(meta);
    }
    match reader.read_at(0, 8) {
        Ok(bytes) if bytes.as_slice() == SIGNATURE => {}
        Ok(_) => {
            meta.corrupt = true;
            return Ok(meta);
        }
        Err(error) if error.code == "METADATA_LIMIT_REACHED" => {
            meta.text_limit = true;
            meta.text_partial = true;
            return Ok(meta);
        }
        Err(error) if error.code == "DECODE_FAILED" => {
            meta.corrupt = true;
            return Ok(meta);
        }
        Err(error) => return Err(error),
    }

    let max_chunks = limits.max_png_chunks;
    let entry_limit = limits.max_text_entry_bytes;
    let entry_cap = limits.max_text_entries;

    let mut offset = 8u64;
    let mut chunks = 0usize;
    let mut saw_iend = false;

    while offset < file_len {
        if chunks >= max_chunks {
            meta.text_limit = true;
            meta.text_partial = true;
            break;
        }
        if offset.checked_add(8).map_or(true, |end| end > file_len) {
            meta.corrupt = true;
            break;
        }

        let head = match reader.read_at(offset, 8) {
            Ok(bytes) => bytes,
            Err(error) if error.code == "METADATA_LIMIT_REACHED" => {
                meta.text_limit = true;
                meta.text_partial = true;
                break;
            }
            Err(error) if error.code == "DECODE_FAILED" => {
                meta.corrupt = true;
                break;
            }
            Err(error) => return Err(error),
        };

        let data_len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let kind = [head[4], head[5], head[6], head[7]];
        let data_offset = offset + 8;
        let next = match data_offset
            .checked_add(data_len)
            .and_then(|value| value.checked_add(4))
        {
            Some(value) if value <= file_len => value,
            _ => {
                meta.corrupt = true;
                break;
            }
        };

        match &kind[..] {
            b"IHDR" => {}
            b"tEXt" | b"iTXt" => {
                if data_len > (entry_limit as u64).saturating_add(4096) {
                    meta.text_partial = true;
                } else if let Some((key, value, truncated, compressed)) = read_text(
                    reader,
                    data_offset,
                    data_len as usize,
                    entry_limit,
                    &kind[..] == b"iTXt",
                )? {
                    if truncated {
                        meta.text_partial = true;
                    }
                    if compressed {
                        meta.text_partial = true;
                    } else if key == XMP_KEYWORD {
                        meta.xmp = Presence::present(value.len() as u64);
                    } else if meta.text.len() >= entry_cap {
                        meta.text_limit = true;
                        meta.text_partial = true;
                    } else {
                        meta.text.push((key, value));
                    }
                } else {
                    meta.text_partial = true;
                }
            }
            b"iCCP" => {
                if meta.icc.is_absent() {
                    meta.icc = Presence::present(data_len);
                }
            }
            b"eXIf" => {
                if meta.exif.is_none() {
                    meta.exif = Some((data_offset, data_len));
                }
            }
            b"IEND" => {
                saw_iend = true;
                break;
            }
            _ => {}
        }

        offset = next;
        chunks += 1;
    }

    if !saw_iend && !meta.corrupt {
        meta.corrupt = true;
    }

    Ok(meta)
}

/// Return `(key, value, truncated, compressed)`. `None` means malformed.
fn read_text<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    offset: u64,
    len: usize,
    limit: usize,
    is_itxt: bool,
) -> Result<Option<(String, String, bool, bool)>, BenchError> {
    let data = match reader.read_at(offset, len) {
        Ok(bytes) => bytes,
        Err(error) if error.code == "METADATA_LIMIT_REACHED" => return Ok(None),
        Err(error) if error.code == "DECODE_FAILED" => return Ok(None),
        Err(error) => return Err(error),
    };

    let key_end = match data.iter().position(|&byte| byte == 0) {
        Some(index) => index,
        None => return Ok(None),
    };
    if key_end == 0 || key_end > 79 {
        return Ok(None);
    }
    let key = latin1(&data[..key_end]);

    if !is_itxt {
        let rest = &data[key_end + 1..];
        let (value_bytes, truncated) = take(rest, limit);
        return Ok(Some((
            key,
            latin1(value_bytes),
            truncated,
            false,
        )));
    }

    // iTXt: keyword NUL, compression flag, compression method, language NUL,
    // translated keyword NUL, text.
    if key_end + 3 > data.len() {
        return Ok(None);
    }
    let compressed = data[key_end + 1] != 0;
    if compressed {
        return Ok(Some((key, String::new(), false, true)));
    }
    let mut cursor = key_end + 3;
    cursor = match data[cursor..].iter().position(|&byte| byte == 0) {
        Some(index) => cursor + index + 1,
        None => return Ok(None),
    };
    cursor = match data[cursor..].iter().position(|&byte| byte == 0) {
        Some(index) => cursor + index + 1,
        None => return Ok(None),
    };
    let rest = &data[cursor..];
    let (value_bytes, truncated) = take(rest, limit);
    Ok(Some((
        key,
        String::from_utf8_lossy(value_bytes).into_owned(),
        truncated,
        false,
    )))
}

fn take(bytes: &[u8], limit: usize) -> (&[u8], bool) {
    if bytes.len() > limit {
        (&bytes[..limit], true)
    } else {
        (bytes, false)
    }
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| byte as char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Limits;

    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out
    }

    fn png(extra: &[u8]) -> Vec<u8> {
        let mut out = SIGNATURE.to_vec();
        out.extend_from_slice(&chunk(b"IHDR", &[0u8; 13]));
        out.extend_from_slice(extra);
        out.extend_from_slice(&chunk(b"IEND", &[]));
        out
    }

    fn itxt(key: &str, compressed: bool, text: &str) -> Vec<u8> {
        let mut data = key.as_bytes().to_vec();
        data.push(0);
        data.push(compressed as u8);
        data.push(0);
        data.extend_from_slice(&[0, 0]);
        data.extend_from_slice(text.as_bytes());
        chunk(b"iTXt", &data)
    }

    fn scan_bytes(bytes: Vec<u8>) -> PngMeta {
        let mut reader =
            BoundedReader::from_bytes(bytes, Limits::default()).expect("reader");
        scan(&mut reader).expect("png")
    }

    #[test]
    fn reads_text_and_presence() {
        let mut extra = Vec::new();
        extra.extend_from_slice(&chunk(b"tEXt", b"Software\0GIMP"));
        extra.extend_from_slice(&itxt("Title", false, "Hello"));
        extra.extend_from_slice(&chunk(b"iCCP", b"profile\0\0data"));
        extra.extend_from_slice(&chunk(b"eXIf", b"II*\0"));
        let meta = scan_bytes(png(&extra));

        assert!(!meta.corrupt);
        assert_eq!(meta.text.len(), 2);
        assert_eq!(meta.text[0].0, "Software");
        assert_eq!(meta.text[0].1, "GIMP");
        assert_eq!(meta.text[1].1, "Hello");
        assert_eq!(meta.icc.state, super::super::PresenceState::Present);
        assert!(meta.exif.is_some());
    }

    #[test]
    fn xmp_keyword_is_presence_not_text() {
        let meta = scan_bytes(png(&itxt(XMP_KEYWORD, false, "<x:xmpmeta/>")));
        assert!(meta.text.is_empty());
        assert_eq!(meta.xmp.state, super::super::PresenceState::Present);
        assert!(meta.xmp.bytes.expect("bytes") > 0);
    }

    #[test]
    fn compressed_itxt_is_skipped_and_partial() {
        let meta = scan_bytes(png(&itxt("Title", true, "ignored")));
        assert!(meta.text.is_empty());
        assert!(meta.text_partial);
    }

    #[test]
    fn entry_cap_marks_limit() {
        let mut extra = Vec::new();
        extra.extend_from_slice(&chunk(b"tEXt", b"A\0one"));
        extra.extend_from_slice(&chunk(b"tEXt", b"B\0two"));
        let limits = Limits {
            max_text_entries: 1,
            ..Limits::default()
        };
        let mut reader =
            BoundedReader::from_bytes(png(&extra), limits).expect("reader");
        let meta = scan(&mut reader).expect("png");
        assert_eq!(meta.text.len(), 1);
        assert!(meta.text_limit);
        assert!(meta.text_partial);
    }

    #[test]
    fn oversized_chunk_length_is_corrupt() {
        let mut bytes = SIGNATURE.to_vec();
        bytes.extend_from_slice(&chunk(b"IHDR", &[0u8; 13]));
        bytes.extend_from_slice(&1000u32.to_be_bytes());
        bytes.extend_from_slice(b"tEXt");
        let meta = scan_bytes(bytes);
        assert!(meta.corrupt);
    }

    #[test]
    fn malformed_text_is_partial() {
        let meta = scan_bytes(png(&chunk(b"tEXt", b"no-nul-here")));
        assert!(meta.text.is_empty());
        assert!(meta.text_partial);
    }
}
