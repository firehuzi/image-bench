//! Resource limits for header and metadata parsing.
//!
//! Defaults come from SPEC §10.1. Hard caps are the values the CLI may never
//! exceed even if a caller asks for more.

/// Limits applied to one file.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Maximum file size accepted at all.
    pub max_file_bytes: u64,
    /// Maximum bytes read for headers and metadata per file.
    pub max_metadata_bytes: u64,
    /// Maximum size of a single read.
    pub max_read_chunk: usize,
    /// Maximum PNG chunks inspected.
    pub max_png_chunks: usize,
    /// Maximum size of one PNG chunk we will read into memory.
    pub max_png_chunk_bytes: u64,
    /// Maximum JPEG segments inspected.
    pub max_jpeg_segments: usize,
    /// Maximum entries in one IFD.
    pub max_ifd_entries: usize,
    /// Maximum IFD nesting depth.
    pub max_ifd_depth: usize,
    /// Maximum bytes for a single tag value.
    pub max_tag_bytes: u64,
    /// Maximum PNG text entries.
    pub max_text_entries: usize,
    /// Maximum bytes for one PNG text entry.
    pub max_text_entry_bytes: usize,
    /// Maximum TIFF IFDs followed for the frame count.
    pub max_tiff_ifds: usize,
    /// Maximum GIF blocks scanned.
    pub max_gif_blocks: usize,
    /// Maximum WebP chunks inspected.
    pub max_webp_chunks: usize,
    /// Maximum ISO BMFF boxes inspected.
    pub max_bmff_boxes: usize,
    /// Maximum ISO BMFF box nesting depth.
    pub max_bmff_depth: usize,
    /// Maximum prefix read for ISO BMFF parsing.
    pub max_bmff_prefix: usize,
}

impl Limits {
    /// Clamp every field to the hard cap. Callers may lower limits, never raise
    /// them past these values.
    pub fn clamped(self) -> Self {
        use hard::*;
        Self {
            max_file_bytes: self.max_file_bytes.min(MAX_FILE_BYTES),
            max_metadata_bytes: self.max_metadata_bytes.min(MAX_METADATA_BYTES),
            max_read_chunk: self.max_read_chunk.min(MAX_READ_CHUNK),
            max_png_chunks: self.max_png_chunks.min(MAX_PNG_CHUNKS),
            max_png_chunk_bytes: self.max_png_chunk_bytes.min(MAX_PNG_CHUNK_BYTES),
            max_jpeg_segments: self.max_jpeg_segments.min(MAX_JPEG_SEGMENTS),
            max_ifd_entries: self.max_ifd_entries.min(MAX_IFD_ENTRIES),
            max_ifd_depth: self.max_ifd_depth.min(MAX_IFD_DEPTH),
            max_tag_bytes: self.max_tag_bytes.min(MAX_TAG_BYTES),
            max_text_entries: self.max_text_entries.min(MAX_TEXT_ENTRIES),
            max_text_entry_bytes: self.max_text_entry_bytes.min(MAX_TEXT_ENTRY_BYTES),
            max_tiff_ifds: self.max_tiff_ifds.min(MAX_TIFF_IFDS),
            max_gif_blocks: self.max_gif_blocks.min(MAX_GIF_BLOCKS),
            max_webp_chunks: self.max_webp_chunks.min(MAX_WEBP_CHUNKS),
            max_bmff_boxes: self.max_bmff_boxes.min(MAX_BMFF_BOXES),
            max_bmff_depth: self.max_bmff_depth.min(MAX_BMFF_DEPTH),
            max_bmff_prefix: self.max_bmff_prefix.min(MAX_BMFF_PREFIX),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file_bytes: 256 * 1024 * 1024,
            max_metadata_bytes: 16 * 1024 * 1024,
            max_read_chunk: 1024 * 1024,
            max_png_chunks: 1024,
            max_png_chunk_bytes: 8 * 1024 * 1024,
            max_jpeg_segments: 256,
            max_ifd_entries: 4096,
            max_ifd_depth: 4,
            max_tag_bytes: 1024 * 1024,
            max_text_entries: 64,
            max_text_entry_bytes: 4096,
            max_tiff_ifds: 64,
            max_gif_blocks: 65536,
            max_webp_chunks: 1024,
            max_bmff_boxes: 1000,
            max_bmff_depth: 8,
            max_bmff_prefix: 2 * 1024 * 1024,
        }
    }
}

/// Hard caps. A caller may lower limits but never raise them past these.
pub mod hard {
    pub const MAX_FILE_BYTES: u64 = 1024 * 1024 * 1024;
    pub const MAX_METADATA_BYTES: u64 = 64 * 1024 * 1024;
    pub const MAX_READ_CHUNK: usize = 4 * 1024 * 1024;
    pub const MAX_PNG_CHUNKS: usize = 4096;
    pub const MAX_PNG_CHUNK_BYTES: u64 = 16 * 1024 * 1024;
    pub const MAX_JPEG_SEGMENTS: usize = 1024;
    pub const MAX_IFD_ENTRIES: usize = 16384;
    pub const MAX_IFD_DEPTH: usize = 8;
    pub const MAX_TAG_BYTES: u64 = 4 * 1024 * 1024;
    pub const MAX_TEXT_ENTRIES: usize = 256;
    pub const MAX_TEXT_ENTRY_BYTES: usize = 16 * 1024;
    pub const MAX_TIFF_IFDS: usize = 256;
    pub const MAX_GIF_BLOCKS: usize = 100_000;
    pub const MAX_WEBP_CHUNKS: usize = 4096;
    pub const MAX_BMFF_BOXES: usize = 4096;
    pub const MAX_BMFF_DEPTH: usize = 16;
    pub const MAX_BMFF_PREFIX: usize = 2 * 1024 * 1024;
}
