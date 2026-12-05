//! ICO / CUR directory: choose the largest entry.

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

    if file_len < 6 {
        return Ok(damaged(info));
    }
    let head = reader.read_at(0, 6)?;
    let reserved = le_u16(&head[0..2]);
    let kind = le_u16(&head[2..4]);
    let count = le_u16(&head[4..6]);
    if reserved != 0 || !(kind == 1 || kind == 2) || count == 0 {
        return Ok(damaged(info));
    }

    let cap = (count as usize).min(1024);
    let needed = (cap as u64).saturating_mul(16);
    if 6u64.saturating_add(needed) > file_len {
        return Ok(damaged(info));
    }
    let raw = reader.read_at(6, needed as usize)?;

    let mut best: Option<(u32, u32, u32, u16, u64)> = None; // width, height, area, bitcount, offset
    for index in 0..cap {
        let entry = &raw[index * 16..index * 16 + 16];
        let width = if entry[0] == 0 { 256u32 } else { entry[0] as u32 };
        let height = if entry[1] == 0 { 256u32 } else { entry[1] as u32 };
        let bit_count = le_u16(&entry[6..8]);
        let bytes = le_u32(&entry[8..12]) as u64;
        let offset = le_u32(&entry[12..16]) as u64;
        if offset.saturating_add(bytes) > file_len {
            continue;
        }
        let area = width.saturating_mul(height);
        match best {
            Some((best_area, _, _, _, _)) if best_area >= area => {}
            _ => best = Some((area, width, height, bit_count, offset)),
        }
    }

    let (_, width, height, bit_count, _) = match best {
        Some(value) => value,
        None => return Ok(damaged(info)),
    };

    info.width = Some(width);
    info.height = Some(height);
    info.bit_depth = Some(bit_count);
    info.bit_depth_basis = BitDepthBasis::BitsPerPixel;
    info.has_alpha = if bit_count == 32 { Some(true) } else { None };

    let limit_hit = (count as usize) > cap;
    Ok(HeaderResult {
        info,
        damaged: false,
        limit_hit,
    })
}

fn damaged(info: HeaderInfo) -> HeaderResult {
    HeaderResult {
        info,
        damaged: true,
        limit_hit: false,
    }
}
