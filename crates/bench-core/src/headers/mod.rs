//! Per-format header parsers: dimensions, bit depth, alpha, frame count.

use std::io::{Read, Seek};

use crate::detection::Format;
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub mod bmp;
pub mod gif;
pub mod ico;
pub mod iso_bmff;
pub mod jpeg;
pub mod png;
pub mod psd;
pub mod svg;
pub mod tiff;
pub mod webp;

/// How to read `bit_depth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitDepthBasis {
    PerChannel,
    PaletteIndex,
    BitsPerPixel,
    Unknown,
}

impl Default for BitDepthBasis {
    fn default() -> Self {
        BitDepthBasis::Unknown
    }
}

impl BitDepthBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            BitDepthBasis::PerChannel => "per_channel",
            BitDepthBasis::PaletteIndex => "palette_index",
            BitDepthBasis::BitsPerPixel => "bits_per_pixel",
            BitDepthBasis::Unknown => "unknown",
        }
    }
}

/// Header fields that can be determined without decoding pixels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeaderInfo {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub bit_depth: Option<u16>,
    pub bit_depth_basis: BitDepthBasis,
    pub has_alpha: Option<bool>,
    pub frame_count: Option<u32>,
    pub animated: Option<bool>,
}

/// Result of a header parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderResult {
    pub info: HeaderInfo,
    /// The format was confirmed but a critical header structure was invalid or
    /// truncated. The CLI maps this to `HEADER_PARSE_FAILED`.
    pub damaged: bool,
    /// A parser limit was reached before the header was complete. The CLI maps
    /// this to `METADATA_LIMIT_REACHED`.
    pub limit_hit: bool,
}

impl HeaderResult {
    pub fn empty() -> Self {
        Self {
            info: HeaderInfo::default(),
            damaged: false,
            limit_hit: false,
        }
    }
}

/// Parse the header for a detected format.
pub fn parse_header<R: Read + Seek>(
    format: Format,
    reader: &mut BoundedReader<R>,
) -> Result<HeaderResult, BenchError> {
    match format {
        Format::Jpeg => jpeg::parse(reader),
        Format::Png => png::parse(reader),
        Format::Gif => gif::parse(reader),
        Format::Webp => webp::parse(reader),
        Format::Tiff | Format::Cr2 | Format::Orf | Format::Rw2 => tiff::parse(reader),
        Format::Bmp => bmp::parse(reader),
        Format::Ico | Format::Cur => ico::parse(reader),
        Format::Avif | Format::Heic | Format::Heif => {
            let max_boxes = reader.limits().max_bmff_boxes;
            let prefix_len = reader.limits().max_bmff_prefix;
            let prefix = reader.read_prefix(prefix_len)?;
            Ok(iso_bmff::parse(&prefix, max_boxes))
        }
        Format::Psd => psd::parse(reader),
        Format::Svg | Format::Raf => svg::parse(reader),
    }
}

pub(crate) fn be_u16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

pub(crate) fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

pub(crate) fn be_u64(bytes: &[u8]) -> u64 {
    u64::from_be_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ])
}

pub(crate) fn le_u16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

pub(crate) fn le_u24(bytes: &[u8]) -> u32 {
    (bytes[0] as u32) | ((bytes[1] as u32) << 8) | ((bytes[2] as u32) << 16)
}

