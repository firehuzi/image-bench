//! Container-level metadata: locating embedded EXIF, and reporting ICC / XMP /
//! IPTC presence. Content is never parsed here.
//!
//! JPEG segment walks, GIF comment blocks, and WebP chunks all go through
//! [`BoundedReader`]; nothing is read past a validated length.

use std::io::{Read, Seek};

use super::Presence;
use crate::errors::BenchError;
use crate::reader::BoundedReader;

const XMP_NS: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const ICC_ID: &[u8] = b"ICC_PROFILE\0";
const PHOTOSHOP_ID: &[u8] = b"Photoshop 3.0\0";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContainerMeta {
    pub icc: Presence,
    pub xmp: Presence,
    pub iptc: Presence,
    /// Absolute offset and length of the embedded EXIF payload.
    pub exif: Option<(u64, u64)>,
    pub comment: Option<String>,
    pub comment_partial: bool,
    pub limit_hit: bool,
    pub corrupt: bool,
}

enum Step {
    Bytes(Vec<u8>),
    Limit,
    Bad,
}

fn read_step<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    offset: u64,
    len: usize,
) -> Result<Step, BenchError> {
    match reader.read_at(offset, len) {
        Ok(bytes) => Ok(Step::Bytes(bytes)),
        Err(error) if error.code == "METADATA_LIMIT_REACHED" => Ok(Step::Limit),
        Err(error) if error.code == "DECODE_FAILED" => Ok(Step::Bad),
        Err(error) => Err(error),
    }
}

enum ByteOut {
    Byte(u8),
    Limit,
    Bad,
}

fn read_byte<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    offset: u64,
) -> Result<ByteOut, BenchError> {
    match read_step(reader, offset, 1)? {
        Step::Bytes(bytes) => Ok(ByteOut::Byte(bytes[0])),
        Step::Limit => Ok(ByteOut::Limit),
        Step::Bad => Ok(ByteOut::Bad),
    }
}

fn be_u16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// JPEG: walk segments up to SOS. APP1 / APP2 / APP13 carry the payloads.
pub fn scan_jpeg<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
) -> Result<ContainerMeta, BenchError> {
    let mut meta = ContainerMeta::default();
    let file_len = reader.len();
    if file_len < 2 {
        meta.corrupt = true;
        return Ok(meta);
    }
    let soi = match read_step(reader, 0, 2)? {
        Step::Bytes(bytes) => bytes,
        Step::Limit => {
            meta.limit_hit = true;
            return Ok(meta);
        }
        Step::Bad => {
            meta.corrupt = true;
            return Ok(meta);
        }
    };
    if soi[0] != 0xFF || soi[1] != 0xD8 {
        meta.corrupt = true;
        return Ok(meta);
    }

    let limits = *reader.limits();
    let max_segments = limits.max_jpeg_segments;
    let mut offset = 2u64;
    let mut segments = 0usize;

    while offset < file_len {
        if segments >= max_segments {
            meta.limit_hit = true;
            break;
        }
        if offset.checked_add(2).map_or(true, |end| end > file_len) {
            break;
        }

        let first = match read_byte(reader, offset)? {
            ByteOut::Byte(value) => value,
            ByteOut::Limit => {
                meta.limit_hit = true;
                break;
            }
            ByteOut::Bad => {
                meta.corrupt = true;
                break;
            }
        };
        if first != 0xFF {
            meta.corrupt = true;
            break;
        }
        offset += 1;

        let mut marker = match read_byte(reader, offset)? {
            ByteOut::Byte(value) => value,
            ByteOut::Limit => {
                meta.limit_hit = true;
                break;
            }
            ByteOut::Bad => {
                meta.corrupt = true;
                break;
            }
        };
        offset += 1;
        while marker == 0xFF {
            if offset >= file_len {
                break;
            }
            marker = match read_byte(reader, offset)? {
                ByteOut::Byte(value) => value,
                ByteOut::Limit => {
                    meta.limit_hit = true;
                    break;
                }
                ByteOut::Bad => {
                    meta.corrupt = true;
                    break;
                }
            };
            offset += 1;
        }

        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            segments += 1;
            continue;
        }
        if offset.checked_add(2).map_or(true, |end| end > file_len) {
            meta.corrupt = true;
            break;
        }

        let length = match read_step(reader, offset, 2)? {
            Step::Bytes(bytes) => be_u16(&bytes) as u64,
            Step::Limit => {
                meta.limit_hit = true;
                break;
            }
            Step::Bad => {
                meta.corrupt = true;
                break;
            }
        };
        if length < 2 {
            meta.corrupt = true;
            break;
        }
        let payload = offset + 2;
        let payload_len = length - 2;
        if payload
            .checked_add(payload_len)
            .map_or(true, |end| end > file_len)
        {
            meta.corrupt = true;
            break;
        }

        segments += 1;
        match marker {
            0xE1 => app1(reader, payload, payload_len, &mut meta)?,
            0xE2 => app2(reader, payload, payload_len, &mut meta)?,
            0xED => app13(reader, payload, payload_len, &mut meta)?,
            _ => {}
        }
        offset = payload + payload_len;
    }

    Ok(meta)
}

