//! PNG chunk scan: IHDR, tRNS, acTL. No pixel decoding.

use std::io::{Read, Seek};

use super::{be_u32, BitDepthBasis, HeaderInfo, HeaderResult};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

pub fn parse<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<HeaderResult, BenchError> {
    let mut info = HeaderInfo::default();
    let file_len = reader.len();

    if file_len < 8 || reader.read_at(0, 8)?.as_slice() != SIGNATURE {
        return Ok(HeaderResult {
            info,
            damaged: true,
            limit_hit: false,
        });
    }

    let mut offset = 8u64;
    let mut chunks = 0usize;
    let mut damaged = false;
    let mut limit_hit = false;
    let mut saw_ihdr = false;
    let mut color_type: Option<u8> = None;
    let mut alpha: Option<bool> = None;
    let mut frames: Option<u32> = None;

    let max_chunks = reader.limits().max_png_chunks;
    while offset < file_len {
        if chunks >= max_chunks {
            limit_hit = true;
            break;
        }
        if offset + 8 > file_len {
            damaged = true;
            break;
        }

        let head = reader.read_at(offset, 8)?;
        let data_len = be_u32(&head[0..4]) as u64;
        let kind = [head[4], head[5], head[6], head[7]];
        let data_offset = offset + 8;
        let next = match data_offset
            .checked_add(data_len)
            .and_then(|value| value.checked_add(4))
        {
            Some(next) => next,
            None => {
                damaged = true;
                break;
            }
        };
        if next > file_len {
            damaged = true;
            break;
        }

        match &kind[..] {
            b"IHDR" => {
                if chunks != 0 || data_len != 13 {
                    damaged = true;
                } else {
                    let data = reader.read_at(data_offset, 13)?;
                    info.width = Some(be_u32(&data[0..4]));
                    info.height = Some(be_u32(&data[4..8]));
                    let depth = data[8];
                    let color = data[9];
                    info.bit_depth = Some(depth as u16);
                    info.bit_depth_basis = if color == 3 {
                        BitDepthBasis::PaletteIndex
                    } else {
                        BitDepthBasis::PerChannel
                    };
                    alpha = Some(matches!(color, 4 | 6));
                    color_type = Some(color);
                    saw_ihdr = true;
                }
            }
            b"tRNS" => {
                if alpha.is_some() {
                    alpha = Some(true);
                }
            }
            b"acTL" => {
                if data_len >= 4 {
                    let data = reader.read_at(data_offset, 4)?;
                    frames = Some(be_u32(&data));
                }
            }
            b"IEND" => {
                break;
            }
            _ => {}
        }

        offset = next;
        chunks += 1;
    }

    if !saw_ihdr {
        damaged = true;
    }

    if limit_hit {
        frames = None;
        if !matches!(color_type, Some(4) | Some(6)) {
            alpha = None;
        }
    } else if frames.is_none() && saw_ihdr {
        frames = Some(1);
    }

    info.frame_count = frames;
    info.animated = frames.map(|count| count > 1);
    info.has_alpha = alpha;

    Ok(HeaderResult {
        info,
        damaged,
        limit_hit,
    })
}
