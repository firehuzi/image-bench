//! JPEG segment scan: dimensions and bit depth from SOF.

use std::io::{Read, Seek};

use super::{be_u16, HeaderInfo, HeaderResult};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub fn parse<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<HeaderResult, BenchError> {
    let mut info = HeaderInfo {
        has_alpha: Some(false),
        frame_count: Some(1),
        animated: Some(false),
        ..HeaderInfo::default()
    };

    let file_len = reader.len();
    if file_len < 4 {
        return Ok(HeaderResult {
            info,
            damaged: true,
            limit_hit: false,
        });
    }
    if reader.read_at(0, 2)? != [0xFF, 0xD8] {
        return Ok(HeaderResult {
            info,
            damaged: true,
            limit_hit: false,
        });
    }

    let mut offset = 2u64;
    let mut segments = 0usize;
    let mut limit_hit = false;
    let mut saw_sof = false;
    let max_segments = reader.limits().max_jpeg_segments;

    while offset < file_len {
        if segments >= max_segments {
            limit_hit = true;
            break;
        }
        if offset + 2 > file_len {
            break;
        }
        if reader.u8_at(offset)? != 0xFF {
            break;
        }
        offset += 1;

        let mut marker = reader.u8_at(offset)?;
        offset += 1;
        while marker == 0xFF {
            if offset >= file_len {
                break;
            }
            marker = reader.u8_at(offset)?;
            offset += 1;
        }

        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            segments += 1;
            continue;
        }

        if offset + 2 > file_len {
            break;
        }
        let segment_len = reader.u16_be_at(offset)? as u64;
        if segment_len < 2 {
            break;
        }
        let payload = offset + 2;
        let payload_len = segment_len - 2;
        if payload.saturating_add(payload_len) > file_len {
            break;
        }

        if is_sof(marker) {
            if payload_len >= 5 {
                let head = reader.read_at(payload, 5)?;
                info.bit_depth = Some(head[0] as u16);
                info.bit_depth_basis = super::BitDepthBasis::PerChannel;
                info.height = Some(be_u16(&head[1..3]) as u32);
                info.width = Some(be_u16(&head[3..5]) as u32);
                saw_sof = true;
            }
            break;
        }

        segments += 1;
        offset = payload + payload_len;
    }

    let damaged = !saw_sof || info.width == Some(0) || info.height == Some(0);
    Ok(HeaderResult {
        info,
        damaged,
        limit_hit,
    })
}

fn is_sof(marker: u8) -> bool {
    matches!(
        marker,
        0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
    )
}
