//! Signature-based detection. Operates on a prefix; never decodes pixels.

use super::format::{Confidence, Detection, Format};

struct Signature {
    bytes: &'static [u8],
    format: Format,
}

/// Fixed signatures. Multi-byte RAW formats are checked before TIFF.
const FIXED: &[Signature] = &[
    Signature {
        bytes: b"FUJIFILMCCD-RAW ",
        format: Format::Raf,
    },
    Signature {
        bytes: b"\x89PNG\r\n\x1a\n",
        format: Format::Png,
    },
    Signature {
        bytes: b"\xFF\xD8\xFF",
        format: Format::Jpeg,
    },
    Signature {
        bytes: b"GIF87a",
        format: Format::Gif,
    },
    Signature {
        bytes: b"GIF89a",
        format: Format::Gif,
    },
    Signature {
        bytes: b"8BPS",
        format: Format::Psd,
    },
    Signature {
        bytes: b"BM",
        format: Format::Bmp,
    },
    Signature {
        bytes: b"\x00\x00\x01\x00",
        format: Format::Ico,
    },
    Signature {
        bytes: b"\x00\x00\x02\x00",
        format: Format::Cur,
    },
    Signature {
        bytes: b"IIRO",
        format: Format::Orf,
    },
    Signature {
        bytes: b"MMOR",
        format: Format::Orf,
    },
    Signature {
        bytes: b"IIU\x00",
        format: Format::Rw2,
    },
    Signature {
        bytes: b"II*\x00",
        format: Format::Tiff,
    },
    Signature {
        bytes: b"MM\x00*",
        format: Format::Tiff,
    },
];

/// Detect the format from the first bytes of a file.
pub fn detect(prefix: &[u8]) -> Detection {
    if prefix.is_empty() {
        return Detection::Unknown;
    }

    // CR2 starts with a TIFF header and has a "CR" marker at offset 8.
    if prefix.len() >= 10
        && (prefix.starts_with(b"II*\x00") || prefix.starts_with(b"MM\x00*"))
        && &prefix[8..10] == b"CR"
    {
        return known(Format::Cr2, Confidence::Certain);
    }

    for signature in FIXED {
        if prefix.starts_with(signature.bytes) {
            return known(signature.format, Confidence::Certain);
        }
    }

    if prefix.starts_with(b"RIFF") {
        if prefix.len() >= 12 {
            if &prefix[8..12] == b"WEBP" {
                return known(Format::Webp, Confidence::Certain);
            }
            return Detection::Unknown;
        }
        if prefix.len() >= 8 && b"WEBP".starts_with(&prefix[8..]) {
            return Detection::IncompleteSignature;
        }
        return Detection::Unknown;
    }

    if prefix.len() >= 8 && &prefix[4..8] == b"ftyp" {
        if prefix.len() < 12 {
            return Detection::IncompleteSignature;
        }
        return detect_bmff(prefix);
    }
    if prefix.len() >= 5 && prefix.len() < 8 && b"ftyp".starts_with(&prefix[4..]) {
        return Detection::IncompleteSignature;
    }

    if looks_like_svg(prefix) {
        return known(Format::Svg, Confidence::Heuristic);
    }

    if is_incomplete_fixed_signature(prefix) {
        return Detection::IncompleteSignature;
    }

    Detection::Unknown
}

fn known(format: Format, confidence: Confidence) -> Detection {
    Detection::Known { format, confidence }
}

fn detect_bmff(prefix: &[u8]) -> Detection {
    let declared_size = u32::from_be_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
    let end = if declared_size >= 16 && declared_size <= prefix.len() {
        declared_size
    } else {
        prefix.len().min(4096)
    };

    let mut brands: Vec<[u8; 4]> = Vec::new();
    brands.push([prefix[8], prefix[9], prefix[10], prefix[11]]);

    let mut position = 16;
    while position + 4 <= end {
        brands.push([
            prefix[position],
            prefix[position + 1],
            prefix[position + 2],
            prefix[position + 3],
        ]);
        position += 4;
    }

    if brands.iter().any(|brand| brand == b"avif" || brand == b"avis") {
        return known(Format::Avif, Confidence::Certain);
    }
    if brands.iter().any(|brand| {
        brand == b"heic" || brand == b"heix" || brand == b"hevc" || brand == b"hevx"
    }) {
        return known(Format::Heic, Confidence::Certain);
    }
    if brands
        .iter()
        .any(|brand| brand == b"mif1" || brand == b"msf1" || brand == b"heif")
    {
        return known(Format::Heif, Confidence::Certain);
    }

    // A box that starts with `ftyp` but has no image brand is treated as
    // unknown, so MP4 and other ISO BMFF files are not misreported as HEIF.
    Detection::Unknown
}

fn is_incomplete_fixed_signature(prefix: &[u8]) -> bool {
    // A one- or two-byte prefix is too weak to call an incomplete signature.
    if prefix.len() < 4 {
        return false;
    }
    let mut formats: Vec<Format> = Vec::new();
    for signature in FIXED {
        if prefix.len() < signature.bytes.len()
            && signature.bytes.starts_with(prefix)
            && !formats.contains(&signature.format)
        {
            formats.push(signature.format);
        }
    }
    formats.len() == 1
}