fn app1<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    payload: u64,
    len: u64,
    meta: &mut ContainerMeta,
) -> Result<(), BenchError> {
    if len >= 6 {
        match read_step(reader, payload, 6)? {
            Step::Bytes(bytes) if bytes.as_slice() == b"Exif\0\0" => {
                if meta.exif.is_none() {
                    meta.exif = Some((payload + 6, len - 6));
                }
                return Ok(());
            }
            Step::Bytes(_) => {}
            Step::Limit => {
                meta.limit_hit = true;
                return Ok(());
            }
            Step::Bad => {
                meta.corrupt = true;
                return Ok(());
            }
        }
    }
    if len >= XMP_NS.len() as u64 {
        match read_step(reader, payload, XMP_NS.len())? {
            Step::Bytes(bytes) if bytes.as_slice() == XMP_NS => {
                meta.xmp = Presence::present(len - XMP_NS.len() as u64);
            }
            Step::Bytes(_) => {}
            Step::Limit => meta.limit_hit = true,
            Step::Bad => meta.corrupt = true,
        }
    }
    Ok(())
}

fn app2<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    payload: u64,
    len: u64,
    meta: &mut ContainerMeta,
) -> Result<(), BenchError> {
    if len < 14 {
        return Ok(());
    }
    match read_step(reader, payload, 14)? {
        Step::Bytes(bytes) if bytes.starts_with(ICC_ID) => {
            let bytes = len - 14;
            let total = meta.icc.bytes.unwrap_or(0).saturating_add(bytes);
            meta.icc = Presence::present(total);
        }
        Step::Bytes(_) => {}
        Step::Limit => meta.limit_hit = true,
        Step::Bad => meta.corrupt = true,
    }
    Ok(())
}

fn app13<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    payload: u64,
    len: u64,
    meta: &mut ContainerMeta,
) -> Result<(), BenchError> {
    if len < PHOTOSHOP_ID.len() as u64 {
        return Ok(());
    }
    match read_step(reader, payload, PHOTOSHOP_ID.len())? {
        Step::Bytes(bytes) if bytes.as_slice() == PHOTOSHOP_ID => {
            let start = payload + PHOTOSHOP_ID.len() as u64;
            let end = payload + len;
            match photoshop_iptc(reader, start, end)? {
                PhotoshopOut::Found(size) => meta.iptc = Presence::present(size),
                PhotoshopOut::None => {}
                PhotoshopOut::Limit => meta.limit_hit = true,
                PhotoshopOut::Bad => meta.corrupt = true,
            }
        }
        Step::Bytes(_) => {}
        Step::Limit => meta.limit_hit = true,
        Step::Bad => meta.corrupt = true,
    }
    Ok(())
}

enum PhotoshopOut {
    Found(u64),
    None,
    Limit,
    Bad,
}

