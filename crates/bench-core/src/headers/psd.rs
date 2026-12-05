//! PSD file header: canvas, depth, and channel count.

use std::io::{Read, Seek};

use super::{be_u16, be_u32, BitDepthBasis, HeaderInfo, HeaderResult};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub fn parse<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<HeaderResult, BenchError> {
    let mut info = HeaderInfo {
        frame_count: Some(1),
        animated: Some(false),
        ..HeaderInfo::default()
    };
    if reader.len() < 26 {
        return Ok(damaged(info));
    }

    let head = reader.read_at(0, 26)?;
    if &head[0..4] != b"8BPS" {
        return Ok(damaged(info));
    }
    let version = be_u16(&head[4..6]);
    if version != 1 {
        return Ok(damaged(info));
    }

    let channels = be_u16(&head[12..14]);
    let height = be_u32(&head[14..18]);
    let width = be_u32(&head[18..22]);
    let depth = be_u16(&head[22..24]);
    let color_mode = be_u16(&head[24..26]);

    info.width = Some(width);
    info.height = Some(height);
    info.bit_depth = Some(depth);
    info.bit_depth_basis = BitDepthBasis::PerChannel;

    let base_channels: u16 = match color_mode {
        0 | 1 | 2 | 8 => 1,
        3 | 9 => 3,
        4 => 4,
        7 => 0,
        _ => 0,
    };
    info.has_alpha = if base_channels == 0 {
        None
    } else {
        Some(channels > base_channels)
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