fn looks_like_svg(prefix: &[u8]) -> bool {
    let text = text_prefix(prefix);
    let mut rest = text.as_str();

    loop {
        rest = rest.trim_start();
        if rest.starts_with("<?xml") {
            match rest.find("?>") {
                Some(end) => rest = &rest[end + 2..],
                None => return false,
            }
            continue;
        }
        if rest.starts_with("<!--") {
            match rest.find("-->") {
                Some(end) => rest = &rest[end + 3..],
                None => return false,
            }
            continue;
        }
        break;
    }

    let head: String = rest.chars().take(4).collect();
    if !head.eq_ignore_ascii_case("<svg") {
        return false;
    }
    match rest.chars().nth(4) {
        None => true,
        Some(next) => next.is_whitespace() || next == '>' || next == '/',
    }
}

fn text_prefix(prefix: &[u8]) -> String {
    if prefix.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&prefix[3..]).into_owned();
    }
    if prefix.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&prefix[2..], true);
    }
    if prefix.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&prefix[2..], false);
    }
    String::from_utf8_lossy(prefix).into_owned()
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known_format(bytes: &[u8]) -> Option<Format> {
        detect(bytes).format()
    }

    #[test]
    fn fixed_signatures() {
        assert_eq!(known_format(b"\x89PNG\r\n\x1a\n"), Some(Format::Png));
        assert_eq!(known_format(b"\xFF\xD8\xFF\xE0"), Some(Format::Jpeg));
        assert_eq!(known_format(b"GIF89a"), Some(Format::Gif));
        assert_eq!(known_format(b"GIF87a"), Some(Format::Gif));
        assert_eq!(known_format(b"8BPS"), Some(Format::Psd));
        assert_eq!(known_format(b"BM\x00\x00"), Some(Format::Bmp));
        assert_eq!(known_format(b"\x00\x00\x01\x00"), Some(Format::Ico));
        assert_eq!(known_format(b"\x00\x00\x02\x00"), Some(Format::Cur));
        assert_eq!(known_format(b"IIRO"), Some(Format::Orf));
        assert_eq!(known_format(b"IIU\x00"), Some(Format::Rw2));
        assert_eq!(known_format(b"II*\x00"), Some(Format::Tiff));
        assert_eq!(known_format(b"MM\x00*"), Some(Format::Tiff));
        assert_eq!(
            known_format(b"FUJIFILMCCD-RAW 0201"),
            Some(Format::Raf)
        );
    }

    #[test]
    fn cr2_is_not_plain_tiff() {
        let bytes = b"II*\x00\x10\x00\x00\x00CR\x02\x00";
        assert_eq!(known_format(bytes), Some(Format::Cr2));
    }

    #[test]
    fn webp_requires_webp_fourcc() {
        let mut bytes = b"RIFF\x10\x00\x00\x00WEBP".to_vec();
        bytes.extend_from_slice(b"VP8L");
        assert_eq!(known_format(&bytes), Some(Format::Webp));
        assert_eq!(known_format(b"RIFF\x10\x00\x00\x00WAVE"), None);
    }

    #[test]
    fn bmff_brands() {
        let mut avif = Vec::new();
        avif.extend_from_slice(&24u32.to_be_bytes());
        avif.extend_from_slice(b"ftyp");
        avif.extend_from_slice(b"avif");
        avif.extend_from_slice(&0u32.to_be_bytes());
        avif.extend_from_slice(b"avifmif1");
        assert_eq!(known_format(&avif), Some(Format::Avif));

        let mut heic = Vec::new();
        heic.extend_from_slice(&24u32.to_be_bytes());
        heic.extend_from_slice(b"ftyp");
        heic.extend_from_slice(b"heic");
        heic.extend_from_slice(&0u32.to_be_bytes());
        heic.extend_from_slice(b"heicmif1");
        assert_eq!(known_format(&heic), Some(Format::Heic));

        let mut mp4 = Vec::new();
        mp4.extend_from_slice(&16u32.to_be_bytes());
        mp4.extend_from_slice(b"ftyp");
        mp4.extend_from_slice(b"isom");
        mp4.extend_from_slice(&0u32.to_be_bytes());
        assert_eq!(known_format(&mp4), None);
    }

    #[test]
    fn svg_heuristics() {
        assert_eq!(known_format(b"<svg xmlns=\"...\">"), Some(Format::Svg));
        assert_eq!(
            known_format(b"<?xml version=\"1.0\"?><!-- c -->\n<svg>"),
            Some(Format::Svg)
        );
        assert_eq!(
            known_format(b"\xEF\xBB\xBF  <SVG>"),
            Some(Format::Svg)
        );
        assert_eq!(known_format(b"hello <svg>"), None);
        assert_eq!(known_format(b"<svgx>"), None);
    }

    #[test]
    fn empty_is_unknown() {
        assert_eq!(detect(b""), Detection::Unknown);
    }

    #[test]
    fn incomplete_signature() {
        assert_eq!(detect(b"GIF8"), Detection::IncompleteSignature);
        assert_eq!(detect(b"\x89PNG\r\n"), Detection::IncompleteSignature);
        assert_eq!(detect(b"II*"), Detection::Unknown);
        assert_eq!(detect(b"B"), Detection::Unknown);
    }

    #[test]
    fn random_bytes_are_unknown() {
        assert_eq!(detect(b"\x01\x02\x03\x04\x05\x06"), Detection::Unknown);
    }

    #[test]
    fn extension_matching() {
        assert_eq!(Format::Jpeg.extension_matches(Some("JPG")), Some(true));
        assert_eq!(Format::Jpeg.extension_matches(Some(".jpeg")), Some(true));
        assert_eq!(Format::Jpeg.extension_matches(Some("png")), Some(false));
        assert_eq!(Format::Jpeg.extension_matches(None), None);
    }
}