/// Scan 8BIM resources for a resource id of 0x0404 (IPTC-NAA).
fn photoshop_iptc<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    start: u64,
    end: u64,
) -> Result<PhotoshopOut, BenchError> {
    let mut offset = start;
    let mut blocks = 0usize;
    while offset < end {
        if blocks >= 256 {
            return Ok(PhotoshopOut::Limit);
        }
        if offset.checked_add(4).map_or(true, |value| value > end) {
            break;
        }
        let signature = match read_step(reader, offset, 4)? {
            Step::Bytes(bytes) => bytes,
            Step::Limit => return Ok(PhotoshopOut::Limit),
            Step::Bad => return Ok(PhotoshopOut::Bad),
        };
        if signature.as_slice() != b"8BIM" {
            break;
        }
        offset += 4;

        if offset.checked_add(3).map_or(true, |value| value > end) {
            return Ok(PhotoshopOut::Bad);
        }
        let head = match read_step(reader, offset, 3)? {
            Step::Bytes(bytes) => bytes,
            Step::Limit => return Ok(PhotoshopOut::Limit),
            Step::Bad => return Ok(PhotoshopOut::Bad),
        };
        let id = be_u16(&head[0..2]);
        let name_len = head[2] as u64;
        offset += 3;

        // Pascal name: length byte + bytes, padded to an even total.
        offset += name_len;
        if (1 + name_len) % 2 == 1 {
            offset += 1;
        }
        if offset.checked_add(4).map_or(true, |value| value > end) {
            return Ok(PhotoshopOut::Bad);
        }
        let size = match read_step(reader, offset, 4)? {
            Step::Bytes(bytes) => be_u32(&bytes) as u64,
            Step::Limit => return Ok(PhotoshopOut::Limit),
            Step::Bad => return Ok(PhotoshopOut::Bad),
        };
        offset += 4;
        if offset.checked_add(size).map_or(true, |value| value > end) {
            return Ok(PhotoshopOut::Bad);
        }
        if id == 0x0404 {
            return Ok(PhotoshopOut::Found(size));
        }
        offset += size;
        if size % 2 == 1 {
            offset += 1;
        }
        blocks += 1;
    }
    Ok(PhotoshopOut::None)
}