pub(crate) fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::reader::Limits;

    fn reader(bytes: Vec<u8>) -> BoundedReader<Cursor<Vec<u8>>> {
        BoundedReader::from_bytes(bytes, Limits::default()).expect("reader")
    }

    fn parse(format: Format, bytes: Vec<u8>) -> HeaderResult {
        parse_header(format, &mut reader(bytes)).expect("header")
    }

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out
    }

    fn png_bytes(color_type: u8, depth: u8, extra: &[u8]) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&2u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.push(depth);
        ihdr.push(color_type);
        ihdr.push(0);
        ihdr.push(0);
        ihdr.push(0);
        out.extend(png_chunk(b"IHDR", &ihdr));
        out.extend_from_slice(extra);
        out.extend(png_chunk(b"IEND", &[]));
        out
    }

    fn jpeg_bytes() -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        out.extend_from_slice(&[0xFF, 0xC0]);
        out.extend_from_slice(&17u16.to_be_bytes());
        out.push(8);
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&2u16.to_be_bytes());
        out.push(3);
        out.extend_from_slice(&[1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    fn gif_bytes(with_transparency: bool) -> Vec<u8> {
        let mut out = b"GIF89a".to_vec();
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.push(0x00);
        out.push(0);
        out.push(0);
        if with_transparency {
            out.extend_from_slice(&[0x21, 0xF9, 0x04, 0x01, 0, 0, 0, 0x00]);
        }
        out.push(0x2C);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.push(0x00);
        out.push(0x02);
        out.extend_from_slice(&[0x01, 0x00, 0x00]);
        out.push(0x3B);
        out
    }

    fn webp_lossless(width: u32, height: u32) -> Vec<u8> {
        let bits = (width - 1) | ((height - 1) << 14) | (1 << 28);
        let mut payload = vec![0x2F];
        payload.extend_from_slice(&bits.to_le_bytes());
        let mut body = Vec::new();
        body.extend_from_slice(b"WEBP");
        body.extend_from_slice(b"VP8L");
        body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        body.extend_from_slice(&payload);
        if payload.len() % 2 == 1 {
            body.push(0);
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    fn tiff_bytes() -> Vec<u8> {
        let mut out = b"II*\x00".to_vec();
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&256u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&257u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out
    }

    /// ORF keeps the TIFF IFD layout but its magic word is "RO", not 42.
    fn orf_bytes() -> Vec<u8> {
        let mut out = b"IIRO".to_vec();
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&256u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&257u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out
    }

    /// RW2 uses the same IFD layout with the magic word "U\0" (0x0055).
    fn rw2_bytes() -> Vec<u8> {
        let mut out = b"IIU\x00".to_vec();
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&256u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&257u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out
    }

    /// IFD0 claims three entries but a test limit of two stops the reader.
    /// The bytes where entry three starts would decode as `0xFFFF_FFFF` if read
    /// as the `next` pointer from `cap * 12` (PA-11).
    fn tiff_truncated_ifd_bytes() -> Vec<u8> {
        let mut out = b"II*\x00".to_vec();
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&3u16.to_le_bytes());
        out.extend_from_slice(&256u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&257u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out
    }

    fn bmp_bytes() -> Vec<u8> {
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

    fn ico_bytes() -> Vec<u8> {
        let mut out = vec![0, 0, 1, 0, 1, 0];
        out.extend_from_slice(&[2, 1, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&22u32.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out
    }

    fn iso_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        out
    }

    fn avif_bytes() -> Vec<u8> {
        let mut ispe = vec![0u8; 4];
        ispe.extend_from_slice(&2u32.to_be_bytes());
        ispe.extend_from_slice(&1u32.to_be_bytes());
        let ispe = iso_box(b"ispe", &ispe);
        let ipco = iso_box(b"ipco", &ispe);
        let iprp = iso_box(b"iprp", &ipco);
        let mut meta_payload = vec![0u8; 4];
        meta_payload.extend_from_slice(&iprp);
        let meta = iso_box(b"meta", &meta_payload);

        let mut ftyp_payload = b"avif".to_vec();
        ftyp_payload.extend_from_slice(&0u32.to_be_bytes());
        ftyp_payload.extend_from_slice(b"avifmif1");
        let ftyp = iso_box(b"ftyp", &ftyp_payload);

        let mut out = ftyp;
        out.extend_from_slice(&meta);
        out
    }

    fn psd_bytes() -> Vec<u8> {
        let mut out = vec![0u8; 26];
        out[0..4].copy_from_slice(b"8BPS");
        out[4..6].copy_from_slice(&1u16.to_be_bytes());
        out[12..14].copy_from_slice(&3u16.to_be_bytes());
        out[14..18].copy_from_slice(&1u32.to_be_bytes());
        out[18..22].copy_from_slice(&2u32.to_be_bytes());
        out[22..24].copy_from_slice(&8u16.to_be_bytes());
        out[24..26].copy_from_slice(&3u16.to_be_bytes());
        out
    }

    #[test]
    fn png_truecolor() {
        let result = parse(Format::Png, png_bytes(6, 8, &[]));
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert_eq!(result.info.bit_depth, Some(8));
        assert_eq!(result.info.bit_depth_basis, BitDepthBasis::PerChannel);
        assert_eq!(result.info.has_alpha, Some(true));
        assert_eq!(result.info.frame_count, Some(1));
        assert!(!result.damaged);
    }

    #[test]
    fn png_palette_with_trns() {
        let result = parse(Format::Png, png_bytes(3, 4, &png_chunk(b"tRNS", &[0])));
        assert_eq!(result.info.bit_depth_basis, BitDepthBasis::PaletteIndex);
        assert_eq!(result.info.has_alpha, Some(true));
    }

    #[test]
    fn png_apng_frame_count() {
        let mut actl = Vec::new();
        actl.extend_from_slice(&3u32.to_be_bytes());
        actl.extend_from_slice(&0u32.to_be_bytes());
        let result = parse(Format::Png, png_bytes(6, 8, &png_chunk(b"acTL", &actl)));
        assert_eq!(result.info.frame_count, Some(3));
        assert_eq!(result.info.animated, Some(true));
    }

    #[test]
    fn png_truncated_is_damaged() {
        let bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        let result = parse(Format::Png, bytes);
        assert!(result.damaged);
    }

    #[test]
    fn jpeg_sof() {
        let result = parse(Format::Jpeg, jpeg_bytes());
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert_eq!(result.info.bit_depth, Some(8));
        assert_eq!(result.info.bit_depth_basis, BitDepthBasis::PerChannel);
        assert_eq!(result.info.has_alpha, Some(false));
        assert!(!result.damaged);
    }

    #[test]
    fn gif_frame_and_transparency() {
        let plain = parse(Format::Gif, gif_bytes(false));
        assert_eq!(plain.info.width, Some(2));
        assert_eq!(plain.info.frame_count, Some(1));
        assert_eq!(plain.info.has_alpha, Some(false));

        let transparent = parse(Format::Gif, gif_bytes(true));
        assert_eq!(transparent.info.has_alpha, Some(true));
    }

    #[test]
    fn webp_lossless_header() {
        let result = parse(Format::Webp, webp_lossless(2, 1));
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert_eq!(result.info.has_alpha, Some(true));
        assert_eq!(result.info.bit_depth, Some(8));
        assert!(!result.damaged);
    }

    #[test]
    fn tiff_ifd() {
        let result = parse(Format::Tiff, tiff_bytes());
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert_eq!(result.info.frame_count, Some(1));
        assert!(!result.damaged);
    }

    #[test]
    fn orf_and_rw2_accept_their_own_magic_word() {
        for (format, bytes) in [
            (Format::Orf, orf_bytes()),
            (Format::Rw2, rw2_bytes()),
        ] {
            let result = parse(format, bytes);
            assert_eq!(result.info.width, Some(2));
            assert_eq!(result.info.height, Some(1));
            assert_eq!(result.info.frame_count, Some(1));
            assert!(!result.damaged);
        }
    }

    #[test]
    fn tiff_truncated_ifd_stops_instead_of_reading_next_from_entry_bytes() {
        let limits = Limits {
            max_ifd_entries: 2,
            ..Limits::default()
        };
        let mut bounded =
            BoundedReader::from_bytes(tiff_truncated_ifd_bytes(), limits).expect("reader");
        let result = parse_header(Format::Tiff, &mut bounded).expect("header");
        assert!(result.limit_hit);
        assert_eq!(result.info.frame_count, None);
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        // Reading `next` at `cap * 12` would follow 0xFFFF_FFFF and mark the
        // file damaged; a truncated IFD is a limit, not damage.
        assert!(!result.damaged);
    }

    #[test]
    fn bmp_header() {
        let result = parse(Format::Bmp, bmp_bytes());
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert_eq!(result.info.bit_depth, Some(24));
        assert_eq!(result.info.bit_depth_basis, BitDepthBasis::BitsPerPixel);
        assert_eq!(result.info.has_alpha, Some(false));
    }

    #[test]
    fn ico_largest_entry() {
        let result = parse(Format::Ico, ico_bytes());
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert_eq!(result.info.bit_depth, Some(32));
        assert_eq!(result.info.has_alpha, Some(true));
    }

    #[test]
    fn avif_ispe() {
        let result = parse(Format::Avif, avif_bytes());
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert!(!result.damaged);
    }

    #[test]
    fn psd_header() {
        let result = parse(Format::Psd, psd_bytes());
        assert_eq!(result.info.width, Some(2));
        assert_eq!(result.info.height, Some(1));
        assert_eq!(result.info.bit_depth, Some(8));
        assert_eq!(result.info.has_alpha, Some(false));
    }

    #[test]
    fn svg_has_no_header_fields() {
        let result = parse(Format::Svg, b"<svg></svg>".to_vec());
        assert_eq!(result, HeaderResult::empty());
    }

    #[test]
    fn png_limit_is_reported() {
        let limits = Limits {
            max_png_chunks: 1,
            ..Limits::default()
        };
        let mut bounded = BoundedReader::from_bytes(png_bytes(6, 8, &[]), limits).expect("reader");
        let result = parse_header(Format::Png, &mut bounded).expect("header");
        assert!(result.limit_hit);
        assert_eq!(result.info.frame_count, None);
    }
}
