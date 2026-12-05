//! ISO BMFF box scan for AVIF / HEIC / HEIF dimensions.
//!
//! V0.1 takes the first `ispe` inside `meta/iprp/ipco`. It does not resolve
//! `pitm`/`ipma` mappings; when several `ispe` boxes exist, only the first is
//! reported. Multi-image and sequence dimensions are not promised.

use super::{be_u32, be_u64, HeaderInfo, HeaderResult};

/// Parse a bounded prefix. `max_boxes` bounds the number of boxes inspected.
pub fn parse(prefix: &[u8], max_boxes: usize) -> HeaderResult {
    let mut info = HeaderInfo::default();
    let mut budget = max_boxes;
    let mut damaged = false;
    let found = find_meta_ispe(prefix, &mut budget, &mut damaged);

    if let Some((width, height)) = found {
        info.width = Some(width);
        info.height = Some(height);
    }

    HeaderResult {
        info,
        damaged: damaged && found.is_none(),
        limit_hit: budget == 0 && found.is_none(),
    }
}

// Nesting is a fixed three-level walk (meta → iprp → ipco) rather than a
// recursive descent, so the box count budget is the only limit needed; there
// is no depth limit (PA-3).
fn find_meta_ispe(
    data: &[u8],
    budget: &mut usize,
    damaged: &mut bool,
) -> Option<(u32, u32)> {
    let meta = match find_box(data, 0, data.len(), *b"meta", budget) {
        Ok(value) => value,
        Err(()) => {
            *damaged = true;
            return None;
        }
    };
    let (meta_start, meta_end) = meta?;

    // `meta` is a full box: skip version and flags.
    if meta_start.checked_add(4).map_or(true, |value| value > meta_end) {
        *damaged = true;
        return None;
    }
    let children_start = meta_start + 4;

    let iprp = match find_box(data, children_start, meta_end, *b"iprp", budget) {
        Ok(value) => value,
        Err(()) => {
            *damaged = true;
            return None;
        }
    };
    let (iprp_start, iprp_end) = iprp?;

    let ipco = match find_box(data, iprp_start, iprp_end, *b"ipco", budget) {
        Ok(value) => value,
        Err(()) => {
            *damaged = true;
            return None;
        }
    };
    let (mut position, ipco_end) = ipco?;

    while position < ipco_end {
        if *budget == 0 {
            return None;
        }
        *budget -= 1;

        let (payload, next, kind) = match box_at(data, position, ipco_end) {
            Ok(value) => value,
            Err(()) => {
                *damaged = true;
                return None;
            }
        };

        if &kind[..] == b"ispe" {
            if payload.checked_add(12).map_or(false, |end| end <= next) {
                let width = be_u32(&data[payload + 4..payload + 8]);
                let height = be_u32(&data[payload + 8..payload + 12]);
                return Some((width, height));
            }
            *damaged = true;
            return None;
        }

        position = next;
    }

    None
}

fn find_box(
    data: &[u8],
    start: usize,
    end: usize,
    wanted: [u8; 4],
    budget: &mut usize,
) -> Result<Option<(usize, usize)>, ()> {
    let mut position = start;
    while position < end {
        if *budget == 0 {
            return Ok(None);
        }
        *budget -= 1;

        let (payload, next, kind) = box_at(data, position, end)?;
        if kind == wanted {
            return Ok(Some((payload, next)));
        }
        position = next;
    }
    Ok(None)
}

fn box_at(data: &[u8], position: usize, end: usize) -> Result<(usize, usize, [u8; 4]), ()> {
    if position.checked_add(8).map_or(true, |value| value > end) {
        return Err(());
    }

    let size32 = be_u32(&data[position..position + 4]) as u64;
    let kind = [
        data[position + 4],
        data[position + 5],
        data[position + 6],
        data[position + 7],
    ];

    let (size, header) = if size32 == 1 {
        if position.checked_add(16).map_or(true, |value| value > end) {
            return Err(());
        }
        (be_u64(&data[position + 8..position + 16]), 16usize)
    } else if size32 == 0 {
        ((end - position) as u64, 8usize)
    } else {
        (size32, 8usize)
    };

    if size < header as u64 {
        return Err(());
    }
    let box_end = (position as u64).checked_add(size).ok_or(())?;
    if box_end > end as u64 {
        return Err(());
    }

    Ok((position + header, box_end as usize, kind))
}