/// GIF: logical screen, then comment extensions.
pub fn scan_gif<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
) -> Result<ContainerMeta, BenchError> {
    let mut meta = ContainerMeta::default();
    let file_len = reader.len();
    if file_len < 13 {
        meta.corrupt = true;
        return Ok(meta);
    }
    let head = match read_step(reader, 0, 13)? {
        Step::Bytes(bytes) => bytes,
        Step::Limit => {
            meta.limit_hit = true;
            return Ok(meta);
        }
        Step::Bad => {
            meta.corrupt = true;
            return Ok(meta);
        }
    };
    if &head[0..6] != b"GIF87a" && &head[0..6] != b"GIF89a" {
        meta.corrupt = true;
        return Ok(meta);
    }

    let limits = *reader.limits();
    let max_blocks = limits.max_gif_blocks;
    let entry_limit = limits.max_text_entry_bytes;
    let packed = head[10];
    let mut offset = 13u64;
    if packed & 0x80 != 0 {
        offset = offset.saturating_add(3u64 * (1u64 << ((packed & 0x07) as u32 + 1)));
    }

    let mut comment = Vec::new();
    let mut had_comment = false;
    let mut comment_partial = false;
    let mut blocks = 0usize;
    let mut saw_trailer = false;

    while offset < file_len {
        if blocks >= max_blocks {
            meta.limit_hit = true;
            break;
        }
        blocks += 1;

        let introducer = match read_byte(reader, offset)? {
            ByteOut::Byte(value) => value,
            ByteOut::Limit => {
                meta.limit_hit = true;
                break;
            }
            ByteOut::Bad => {
                meta.corrupt = true;
                break;
            }
        };
        offset += 1;

        match introducer {
            0x3B => {
                saw_trailer = true;
                break;
            }
            0x21 => {
                if offset >= file_len {
                    meta.corrupt = true;
                    break;
                }
                let label = match read_byte(reader, offset)? {
                    ByteOut::Byte(value) => value,
                    ByteOut::Limit => {
                        meta.limit_hit = true;
                        break;
                    }
                    ByteOut::Bad => {
                        meta.corrupt = true;
                        break;
                    }
                };
                offset += 1;

                if label == 0xFE {
                    had_comment = true;
                    let (next, truncated, limit) = read_comment(
                        reader,
                        offset,
                        file_len,
                        &mut blocks,
                        max_blocks,
                        entry_limit,
                        &mut comment,
                    )?;
                    offset = next;
                    if truncated {
                        comment_partial = true;
                        break;
                    }
                    if limit {
                        meta.limit_hit = true;
                        comment_partial = true;
                        break;
                    }
                } else {
                    let (next, truncated, limit) =
                        skip_sub_blocks(reader, offset, file_len, &mut blocks, max_blocks)?;
                    offset = next;
                    if truncated {
                        meta.corrupt = true;
                        break;
                    }
                    if limit {
                        meta.limit_hit = true;
                        break;
                    }
                }
            }
            0x2C => {
                if offset + 9 > file_len {
                    meta.corrupt = true;
                    break;
                }
                let descriptor = match read_step(reader, offset, 9)? {
                    Step::Bytes(bytes) => bytes,
                    Step::Limit => {
                        meta.limit_hit = true;
                        break;
                    }
                    Step::Bad => {
                        meta.corrupt = true;
                        break;
                    }
                };
                let local_packed = descriptor[8];
                offset += 9;
                if local_packed & 0x80 != 0 {
                    offset = offset
                        .saturating_add(3u64 * (1u64 << ((local_packed & 0x07) as u32 + 1)));
                }
                if offset >= file_len {
                    meta.corrupt = true;
                    break;
                }
                offset += 1; // LZW minimum code size
                let (next, truncated, limit) =
                    skip_sub_blocks(reader, offset, file_len, &mut blocks, max_blocks)?;
                offset = next;
                if truncated {
                    meta.corrupt = true;
                    break;
                }
                if limit {
                    meta.limit_hit = true;
                    break;
                }
            }
            _ => {
                meta.corrupt = true;
                break;
            }
        }
    }

    if !saw_trailer && !meta.limit_hit && !meta.corrupt {
        meta.corrupt = true;
    }
    if had_comment {
        meta.comment = Some(latin1(&comment));
        meta.comment_partial = comment_partial;
    }
    Ok(meta)
}

/// Read one comment extension's sub-blocks, capturing up to `limit` bytes.
#[allow(clippy::too_many_arguments)]
fn read_comment<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    mut offset: u64,
    file_len: u64,
    blocks: &mut usize,
    max_blocks: usize,
    limit: usize,
    out: &mut Vec<u8>,
) -> Result<(u64, bool, bool), BenchError> {
    let mut truncated = false;
    loop {
        if *blocks >= max_blocks {
            return Ok((offset, truncated, true));
        }
        if offset >= file_len {
            return Ok((offset, true, false));
        }
        let size = match read_byte(reader, offset)? {
            ByteOut::Byte(value) => value,
            ByteOut::Limit => return Ok((offset, true, true)),
            ByteOut::Bad => return Ok((offset, true, false)),
        };
        *blocks += 1;
        offset += 1;
        if size == 0 {
            return Ok((offset, truncated, false));
        }
        let end = offset.saturating_add(size as u64);
        if end > file_len {
            return Ok((offset, true, false));
        }
        if out.len() < limit {
            let take = ((limit - out.len()) as u64).min(size as u64) as usize;
            match read_step(reader, offset, take)? {
                Step::Bytes(bytes) => out.extend_from_slice(&bytes),
                Step::Limit => return Ok((offset, true, true)),
                Step::Bad => return Ok((offset, true, false)),
            }
            if take < size as usize {
                truncated = true;
            }
        } else {
            truncated = true;
        }
        offset = end;
    }
}

