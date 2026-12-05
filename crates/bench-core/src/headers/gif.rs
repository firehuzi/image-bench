//! GIF block scan: logical screen, transparency, and frame count.

use std::io::{Read, Seek};

use super::{le_u16, BitDepthBasis, HeaderInfo, HeaderResult};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

pub fn parse<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<HeaderResult, BenchError> {
    let mut info = HeaderInfo::default();
    let file_len = reader.len();

    if file_len < 13 {
        return Ok(HeaderResult {
            info,
            damaged: true,
            limit_hit: false,
        });
    }

    let head = reader.read_at(0, 13)?;
    if &head[0..6] != b"GIF87a" && &head[0..6] != b"GIF89a" {
        return Ok(HeaderResult {
            info,
            damaged: true,
            limit_hit: false,
        });
    }

    info.width = Some(le_u16(&head[6..8]) as u32);
    info.height = Some(le_u16(&head[8..10]) as u32);
    let packed = head[10];
    info.bit_depth = Some((((packed >> 4) & 0x07) + 1) as u16);
    info.bit_depth_basis = BitDepthBasis::PaletteIndex;

    let mut offset = 13u64;
    if packed & 0x80 != 0 {
        let table_size = 3u64 * (1u64 << ((packed & 0x07) as u32 + 1));
        offset = offset.saturating_add(table_size);
    }

    let mut frame_count = 0u32;
    let mut has_alpha = false;
    let mut blocks = 0usize;
    let mut damaged = false;
    let mut limit_hit = false;
    let mut saw_trailer = false;

    while offset < file_len {
        if blocks >= reader.limits().max_gif_blocks {
            limit_hit = true;
            break;
        }
        blocks += 1;

        let introducer = reader.u8_at(offset)?;
        offset += 1;

        match introducer {
            0x3B => {
                saw_trailer = true;
                break;
            }
            0x21 => {
                if offset >= file_len {
                    damaged = true;
                    break;
                }
                let label = reader.u8_at(offset)?;
                offset += 1;

                if label == 0xF9 {
                    if offset >= file_len {
                        damaged = true;
                        break;
                    }
                    let size = reader.u8_at(offset)? as u64;
                    offset += 1;
                    if size < 4 || offset.saturating_add(size) > file_len {
                        damaged = true;
                        break;
                    }
                    let data = reader.read_at(offset, 4)?;
                    if data[0] & 0x01 != 0 {
                        has_alpha = true;
                    }
                    offset += size;
                    if offset >= file_len {
                        damaged = true;
                        break;
                    }
                    if reader.u8_at(offset)? != 0 {
                        damaged = true;
                        break;
                    }
                    offset += 1;
                } else {
                    let (next, hit) =
                        skip_sub_blocks(reader, offset, file_len, &mut blocks)?;
                    offset = next;
                    if hit {
                        limit_hit = true;
                        break;
                    }
                }
            }
            0x2C => {
                if offset + 9 > file_len {
                    damaged = true;
                    break;
                }
                let descriptor = reader.read_at(offset, 9)?;
                let local_packed = descriptor[8];
                offset += 9;
                if local_packed & 0x80 != 0 {
                    let table_size = 3u64 * (1u64 << ((local_packed & 0x07) as u32 + 1));
                    offset = offset.saturating_add(table_size);
                }
                if offset >= file_len {
                    damaged = true;
                    break;
                }
                let _lzw_min_code_size = reader.u8_at(offset)?;
                offset += 1;
                let (next, hit) =
                    skip_sub_blocks(reader, offset, file_len, &mut blocks)?;
                offset = next;
                frame_count += 1;
                if hit {
                    limit_hit = true;
                    break;
                }
            }
            _ => {
                damaged = true;
                break;
            }
        }
    }

    if !saw_trailer && !limit_hit {
        damaged = true;
    }

    if limit_hit {
        info.frame_count = None;
        info.animated = None;
        info.has_alpha = None;
    } else {
        info.frame_count = Some(frame_count);
        info.animated = Some(frame_count > 1);
        info.has_alpha = Some(has_alpha);
    }

    Ok(HeaderResult {
        info,
        damaged,
        limit_hit,
    })
}

fn skip_sub_blocks<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    mut offset: u64,
    file_len: u64,
    blocks: &mut usize,
) -> Result<(u64, bool), BenchError> {
    loop {
        if *blocks >= reader.limits().max_gif_blocks {
            return Ok((offset, true));
        }
        if offset >= file_len {
            return Ok((offset, false));
        }
        let size = reader.u8_at(offset)? as u64;
        *blocks += 1;
        offset += 1;
        if size == 0 {
            return Ok((offset, false));
        }
        if offset.saturating_add(size) > file_len {
            return Ok((offset, false));
        }
        offset += size;
    }
}
