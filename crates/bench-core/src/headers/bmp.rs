//! BMP DIB header: dimensions, bit depth, and a conservative alpha check.

use std::io::{Read, Seek};

use super::{le_u16, le_u32, BitDepthBasis, HeaderInfo, HeaderResult};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub fn parse<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<HeaderResult, BenchError> {
    let mut info = HeaderInfo {
        frame_count: Some(1),
        animated: Some(false),
        ..HeaderInfo::default()
    };
    let file_len = reader.len();

    if file_len < 18 {
        return Ok(damaged(info));
    }
    let head = reader.read_at(0, 18)?;
    if &head[0..2] != b"BM" {
        return Ok(damaged(info));
    }

    let dib_size = le_u32(&head[14..18]) as u64;

    if dib_size == 12 {
        if file_len < 26 {
            return Ok(damaged(info));
        }
        let data = reader.read_at(18, 8)?;
        let width = le_u16(&data[0..2]) as u32;
        let height = le_u16(&data[2..4]) as u32;
        let bit_count = le_u16(&data[6..8]);
        info.width = Some(width);
        info.height = Some(height);
        info.bit_depth = Some(bit_count);
        info.bit_depth_basis = BitDepthBasis::BitsPerPixel;
        info.has_alpha = if bit_count == 32 { None } else { Some(false) };
        if width == 0 || height == 0 {
            return Ok(damaged(info));
        }
        return Ok(HeaderResult {
            info,
            damaged: false,
            limit_hit: false,
        });
    }

    if dib_size < 40 {
        return Ok(damaged(info));
    }
    if file_len < 34 {
        return Ok(damaged(info));
    }

    let data = reader.read_at(18, 16)?;
    let width = (le_u32(&data[0..4]) as i32).unsigned_abs();
    let height = (le_u32(&data[4..8]) as i32).unsigned_abs();
    let bit_count = le_u16(&data[10..12]);
    let compression = le_u32(&data[12..16]);

    info.width = Some(width);
    info.height = Some(height);
    info.bit_depth = Some(bit_count);
    info.bit_depth_basis = BitDepthBasis::BitsPerPixel;

    info.has_alpha = if bit_count == 32 {
        if compression == 3 && file_len >= 70 {
            let mask = le_u32(&reader.read_at(66, 4)?);
            Some(mask != 0)
        } else {
            None
        }
    } else {
        Some(false)
    };

    if width == 0 || height == 0 {
        return Ok(damaged(info));
    }

    Ok(HeaderResult {
        info,
        damaged: false,
        limit_hit: false,
    })
}

fn damaged(info: HeaderInfo) -> HeaderResult {
    HeaderResult {
        info,
        damaged: true,
        limit_hit: false,
    }
}