fn skip_sub_blocks<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    mut offset: u64,
    file_len: u64,
    blocks: &mut usize,
    max_blocks: usize,
) -> Result<(u64, bool, bool), BenchError> {
    loop {
        if *blocks >= max_blocks {
            return Ok((offset, false, true));
        }
        if offset >= file_len {
            return Ok((offset, true, false));
        }
        let size = match read_byte(reader, offset)? {
            ByteOut::Byte(value) => value,
            ByteOut::Limit => return Ok((offset, false, true)),
            ByteOut::Bad => return Ok((offset, true, false)),
        };
        *blocks += 1;
        offset += 1;
        if size == 0 {
            return Ok((offset, false, false));
        }
        let end = offset.saturating_add(size as u64);
        if end > file_len {
            return Ok((offset, true, false));
        }
        offset = end;
    }
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| byte as char).collect()
}

/// WebP: RIFF chunks. `EXIF`, `ICCP`, `XMP ` are inspected; others are skipped.
pub fn scan_webp<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
) -> Result<ContainerMeta, BenchError> {
    let mut meta = ContainerMeta::default();
    let file_len = reader.len();
    if file_len < 12 {
        meta.corrupt = true;
        return Ok(meta);
    }
    let head = match read_step(reader, 0, 12)? {
        Step::Bytes(bytes) => bytes,
        Step::Limit => {
            meta.limit_hit = true;
            return Ok(meta);
        }
        Step::Bad => {
            meta.corrupt = true;
            return Ok(meta);
        }
    };
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WEBP" {
        meta.corrupt = true;
        return Ok(meta);
    }
    let riff_size = le_u32(&head[4..8]) as u64;
    if riff_size.saturating_add(8) > file_len {
        meta.corrupt = true;
    }
    let container_end = riff_size.saturating_add(8).min(file_len);

    let limits = *reader.limits();
    let max_chunks = limits.max_webp_chunks;
    let mut offset = 12u64;
    let mut chunks = 0usize;

    while offset < container_end {
        if chunks >= max_chunks {
            meta.limit_hit = true;
            break;
        }
        if offset.checked_add(8).map_or(true, |end| end > container_end) {
            meta.corrupt = true;
            break;
        }
        let chunk_head = match read_step(reader, offset, 8)? {
            Step::Bytes(bytes) => bytes,
            Step::Limit => {
                meta.limit_hit = true;
                break;
            }
            Step::Bad => {
                meta.corrupt = true;
                break;
            }
        };
        let size = le_u32(&chunk_head[4..8]) as u64;
        let kind = [chunk_head[0], chunk_head[1], chunk_head[2], chunk_head[3]];
        let data_offset = offset + 8;
        let padded = size.saturating_add(size & 1);
        let next = match data_offset.checked_add(padded) {
            Some(value) if value <= container_end => value,
            _ => {
                meta.corrupt = true;
                break;
            }
        };

        match &kind[..] {
            b"EXIF" => {
                if meta.exif.is_none() {
                    if let Some(range) = exif_range(reader, data_offset, size, &mut meta)? {
                        meta.exif = Some(range);
                    }
                }
            }
            b"ICCP" => {
                if meta.icc.is_absent() {
                    meta.icc = Presence::present(size);
                }
            }
            b"XMP " => {
                if meta.xmp.is_absent() {
                    meta.xmp = Presence::present(size);
                }
            }
            _ => {}
        }

        offset = next;
        chunks += 1;
    }

    Ok(meta)
}

