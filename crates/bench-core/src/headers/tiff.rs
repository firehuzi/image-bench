//! Minimal TIFF IFD reader used by TIFF, CR2, ORF, and RW2.

use std::io::{Read, Seek};

use super::{be_u16, be_u32, le_u16, le_u32, BitDepthBasis, HeaderInfo, HeaderResult};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

struct Entry {
    tag: u16,
    typ: u16,
    count: u32,
    value_field: [u8; 4],
}

struct Ifd {
    entries: Vec<Entry>,
    next: u32,
    limit_hit: bool,
}

pub fn parse<R: Read + Seek>(reader: &mut BoundedReader<R>) -> Result<HeaderResult, BenchError> {
    let mut info = HeaderInfo {
        has_alpha: Some(false),
        frame_count: Some(1),
        animated: Some(false),
        ..HeaderInfo::default()
    };
    let file_len = reader.len();
    if file_len < 8 {
        return Ok(damaged(info, false));
    }

    let header = reader.read_at(0, 8)?;
    let little = match &header[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Ok(damaged(info, false)),
    };
    let magic = if little {
        le_u16(&header[2..4])
    } else {
        be_u16(&header[2..4])
    };
    // Plain TIFF and CR2 use magic 42. ORF ("IIRO" / "MMOR") and RW2 ("IIU\0")
    // keep the IFD layout but replace the magic word; the format was already
    // established by signature detection, so accept those magic values here
    // (SPEC §6.1). 0x4F52 is "RO" little-endian and "OR" big-endian.
    let magic_ok = magic == 42 || magic == 0x4F52 || (little && magic == 0x0055);
    if !magic_ok {
        return Ok(damaged(info, false));
    }

    let ifd0 = if little {
        le_u32(&header[4..8])
    } else {
        be_u32(&header[4..8])
    } as u64;

    let max_entries = reader.limits().max_ifd_entries;
    let max_ifds = reader.limits().max_tiff_ifds;
    let mut current = ifd0;
    let mut pages = 0u32;
    let mut damaged_ifd = false;
    let mut limit_hit = false;
    let mut first = true;

    while current != 0 && (pages as usize) < max_ifds {
        let (ifd_option, budget_hit) = read_ifd(reader, current, little, max_entries)?;
        if budget_hit {
            limit_hit = true;
            break;
        }
        let ifd = match ifd_option {
            Some(ifd) => ifd,
            None => {
                damaged_ifd = true;
                break;
            }
        };
        if ifd.limit_hit {
            limit_hit = true;
        }
        if first {
            apply_ifd0(reader, &ifd, little, &mut info)?;
            first = false;
        }
        pages += 1;
        current = ifd.next as u64;
        if current != 0 && pages as usize >= max_ifds {
            limit_hit = true;
        }
    }

    if pages == 0 {
        damaged_ifd = true;
    }
    if info.width.is_none() || info.height.is_none() {
        damaged_ifd = true;
    }

    if limit_hit {
        info.frame_count = None;
        info.animated = None;
    } else {
        info.frame_count = Some(pages.max(1));
        info.animated = Some(pages > 1);
    }
    if info.bit_depth.is_none() {
        info.bit_depth_basis = BitDepthBasis::Unknown;
    }

    Ok(HeaderResult {
        info,
        damaged: damaged_ifd,
        limit_hit,
    })
}

fn damaged(info: HeaderInfo, limit_hit: bool) -> HeaderResult {
    HeaderResult {
        info,
        damaged: true,
        limit_hit,
    }
}

fn apply_ifd0<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    ifd: &Ifd,
    little: bool,
    info: &mut HeaderInfo,
) -> Result<(), BenchError> {
    for entry in &ifd.entries {
        match entry.tag {
            256 => info.width = first_value(reader, entry, little)?,
            257 => info.height = first_value(reader, entry, little)?,
            258 => {
                info.bit_depth = first_value(reader, entry, little)?.map(|value| value as u16);
                info.bit_depth_basis = BitDepthBasis::PerChannel;
            }
            338 => {
                if let Some(value) = first_value(reader, entry, little)? {
                    info.has_alpha = Some(value == 1 || value == 2);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn first_value<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    entry: &Entry,
    little: bool,
) -> Result<Option<u32>, BenchError> {
    if entry.count == 0 {
        return Ok(None);
    }
    let element_size = match entry.typ {
        1 | 2 | 6 | 7 => 1u64,
        3 | 8 => 2,
        4 | 9 | 11 => 4,
        5 | 10 | 12 => 8,
        _ => return Ok(None),
    };
    let total = element_size.saturating_mul(entry.count as u64);

    let bytes = if total <= 4 {
        entry.value_field[..element_size as usize].to_vec()
    } else {
        let offset = if little {
            le_u32(&entry.value_field)
        } else {
            be_u32(&entry.value_field)
        } as u64;
        if offset.saturating_add(element_size) > reader.len() {
            return Ok(None);
        }
        reader.read_at(offset, element_size as usize)?
    };

    let value = match entry.typ {
        1 | 7 => bytes[0] as u32,
        3 => {
            if little {
                le_u16(&bytes)
            } else {
                be_u16(&bytes)
            }
        }
        .into(),
        4 => {
            if little {
                le_u32(&bytes)
            } else {
                be_u32(&bytes)
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(value))
}

fn read_ifd<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    offset: u64,
    little: bool,
    max_entries: usize,
) -> Result<(Option<Ifd>, bool), BenchError> {
    let file_len = reader.len();
    if offset.saturating_add(2) > file_len {
        return Ok((None, false));
    }
    let count_u16 = if little {
        reader.u16_le_at(offset)?
    } else {
        reader.u16_be_at(offset)?
    };
    let count = count_u16 as usize;
    let truncated = count > max_entries;
    let cap = count.min(max_entries);
    // PA-11: when the entry count exceeds the cap, the real `next` pointer sits
    // after `count * 12` bytes, not `cap * 12`. Reading at `cap * 12` would pick
    // up the middle of an entry. A truncated IFD is reported as a limit hit and
    // the chain stops here instead of following a bogus offset.
    let needed = (cap as u64)
        .saturating_mul(12)
        .saturating_add(if truncated { 0 } else { 4 });
    let start = offset.saturating_add(2);
    if start.saturating_add(needed) > file_len {
        return Ok((None, false));
    }

    let raw = match reader.read_at(start, needed as usize) {
        Ok(raw) => raw,
        Err(error) if error.code == "METADATA_LIMIT_REACHED" => return Ok((None, true)),
        Err(error) => return Err(error),
    };

    let mut entries = Vec::with_capacity(cap);
    for index in 0..cap {
        let slice = &raw[index * 12..index * 12 + 12];
        let tag = if little {
            le_u16(&slice[0..2])
        } else {
            be_u16(&slice[0..2])
        };
        let typ = if little {
            le_u16(&slice[2..4])
        } else {
            be_u16(&slice[2..4])
        };
        let value_count = if little {
            le_u32(&slice[4..8])
        } else {
            be_u32(&slice[4..8])
        };
        entries.push(Entry {
            tag,
            typ,
            count: value_count,
            value_field: [slice[8], slice[9], slice[10], slice[11]],
        });
    }

    let next = if truncated {
        0
    } else {
        let next_start = cap * 12;
        if little {
            le_u32(&raw[next_start..next_start + 4])
        } else {
            be_u32(&raw[next_start..next_start + 4])
        }
    };

    Ok((
        Some(Ifd {
            entries,
            next,
            limit_hit: truncated,
        }),
        false,
    ))
}
