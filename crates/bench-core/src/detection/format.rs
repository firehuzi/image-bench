//! Canonical format names, MIME types, and extension sets.

/// A format this tool can identify.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Jpeg,
    Png,
    Gif,
    Webp,
    Tiff,
    Bmp,
    Ico,
    Cur,
    Avif,
    Heic,
    Heif,
    Psd,
    Svg,
    Cr2,
    Orf,
    Rw2,
    Raf,
}

impl Format {
    /// Every format, for tests and capability reporting.
    pub const ALL: [Format; 17] = [
        Format::Jpeg,
        Format::Png,
        Format::Gif,
        Format::Webp,
        Format::Tiff,
        Format::Bmp,
        Format::Ico,
        Format::Cur,
        Format::Avif,
        Format::Heic,
        Format::Heif,
        Format::Psd,
        Format::Svg,
        Format::Cr2,
        Format::Orf,
        Format::Rw2,
        Format::Raf,
    ];

    /// Stable lowercase name used in JSON output.
    pub fn name(self) -> &'static str {
        match self {
            Format::Jpeg => "jpeg",
            Format::Png => "png",
            Format::Gif => "gif",
            Format::Webp => "webp",
            Format::Tiff => "tiff",
            Format::Bmp => "bmp",
            Format::Ico => "ico",
            Format::Cur => "cur",
            Format::Avif => "avif",
            Format::Heic => "heic",
            Format::Heif => "heif",
            Format::Psd => "psd",
            Format::Svg => "svg",
            Format::Cr2 => "cr2",
            Format::Orf => "orf",
            Format::Rw2 => "rw2",
            Format::Raf => "raf",
        }
    }

    /// MIME type used in JSON output.
    pub fn mime(self) -> &'static str {
        match self {
            Format::Jpeg => "image/jpeg",
            Format::Png => "image/png",
            Format::Gif => "image/gif",
            Format::Webp => "image/webp",
            Format::Tiff => "image/tiff",
            Format::Bmp => "image/bmp",
            Format::Ico => "image/x-icon",
            Format::Cur => "image/x-icon",
            Format::Avif => "image/avif",
            Format::Heic => "image/heic",
            Format::Heif => "image/heif",
            Format::Psd => "image/vnd.adobe.photoshop",
            Format::Svg => "image/svg+xml",
            Format::Cr2 => "image/x-canon-cr2",
            Format::Orf => "image/x-olympus-orf",
            Format::Rw2 => "image/x-panasonic-rw2",
            Format::Raf => "image/x-fuji-raf",
        }
    }

    /// Canonical extensions, used to decide whether a declared extension
    /// matches the detected format.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Jpeg => &["jpg", "jpeg", "jpe"],
            Format::Png => &["png", "apng"],
            Format::Gif => &["gif"],
            Format::Webp => &["webp"],
            Format::Tiff => &["tif", "tiff"],
            Format::Bmp => &["bmp"],
            Format::Ico => &["ico"],
            Format::Cur => &["cur"],
            Format::Avif => &["avif"],
            Format::Heic => &["heic", "heif"],
            Format::Heif => &["heif"],
            Format::Psd => &["psd"],
            Format::Svg => &["svg"],
            Format::Cr2 => &["cr2"],
            Format::Orf => &["orf"],
            Format::Rw2 => &["rw2"],
            Format::Raf => &["raf"],
        }
    }

    /// Compare a declared extension (without a leading dot) with this format.
    /// A missing extension returns `None`.
    pub fn extension_matches(self, declared: Option<&str>) -> Option<bool> {
        declared.map(|extension| {
            let extension = extension.trim_start_matches('.');
            self.extensions()
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(extension))
        })
    }
}

/// How strongly the bytes identify the format.
///
/// This says nothing about file integrity or whether other software can open
/// the file; those are separate fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    Certain,
    Heuristic,
    None,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::Certain => "certain",
            Confidence::Heuristic => "heuristic",
            Confidence::None => "none",
        }
    }
}

/// Outcome of content-based detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detection {
    Known {
        format: Format,
        confidence: Confidence,
    },
    /// No known signature matched.
    Unknown,
    /// The prefix matches the start of exactly one known signature but is too
    /// short to confirm it. The CLI reports this as `DECODE_FAILED`.
    IncompleteSignature,
}

impl Detection {
    pub fn format(self) -> Option<Format> {
        match self {
            Detection::Known { format, .. } => Some(format),
            Detection::Unknown | Detection::IncompleteSignature => None,
        }
    }

    pub fn confidence(self) -> Confidence {
        match self {
            Detection::Known { confidence, .. } => confidence,
            Detection::Unknown | Detection::IncompleteSignature => Confidence::None,
        }
    }
}