fn exif_range<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    offset: u64,
    size: u64,
    meta: &mut ContainerMeta,
) -> Result<Option<(u64, u64)>, BenchError> {
    if size >= 6 {
        match read_step(reader, offset, 6)? {
            Step::Bytes(bytes) if bytes.as_slice() == b"Exif\0\0" => {
                return Ok(Some((offset + 6, size - 6)));
            }
            Step::Bytes(_) => {}
            Step::Limit => {
                meta.limit_hit = true;
                return Ok(None);
            }
            Step::Bad => {
                meta.corrupt = true;
                return Ok(None);
            }
        }
    }
    Ok(Some((offset, size)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Limits;

    fn reader(bytes: Vec<u8>) -> BoundedReader<std::io::Cursor<Vec<u8>>> {
        BoundedReader::from_bytes(bytes, Limits::default()).expect("reader")
    }

    fn jpeg_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![0xFF, marker];
        out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn empty_tiff() -> Vec<u8> {
        let mut out = b"II*\0".to_vec();
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out
    }

    fn iptc_resource(data: &[u8]) -> Vec<u8> {
        let mut out = b"8BIM".to_vec();
        out.extend_from_slice(&0x0404u16.to_be_bytes());
        out.push(0); // empty Pascal name
        out.push(0); // pad to even
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn jpeg_app_segments_are_located() {
        let mut bytes = vec![0xFF, 0xD8];
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&empty_tiff());
        bytes.extend_from_slice(&jpeg_segment(0xE1, &app1));

        let mut xmp = XMP_NS.to_vec();
        xmp.extend_from_slice(b"<x:xmpmeta/>");
        bytes.extend_from_slice(&jpeg_segment(0xE1, &xmp));

        let mut icc = ICC_ID.to_vec();
        icc.extend_from_slice(&[1, 1]);
        icc.extend_from_slice(&[0u8; 10]);
        bytes.extend_from_slice(&jpeg_segment(0xE2, &icc));

        let mut photoshop = PHOTOSHOP_ID.to_vec();
        photoshop.extend_from_slice(&iptc_resource(b"iptcdata"));
        bytes.extend_from_slice(&jpeg_segment(0xED, &photoshop));
        bytes.extend_from_slice(&[0xFF, 0xD9]);

        let meta = scan_jpeg(&mut reader(bytes)).expect("jpeg");
        assert!(!meta.corrupt, "{meta:?}");
        assert!(meta.exif.is_some());
        assert_eq!(meta.xmp.state, super::super::PresenceState::Present);
        assert_eq!(meta.icc.state, super::super::PresenceState::Present);
        assert_eq!(meta.iptc.state, super::super::PresenceState::Present);
        assert_eq!(meta.iptc.bytes, Some(8));
    }

    #[test]
    fn jpeg_truncated_segment_is_corrupt() {
        let mut bytes = vec![0xFF, 0xD8];
        bytes.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x10, b'E']);
        let meta = scan_jpeg(&mut reader(bytes)).expect("jpeg");
        assert!(meta.corrupt);
    }

    #[test]
    fn gif_comment_is_read() {
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend_from_slice(&[2, 0, 1, 0, 0, 0, 0]);
        bytes.extend_from_slice(&[0x21, 0xFE, 5]);
        bytes.extend_from_slice(b"hello");
        bytes.push(0);
        bytes.push(0x3B);

        let meta = scan_gif(&mut reader(bytes)).expect("gif");
        assert!(!meta.corrupt);
        assert_eq!(meta.comment.as_deref(), Some("hello"));
        assert!(!meta.comment_partial);
    }

    #[test]
    fn webp_chunks_are_located() {
        fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
            let mut out = kind.to_vec();
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(data);
            if data.len() % 2 == 1 {
                out.push(0);
            }
            out
        }

        let mut body = b"WEBP".to_vec();
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend_from_slice(&empty_tiff());
        body.extend_from_slice(&chunk(b"EXIF", &exif));
        body.extend_from_slice(&chunk(b"ICCP", b"icc"));
        body.extend_from_slice(&chunk(b"XMP ", b"xmp"));

        let mut bytes = b"RIFF".to_vec();
        bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&body);

        let meta = scan_webp(&mut reader(bytes)).expect("webp");
        assert!(!meta.corrupt, "{meta:?}");
        assert!(meta.exif.is_some());
        assert_eq!(meta.icc.bytes, Some(3));
        assert_eq!(meta.xmp.bytes, Some(3));
    }
}
