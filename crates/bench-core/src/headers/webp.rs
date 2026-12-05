//! WebP RIFF chunk scan: canvas, VP8/VP8L dimensions, alpha, animation.

use std::io::{Read, Seek};

use super::{le_u16, le_u24, le_u32, BitDepthBasis, HeaderInfo, HeaderResult};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub fn parse<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<HeaderResult, BenchError> {
    let mut info = HeaderInfo::default();
    let file_len = reader.len();

    if file_len < 12 {
        return Ok(HeaderResult {
            info,
            damaged: true,
            limit_hit: false,
        });
    }

    let head = reader.read_at(0, 12)?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WEBP" {
        return Ok(HeaderResult {
            info,
            damaged: true,
            limit_hit: false,
        });
    }

    let riff_size = le_u32(&head[4..8]) as u64;
    let container_end = riff_size.saturating_add(8).min(file_len);
    let mut damaged = riff_size.saturating_add(8) > file_len;
    let mut offset = 12u64;
    let mut chunks = 0usize;
    let mut limit_hit = false;
    let mut saw_image = false;
    let mut alpha: Option<bool> = None;
    let mut animated_flag = false;
    let mut frame_chunks = 0u32;

    let max_chunks = reader.limits().max_webp_chunks;
    while offset < container_end {
        if chunks >= max_chunks {
            limit_hit = true;
            break;
        }
        if offset + 8 > container_end {
            damaged = true;
            break;
        }

        let chunk_head = reader.read_at(offset, 8)?;
        let size = le_u32(&chunk_head[4..8]) as u64;
        let fourcc = [chunk_head[0], chunk_head[1], chunk_head[2], chunk_head[3]];
        let data_offset = offset + 8;
        let padded = size.saturating_add(size & 1);
        let next = match data_offset.checked_add(padded) {
            Some(next) => next,
            None => {
                damaged = true;
                break;
            }
        };
        if next > container_end {
            damaged = true;
            break;
        }

        match &fourcc[..] {
            b"VP8X" => {
                if size >= 10 {
                    let data = reader.read_at(data_offset, 10)?;
                    let flags = data[0];
                    alpha = Some(flags & 0x10 != 0);
                    animated_flag = flags & 0x02 != 0;
                    info.width = Some(le_u24(&data[4..7]) + 1);
                    info.height = Some(le_u24(&data[7..10]) + 1);
                    info.bit_depth = Some(8);
                    info.bit_depth_basis = BitDepthBasis::PerChannel;
                    saw_image = true;
                } else {
                    damaged = true;
                }
            }
            b"VP8 " => {
                if size >= 10 {
                    let data = reader.read_at(data_offset, 10)?;
                    if data[3..6] == [0x9D, 0x01, 0x2A] {
                        if info.width.is_none() {
                            info.width = Some((le_u16(&data[6..8]) & 0x3FFF) as u32);
                            info.height = Some((le_u16(&data[8..10]) & 0x3FFF) as u32);
                        }
                        info.bit_depth = Some(8);
                        info.bit_depth_basis = BitDepthBasis::PerChannel;
                        saw_image = true;
                        if alpha.is_none() {
                            alpha = Some(false);
                        }
                    } else {
                        damaged = true;
                    }
                } else {
                    damaged = true;
                }
            }
            b"VP8L" => {
                if size >= 5 {
                    let data = reader.read_at(data_offset, 5)?;
                    if data[0] == 0x2F {
                        let bits = le_u32(&data[1..5]);
                        if info.width.is_none() {
                            info.width = Some((bits & 0x3FFF) + 1);
                            info.height = Some(((bits >> 14) & 0x3FFF) + 1);
                        }
                        info.bit_depth = Some(8);
                        info.bit_depth_basis = BitDepthBasis::PerChannel;
                        if alpha.is_none() {
                            alpha = Some(((bits >> 28) & 1) != 0);
                        }
                        saw_image = true;
                    } else {
                        damaged = true;
                    }
                } else {
                    damaged = true;
                }
            }
            b"ANMF" => {
                frame_chunks += 1;
            }
            _ => {}
        }

        offset = next;
        chunks += 1;
    }

    if !saw_image {
        damaged = true;
    }

    let frames = if limit_hit {
        None
    } else if animated_flag || frame_chunks > 0 {
        Some(frame_chunks.max(1))
    } else {
        Some(1)
    };

    info.frame_count = frames;
    info.animated = frames.map(|count| count > 1);
    info.has_alpha = if limit_hit { None } else { alpha };

    Ok(HeaderResult {
        info,
        damaged,
        limit_hit,
    })
}
