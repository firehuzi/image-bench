//! Minimal TIFF / IFD reader for EXIF.
//!
//! Only the fields in SPEC §9.6 and §9.7 are decoded. Unknown tags are dropped.
//! The reader walks IFD0, then the ExifIFD and GPS IFD pointers, with a visited
//! set and a depth limit (PARSER_AUDIT R3). It never follows the IFD page chain
//! and never reads the `next` pointer, which avoids the truncated-IFD bug
//! recorded as PA-11.

use std::io::{Read, Seek};

use super::gps::{self, GpsParseResult, GpsRaw};
use super::{ExifData, SegmentState};
use crate::errors::BenchError;
use crate::reader::BoundedReader;

const TAG_MAKE: u16 = 271;
const TAG_MODEL: u16 = 272;
const TAG_ORIENTATION: u16 = 274;
const TAG_SOFTWARE: u16 = 305;
const TAG_EXIF_IFD: u16 = 34665;
const TAG_GPS_IFD: u16 = 34853;
const TAG_DATETIME_ORIGINAL: u16 = 36867;
const TAG_EXPOSURE_TIME: u16 = 33434;
const TAG_F_NUMBER: u16 = 33437;
const TAG_ISO: u16 = 34855;
const TAG_FOCAL_LENGTH: u16 = 37386;
const TAG_COLOR_SPACE: u16 = 40961;
const TAG_PIXEL_X: u16 = 40962;
const TAG_PIXEL_Y: u16 = 40963;
const TAG_LENS_MODEL: u16 = 42036;

#[derive(Debug)]
pub struct ExifParseResult {
    pub state: SegmentState,
    pub data: ExifData,
    pub gps: GpsParseResult,
    pub limit_hit: bool,
    pub parse_failed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Endian {
    Little,
    Big,
}

impl Endian {
    fn u16(self, bytes: &[u8]) -> u16 {
        let pair = [bytes[0], bytes[1]];
        match self {
            Endian::Little => u16::from_le_bytes(pair),
            Endian::Big => u16::from_be_bytes(pair),
        }
    }

    fn u32(self, bytes: &[u8]) -> u32 {
        let value = [bytes[0], bytes[1], bytes[2], bytes[3]];
        match self {
            Endian::Little => u32::from_le_bytes(value),
            Endian::Big => u32::from_be_bytes(value),
        }
    }

    fn i32(self, bytes: &[u8]) -> i32 {
        self.u32(bytes) as i32
    }
}

#[derive(Clone, Copy)]
struct Entry {
    tag: u16,
    typ: u16,
    count: u32,
    field: [u8; 4],
}

struct Ifd {
    entries: Vec<Entry>,
    truncated: bool,
}

enum IfdOut {
    Ifd(Ifd),
    Limit,
    Bad,
}

enum RawValue {
    Value(Vec<u8>),
    Missing,
    Limit,
    Bad,
}

enum ReadErr {
    Limit,
    Bad,
    Io(BenchError),
}

fn read_block<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    offset: u64,
    len: usize,
) -> Result<Vec<u8>, ReadErr> {
    match reader.read_at(offset, len) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.code == "METADATA_LIMIT_REACHED" => Err(ReadErr::Limit),
        Err(error) if error.code == "DECODE_FAILED" => Err(ReadErr::Bad),
        Err(error) => Err(ReadErr::Io(error)),
    }
}

/// Parse an EXIF payload located at `base` with `requested_len` bytes.
pub fn parse<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    base: u64,
    requested_len: u64,
) -> Result<ExifParseResult, BenchError> {
    let file_len = reader.len();
    if base > file_len {
        return Ok(corrupt_exif(false));
    }
    let len = requested_len.min(file_len - base);
    if len < 8 {
        return Ok(corrupt_exif(false));
    }

    let header = match read_block(reader, base, 8) {
        Ok(bytes) => bytes,
        Err(ReadErr::Limit) => return Ok(corrupt_exif(true)),
        Err(ReadErr::Bad) => return Ok(corrupt_exif(false)),
        Err(ReadErr::Io(error)) => return Err(error),
    };
    let endian = match &header[0..2] {
        b"II" => Endian::Little,
        b"MM" => Endian::Big,
        _ => return Ok(corrupt_exif(false)),
    };
    // TIFF and CR2 use magic 42. ORF and RW2 replace the magic word but keep
    // the IFD layout (SPEC §6.1); accept those so their EXIF is readable.
    let magic = endian.u16(&header[2..4]);
    let little = matches!(endian, Endian::Little);
    if magic != 42 && magic != 0x4F52 && !(little && magic == 0x0055) {
        return Ok(corrupt_exif(false));
    }
    let ifd0_offset = endian.u32(&header[4..8]) as u64;
    if ifd0_offset == 0 || ifd0_offset.checked_add(2).map_or(true, |end| end > len) {
        return Ok(corrupt_exif(false));
    }

    let limits = *reader.limits();
    let mut ctx = Ctx {
        reader,
        base,
        len,
        endian,
        max_entries: limits.max_ifd_entries,
        max_tag: limits.max_tag_bytes,
        field_error: false,
        limit_hit: false,
    };

    let ifd0 = match ctx.read_ifd(ifd0_offset) {
        Ok(IfdOut::Ifd(ifd)) => ifd,
        Ok(IfdOut::Limit) => return Ok(corrupt_exif(true)),
        Ok(IfdOut::Bad) => return Ok(corrupt_exif(false)),
        Err(error) => return Err(error),
    };

    let mut data = ExifData::default();
    let mut exif_ptr = None;
    let mut gps_ptr = None;
    let mut dim_x = None;
    let mut dim_y = None;

    absorb_ifd0(
        &mut ctx,
        &ifd0,
        &mut data,
        &mut exif_ptr,
        &mut gps_ptr,
        &mut dim_x,
        &mut dim_y,
    )?;

    let mut visited = vec![ifd0_offset];
    let mut gps = GpsParseResult::default();

    if limits.max_ifd_depth >= 1 {
        if let Some(offset) = exif_ptr {
            if offset != 0 {
                if visited.contains(&offset) {
                    ctx.field_error = true;
                } else {
                    visited.push(offset);
                    match ctx.read_ifd(offset) {
                        Ok(IfdOut::Ifd(ifd)) => {
                            absorb_exif_ifd(&mut ctx, &ifd, &mut data, &mut dim_x, &mut dim_y)?;
                        }
                        Ok(IfdOut::Limit) => {
                            ctx.limit_hit = true;
                            ctx.field_error = true;
                        }
                        Ok(IfdOut::Bad) => ctx.field_error = true,
                        Err(error) => return Err(error),
                    }
                }
            }
        }

        if let Some(offset) = gps_ptr {
            if offset != 0 {
                if visited.contains(&offset) {
                    ctx.field_error = true;
                    gps = corrupt_gps(false);
                } else {
                    visited.push(offset);
                    let before = ctx.field_error;
                    match ctx.read_ifd(offset) {
                        Ok(IfdOut::Ifd(ifd)) => {
                            let mut raw = GpsRaw::default();
                            absorb_gps_ifd(&mut ctx, &ifd, &mut raw)?;
                            raw.type_error = ctx.field_error && !before;
                            gps = gps::decode(&raw);
                        }
                        Ok(IfdOut::Limit) => {
                            ctx.limit_hit = true;
                            gps = corrupt_gps(true);
                        }
                        Ok(IfdOut::Bad) => gps = corrupt_gps(false),
                        Err(error) => return Err(error),
                    }
                }
            }
        }
    }

    match (dim_x, dim_y) {
        (Some(x), Some(y)) => data.pixel_dimensions = Some((x, y)),
        (None, None) => {}
        _ => ctx.field_error = true,
    }

    let parse_failed = ctx.field_error;
    let limit_hit = ctx.limit_hit;
    let state = if parse_failed || limit_hit {
        SegmentState::Partial
    } else {
        SegmentState::Parsed
    };

    Ok(ExifParseResult {
        state,
        data,
        gps,
        limit_hit,
        parse_failed,
    })
}

fn corrupt_exif(limit_hit: bool) -> ExifParseResult {
    ExifParseResult {
        state: SegmentState::Corrupt,
        data: ExifData::default(),
        gps: GpsParseResult::default(),
        limit_hit,
        parse_failed: true,
    }
}

fn corrupt_gps(limit_hit: bool) -> GpsParseResult {
    GpsParseResult {
        state: SegmentState::Corrupt,
        parse_failed: true,
        limit_hit,
        ..GpsParseResult::default()
    }
}

struct Ctx<'a, R> {
    reader: &'a mut BoundedReader<R>,
    base: u64,
    len: u64,
    endian: Endian,
    max_entries: usize,
    max_tag: u64,
    field_error: bool,
    limit_hit: bool,
}

impl<'a, R: Read + Seek> Ctx<'a, R> {
    fn read_ifd(&mut self, offset: u64) -> Result<IfdOut, BenchError> {
        read_ifd(
            self.reader,
            self.base,
            self.len,
            offset,
            self.endian,
            self.max_entries,
        )
    }

    fn raw_value(&mut self, entry: &Entry) -> Result<RawValue, BenchError> {
        let element = match type_size(entry.typ) {
            Some(size) => size,
            None => return Ok(RawValue::Bad),
        };
        if entry.count == 0 {
            return Ok(RawValue::Missing);
        }
        let total = match element.checked_mul(entry.count as u64) {
            Some(value) => value,
            None => return Ok(RawValue::Bad),
        };
        if total > self.max_tag {
            return Ok(RawValue::Limit);
        }
        if total <= 4 {
            return Ok(RawValue::Value(entry.field[..total as usize].to_vec()));
        }

        let offset = self.endian.u32(&entry.field) as u64;
        if offset
            .checked_add(total)
            .map_or(true, |end| end > self.len)
        {
            return Ok(RawValue::Bad);
        }
        let start = match self.base.checked_add(offset) {
            Some(value) => value,
            None => return Ok(RawValue::Bad),
        };
        match read_block(self.reader, start, total as usize) {
            Ok(bytes) => Ok(RawValue::Value(bytes)),
            Err(ReadErr::Limit) => Ok(RawValue::Limit),
            Err(ReadErr::Bad) => Ok(RawValue::Bad),
            Err(ReadErr::Io(error)) => Err(error),
        }
    }

    fn bytes(&mut self, entry: &Entry) -> Result<Option<Vec<u8>>, BenchError> {
        match self.raw_value(entry)? {
            RawValue::Value(bytes) => Ok(Some(bytes)),
            RawValue::Missing => Ok(None),
            RawValue::Limit => {
                self.limit_hit = true;
                self.field_error = true;
                Ok(None)
            }
            RawValue::Bad => {
                self.field_error = true;
                Ok(None)
            }
        }
    }

    fn ascii(&mut self, entry: &Entry) -> Result<Option<String>, BenchError> {
        if entry.typ != 2 {
            self.field_error = true;
            return Ok(None);
        }
        let bytes = match self.bytes(entry)? {
            Some(bytes) => bytes,
            None => return Ok(None),
        };
        let text = ascii_string(&bytes);
        if text.is_empty() {
            Ok(None)
        } else {
            Ok(Some(text))
        }
    }

    fn short(&mut self, entry: &Entry) -> Result<Option<u16>, BenchError> {
        if entry.typ != 3 {
            self.field_error = true;
            return Ok(None);
        }
        let bytes = match self.bytes(entry)? {
            Some(bytes) => bytes,
            None => return Ok(None),
        };
        if bytes.len() < 2 {
            self.field_error = true;
            return Ok(None);
        }
        Ok(Some(self.endian.u16(&bytes[0..2])))
    }

    fn uint(&mut self, entry: &Entry) -> Result<Option<u32>, BenchError> {
        match entry.typ {
            3 => Ok(self.short(entry)?.map(u32::from)),
            4 => {
                let bytes = match self.bytes(entry)? {
                    Some(bytes) => bytes,
                    None => return Ok(None),
                };
                if bytes.len() < 4 {
                    self.field_error = true;
                    return Ok(None);
                }
                Ok(Some(self.endian.u32(&bytes[0..4])))
            }
            _ => {
                self.field_error = true;
                Ok(None)
            }
        }
    }

    fn byte(&mut self, entry: &Entry) -> Result<Option<u8>, BenchError> {
        if entry.typ != 1 && entry.typ != 7 {
            self.field_error = true;
            return Ok(None);
        }
        let bytes = match self.bytes(entry)? {
            Some(bytes) => bytes,
            None => return Ok(None),
        };
        if bytes.is_empty() {
            self.field_error = true;
            return Ok(None);
        }
        Ok(Some(bytes[0]))
    }

    fn rational(&mut self, entry: &Entry) -> Result<Option<(i64, i64)>, BenchError> {
        if entry.typ != 5 && entry.typ != 10 {
            self.field_error = true;
            return Ok(None);
        }
        let bytes = match self.bytes(entry)? {
            Some(bytes) => bytes,
            None => return Ok(None),
        };
        if bytes.len() < 8 {
            self.field_error = true;
            return Ok(None);
        }
        let (numerator, denominator) = if entry.typ == 5 {
            (
                self.endian.u32(&bytes[0..4]) as i64,
                self.endian.u32(&bytes[4..8]) as i64,
            )
        } else {
            (
                self.endian.i32(&bytes[0..4]) as i64,
                self.endian.i32(&bytes[4..8]) as i64,
            )
        };
        if denominator == 0 {
            return Ok(None);
        }
        Ok(Some((numerator, denominator)))
    }

    fn rational_float(&mut self, entry: &Entry) -> Result<Option<f64>, BenchError> {
        let pair = self.rational(entry)?;
        match pair {
            Some((numerator, denominator)) => {
                let value = numerator as f64 / denominator as f64;
                if value.is_finite() {
                    Ok(Some(value))
                } else {
                    self.field_error = true;
                    Ok(None)
                }
            }
            None => Ok(None),
        }
    }

    fn rational_triple(&mut self, entry: &Entry) -> Result<Option<[f64; 3]>, BenchError> {
        if entry.typ != 5 || entry.count != 3 {
            self.field_error = true;
            return Ok(None);
        }
        let bytes = match self.bytes(entry)? {
            Some(bytes) => bytes,
            None => return Ok(None),
        };
        if bytes.len() < 24 {
            self.field_error = true;
            return Ok(None);
        }
        let mut values = [0.0f64; 3];
        for (index, slot) in values.iter_mut().enumerate() {
            let start = index * 8;
            let numerator = self.endian.u32(&bytes[start..start + 4]) as f64;
            let denominator = self.endian.u32(&bytes[start + 4..start + 8]) as f64;
            if denominator == 0.0 || !numerator.is_finite() || !denominator.is_finite() {
                self.field_error = true;
                return Ok(None);
            }
            *slot = numerator / denominator;
        }
        Ok(Some(values))
    }
}

fn type_size(typ: u16) -> Option<u64> {
    match typ {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 => Some(4),
        5 | 10 | 12 => Some(8),
        _ => None,
    }
}

fn read_ifd<R: Read + Seek>(
    reader: &mut BoundedReader<R>,
    base: u64,
    len: u64,
    offset: u64,
    endian: Endian,
    max_entries: usize,
) -> Result<IfdOut, BenchError> {
    if offset == 0 || offset.checked_add(2).map_or(true, |end| end > len) {
        return Ok(IfdOut::Bad);
    }
    let count_bytes = match read_block(reader, base + offset, 2) {
        Ok(bytes) => bytes,
        Err(ReadErr::Limit) => return Ok(IfdOut::Limit),
        Err(ReadErr::Bad) => return Ok(IfdOut::Bad),
        Err(ReadErr::Io(error)) => return Err(error),
    };
    let count = endian.u16(&count_bytes) as usize;
    if count == 0 {
        return Ok(IfdOut::Ifd(Ifd {
            entries: Vec::new(),
            truncated: false,
        }));
    }

    let cap = count.min(max_entries);
    let needed = (cap as u64).saturating_mul(12);
    let start = offset + 2;
    if start.checked_add(needed).map_or(true, |end| end > len) {
        return Ok(IfdOut::Bad);
    }
    let raw = match read_block(reader, base + start, needed as usize) {
        Ok(bytes) => bytes,
        Err(ReadErr::Limit) => return Ok(IfdOut::Limit),
        Err(ReadErr::Bad) => return Ok(IfdOut::Bad),
        Err(ReadErr::Io(error)) => return Err(error),
    };

    let mut entries = Vec::with_capacity(cap);
    for index in 0..cap {
        let slice = &raw[index * 12..index * 12 + 12];
        entries.push(Entry {
            tag: endian.u16(&slice[0..2]),
            typ: endian.u16(&slice[2..4]),
            count: endian.u32(&slice[4..8]),
            field: [slice[8], slice[9], slice[10], slice[11]],
        });
    }

    Ok(IfdOut::Ifd(Ifd {
        entries,
        truncated: count > cap,
    }))
}

fn absorb_ifd0<R: Read + Seek>(
    ctx: &mut Ctx<'_, R>,
    ifd: &Ifd,
    data: &mut ExifData,
    exif_ptr: &mut Option<u64>,
    gps_ptr: &mut Option<u64>,
    dim_x: &mut Option<u32>,
    dim_y: &mut Option<u32>,
) -> Result<(), BenchError> {
    if ifd.truncated {
        ctx.limit_hit = true;
        ctx.field_error = true;
    }
    for entry in &ifd.entries {
        match entry.tag {
            TAG_MAKE => set_string(&mut data.camera.make, ctx.ascii(entry)?),
            TAG_MODEL => set_string(&mut data.camera.model, ctx.ascii(entry)?),
            TAG_LENS_MODEL => set_string(&mut data.camera.lens, ctx.ascii(entry)?),
            TAG_SOFTWARE => set_string(&mut data.software, ctx.ascii(entry)?),
            TAG_ORIENTATION => {
                if data.orientation.is_none() {
                    if let Some(value) = ctx.short(entry)? {
                        if (1..=8).contains(&value) {
                            data.orientation = Some(value);
                        } else {
                            ctx.field_error = true;
                        }
                    }
                }
            }
            TAG_EXIF_IFD => {
                if exif_ptr.is_none() {
                    *exif_ptr = ctx.uint(entry)?.map(u64::from);
                }
            }
            TAG_GPS_IFD => {
                if gps_ptr.is_none() {
                    *gps_ptr = ctx.uint(entry)?.map(u64::from);
                }
            }
            TAG_PIXEL_X | TAG_PIXEL_Y => {
                let slot = if entry.tag == TAG_PIXEL_X {
                    &mut *dim_x
                } else {
                    &mut *dim_y
                };
                if slot.is_none() {
                    *slot = ctx.uint(entry)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn absorb_exif_ifd<R: Read + Seek>(
    ctx: &mut Ctx<'_, R>,
    ifd: &Ifd,
    data: &mut ExifData,
    dim_x: &mut Option<u32>,
    dim_y: &mut Option<u32>,
) -> Result<(), BenchError> {
    if ifd.truncated {
        ctx.limit_hit = true;
        ctx.field_error = true;
    }
    for entry in &ifd.entries {
        match entry.tag {
            TAG_MAKE => set_string(&mut data.camera.make, ctx.ascii(entry)?),
            TAG_MODEL => set_string(&mut data.camera.model, ctx.ascii(entry)?),
            TAG_LENS_MODEL => set_string(&mut data.camera.lens, ctx.ascii(entry)?),
            TAG_SOFTWARE => set_string(&mut data.software, ctx.ascii(entry)?),
            TAG_DATETIME_ORIGINAL => {
                if data.captured_at.is_none() {
                    if let Some(text) = ctx.ascii(entry)? {
                        match normalize_datetime(&text) {
                            Some(value) => data.captured_at = Some(value),
                            None => ctx.field_error = true,
                        }
                    }
                }
            }
            TAG_ORIENTATION => {
                if data.orientation.is_none() {
                    if let Some(value) = ctx.short(entry)? {
                        if (1..=8).contains(&value) {
                            data.orientation = Some(value);
                        } else {
                            ctx.field_error = true;
                        }
                    }
                }
            }
            TAG_EXPOSURE_TIME => {
                if data.exposure.time.is_none() {
                    if let Some(pair) = ctx.rational(entry)? {
                        match exposure_time(pair) {
                            Some(value) => data.exposure.time = Some(value),
                            None => ctx.field_error = true,
                        }
                    }
                }
            }
            TAG_F_NUMBER => {
                if data.exposure.f_number.is_none() {
                    match ctx.rational_float(entry)? {
                        Some(value) if value > 0.0 => data.exposure.f_number = Some(value),
                        Some(_) => ctx.field_error = true,
                        None => {}
                    }
                }
            }
            TAG_ISO => {
                if data.exposure.iso.is_none() {
                    data.exposure.iso = ctx.short(entry)?.map(u32::from);
                }
            }
            TAG_FOCAL_LENGTH => {
                if data.exposure.focal_length_mm.is_none() {
                    match ctx.rational_float(entry)? {
                        Some(value) if value > 0.0 => {
                            data.exposure.focal_length_mm = Some(value)
                        }
                        Some(_) => ctx.field_error = true,
                        None => {}
                    }
                }
            }
            TAG_COLOR_SPACE => {
                if data.color_space.is_none() {
                    if let Some(value) = ctx.short(entry)? {
                        match value {
                            1 => data.color_space = Some("sRGB".to_string()),
                            65535 => data.color_space = Some("uncalibrated".to_string()),
                            _ => ctx.field_error = true,
                        }
                    }
                }
            }
            TAG_PIXEL_X | TAG_PIXEL_Y => {
                let slot = if entry.tag == TAG_PIXEL_X {
                    &mut *dim_x
                } else {
                    &mut *dim_y
                };
                if slot.is_none() {
                    *slot = ctx.uint(entry)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn absorb_gps_ifd<R: Read + Seek>(
    ctx: &mut Ctx<'_, R>,
    ifd: &Ifd,
    raw: &mut GpsRaw,
) -> Result<(), BenchError> {
    if ifd.truncated {
        ctx.limit_hit = true;
        ctx.field_error = true;
    }
    for entry in &ifd.entries {
        match entry.tag {
            1 => {
                raw.any_tag = true;
                if raw.lat_ref.is_none() {
                    raw.lat_ref = ctx.ascii(entry)?.and_then(|text| text.bytes().next());
                }
            }
            2 => {
                raw.any_tag = true;
                if raw.lat.is_none() {
                    raw.lat = ctx.rational_triple(entry)?;
                }
            }
            3 => {
                raw.any_tag = true;
                if raw.lon_ref.is_none() {
                    raw.lon_ref = ctx.ascii(entry)?.and_then(|text| text.bytes().next());
                }
            }
            4 => {
                raw.any_tag = true;
                if raw.lon.is_none() {
                    raw.lon = ctx.rational_triple(entry)?;
                }
            }
            5 => {
                raw.any_tag = true;
                if raw.alt_ref.is_none() {
                    raw.alt_ref = ctx.byte(entry)?;
                }
            }
            6 => {
                raw.any_tag = true;
                if raw.alt.is_none() {
                    raw.alt = ctx.rational_float(entry)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn set_string(slot: &mut Option<String>, value: Option<String>) {
    if slot.is_none() {
        *slot = value;
    }
}

fn ascii_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim_end().to_string()
}

fn exposure_time((numerator, denominator): (i64, i64)) -> Option<String> {
    if numerator <= 0 || denominator <= 0 {
        return None;
    }
    let divisor = gcd(numerator as u64, denominator as u64);
    let reduced_numerator = numerator as u64 / divisor;
    let reduced_denominator = denominator as u64 / divisor;
    if reduced_denominator == 1 {
        Some(reduced_numerator.to_string())
    } else {
        Some(format!("{reduced_numerator}/{reduced_denominator}"))
    }
}

fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

fn normalize_datetime(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    if bytes.len() != 19 {
        return None;
    }
    if bytes[4] != b':'
        || bytes[7] != b':'
        || bytes[10] != b' '
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year = number(&bytes[0..4])?;
    let month = number(&bytes[5..7])?;
    let day = number(&bytes[8..10])?;
    let hour = number(&bytes[11..13])?;
    let minute = number(&bytes[14..16])?;
    let second = number(&bytes[17..19])?;

    if !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}"
    ))
}

fn number(bytes: &[u8]) -> Option<u32> {
    let mut value = 0u32;
    for &byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (byte - b'0') as u32;
    }
    Some(value)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Limits;

    #[derive(Clone)]
    struct TestEntry {
        tag: u16,
        typ: u16,
        data: Vec<u8>,
    }

    fn ascii(tag: u16, text: &str) -> TestEntry {
        let mut data = text.as_bytes().to_vec();
        data.push(0);
        TestEntry { tag, typ: 2, data }
    }

    fn short(tag: u16, value: u16) -> TestEntry {
        TestEntry {
            tag,
            typ: 3,
            data: value.to_le_bytes().to_vec(),
        }
    }

    fn long(tag: u16, value: u32) -> TestEntry {
        TestEntry {
            tag,
            typ: 4,
            data: value.to_le_bytes().to_vec(),
        }
    }

    fn rational(tag: u16, numerator: u32, denominator: u32) -> TestEntry {
        let mut data = numerator.to_le_bytes().to_vec();
        data.extend_from_slice(&denominator.to_le_bytes());
        TestEntry { tag, typ: 5, data }
    }

    fn triple(tag: u16, value: [(u32, u32); 3]) -> TestEntry {
        let mut data = Vec::new();
        for (numerator, denominator) in value {
            data.extend_from_slice(&numerator.to_le_bytes());
            data.extend_from_slice(&denominator.to_le_bytes());
        }
        TestEntry { tag, typ: 5, data }
    }

    fn type_len(typ: u16) -> usize {
        match typ {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => 1,
        }
    }

    fn write_ifd(out: &mut Vec<u8>, entries: &[TestEntry], data: &mut Vec<u8>, data_start: usize) {
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for entry in entries {
            let unit = type_len(entry.typ);
            let count = (entry.data.len() / unit) as u32;
            out.extend_from_slice(&entry.tag.to_le_bytes());
            out.extend_from_slice(&entry.typ.to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
            if entry.data.len() <= 4 {
                let mut field = [0u8; 4];
                field[..entry.data.len()].copy_from_slice(&entry.data);
                out.extend_from_slice(&field);
            } else {
                let offset = (data_start + data.len()) as u32;
                out.extend_from_slice(&offset.to_le_bytes());
                data.extend_from_slice(&entry.data);
            }
        }
        out.extend_from_slice(&0u32.to_le_bytes());
    }

    fn build_tiff(
        ifd0: Vec<TestEntry>,
        exif: Option<Vec<TestEntry>>,
        gps: Option<Vec<TestEntry>>,
    ) -> Vec<u8> {
        let has_exif = exif.is_some();
        let has_gps = gps.is_some();
        let pointer_count = has_exif as usize + has_gps as usize;
        let ifd0_count = ifd0.len() + pointer_count;
        let ifd0_size = 2 + 12 * ifd0_count + 4;
        let exif_size = exif
            .as_ref()
            .map(|entries| 2 + 12 * entries.len() + 4)
            .unwrap_or(0);
        let gps_size = gps
            .as_ref()
            .map(|entries| 2 + 12 * entries.len() + 4)
            .unwrap_or(0);
        let exif_offset = 8 + ifd0_size;
        let gps_offset = exif_offset + exif_size;
        let data_start = 8 + ifd0_size + exif_size + gps_size;

        let mut entries0 = ifd0;
        if has_exif {
            entries0.push(long(TAG_EXIF_IFD, exif_offset as u32));
        }
        if has_gps {
            entries0.push(long(TAG_GPS_IFD, gps_offset as u32));
        }

        let mut out = Vec::new();
        out.extend_from_slice(b"II*\0");
        out.extend_from_slice(&8u32.to_le_bytes());
        let mut data = Vec::new();
        write_ifd(&mut out, &entries0, &mut data, data_start);
        if let Some(entries) = &exif {
            write_ifd(&mut out, entries, &mut data, data_start);
        }
        if let Some(entries) = &gps {
            write_ifd(&mut out, entries, &mut data, data_start);
        }
        assert_eq!(out.len(), data_start);
        out.extend_from_slice(&data);
        out
    }

    fn parse_bytes(bytes: Vec<u8>) -> ExifParseResult {
        let mut reader =
            BoundedReader::from_bytes(bytes, Limits::default()).expect("reader");
        let len = reader.len();
        parse(&mut reader, 0, len).expect("exif")
    }

    #[test]
    fn reads_common_fields_and_gps() {
        let ifd0 = vec![
            ascii(TAG_MAKE, "Canon"),
            ascii(TAG_MODEL, "EOS R6"),
            ascii(TAG_SOFTWARE, "Firmware 1.0"),
            short(TAG_ORIENTATION, 6),
        ];
        let exif = vec![
            ascii(TAG_DATETIME_ORIGINAL, "2026:01:02 03:04:05"),
            rational(TAG_EXPOSURE_TIME, 1, 125),
            rational(TAG_F_NUMBER, 28, 10),
            short(TAG_ISO, 100),
            rational(TAG_FOCAL_LENGTH, 35, 1),
            short(TAG_COLOR_SPACE, 1),
            long(TAG_PIXEL_X, 4032),
            long(TAG_PIXEL_Y, 3024),
            ascii(TAG_LENS_MODEL, "RF24-70mm F2.8 L IS USM"),
        ];
        let gps = vec![
            ascii(1, "N"),
            triple(2, [(31, 1), (13, 1), (4944, 100)]),
            ascii(3, "E"),
            triple(4, [(121, 1), (28, 1), (2532, 100)]),
            TestEntry {
                tag: 5,
                typ: 1,
                data: vec![0],
            },
            rational(6, 123, 10),
        ];

        let result = parse_bytes(build_tiff(ifd0, Some(exif), Some(gps)));
        assert_eq!(result.state, SegmentState::Parsed, "{result:?}");
        assert!(!result.parse_failed);
        assert_eq!(result.data.camera.make.as_deref(), Some("Canon"));
        assert_eq!(result.data.camera.model.as_deref(), Some("EOS R6"));
        assert_eq!(result.data.camera.lens.as_deref(), Some("RF24-70mm F2.8 L IS USM"));
        assert_eq!(result.data.captured_at.as_deref(), Some("2026-01-02T03:04:05"));
        assert_eq!(result.data.orientation, Some(6));
        assert_eq!(result.data.exposure.time.as_deref(), Some("1/125"));
        assert_eq!(result.data.exposure.iso, Some(100));
        assert_eq!(result.data.exposure.f_number, Some(2.8));
        assert_eq!(result.data.exposure.focal_length_mm, Some(35.0));
        assert_eq!(result.data.pixel_dimensions, Some((4032, 3024)));
        assert_eq!(result.data.color_space.as_deref(), Some("sRGB"));
        assert_eq!(result.gps.state, SegmentState::Parsed);
        let latitude = result.gps.latitude.expect("lat");
        assert!((latitude - 31.2304).abs() < 1e-6);
        assert_eq!(result.gps.altitude_m, Some(12.3));
    }

    #[test]
    fn orf_and_rw2_magic_words_are_accepted() {
        let base = build_tiff(vec![ascii(TAG_MAKE, "Olympus")], None, None);
        for magic in [b"RO", b"U\0"] {
            let mut bytes = base.clone();
            bytes[2..4].copy_from_slice(magic);
            let result = parse_bytes(bytes);
            assert_eq!(result.state, SegmentState::Parsed, "{result:?}");
            assert_eq!(result.data.camera.make.as_deref(), Some("Olympus"));
        }
    }

    #[test]
    fn missing_make_is_omitted() {
        let result = parse_bytes(build_tiff(vec![short(TAG_ORIENTATION, 1)], None, None));
        assert_eq!(result.state, SegmentState::Parsed);
        assert!(result.data.camera.make.is_none());
        assert_eq!(result.data.orientation, Some(1));
        assert_eq!(result.gps.state, SegmentState::Absent);
    }

    #[test]
    fn bad_header_is_corrupt() {
        let result = parse_bytes(b"not a tiff at all".to_vec());
        assert_eq!(result.state, SegmentState::Corrupt);
        assert!(result.parse_failed);
    }

    #[test]
    fn truncated_ifd_is_corrupt() {
        let mut bytes = b"II*\0".to_vec();
        bytes.extend_from_slice(&8u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        let result = parse_bytes(bytes);
        assert_eq!(result.state, SegmentState::Corrupt);
    }

    #[test]
    fn self_referencing_exif_pointer_is_partial() {
        let mut bytes = b"II*\0".to_vec();
        bytes.extend_from_slice(&8u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&TAG_EXIF_IFD.to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&8u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());

        let result = parse_bytes(bytes);
        assert_eq!(result.state, SegmentState::Partial);
        assert!(result.parse_failed);
    }

    #[test]
    fn entry_limit_is_partial() {
        let bytes = build_tiff(
            vec![ascii(TAG_MAKE, "A"), ascii(TAG_MODEL, "B")],
            None,
            None,
        );
        let limits = Limits {
            max_ifd_entries: 1,
            ..Limits::default()
        };
        let mut reader = BoundedReader::from_bytes(bytes, limits).expect("reader");
        let len = reader.len();
        let result = parse(&mut reader, 0, len).expect("exif");
        assert_eq!(result.state, SegmentState::Partial);
        assert!(result.limit_hit);
    }

    #[test]
    fn wrong_type_is_partial_and_dropped() {
        let bytes = build_tiff(vec![long(TAG_MAKE, 1234)], None, None);
        let result = parse_bytes(bytes);
        assert_eq!(result.state, SegmentState::Partial);
        assert!(result.data.camera.make.is_none());
    }

    #[test]
    fn zero_denominator_omits_exposure_without_error() {
        let exif = vec![rational(TAG_EXPOSURE_TIME, 1, 0)];
        let result = parse_bytes(build_tiff(Vec::new(), Some(exif), None));
        assert_eq!(result.state, SegmentState::Parsed);
        assert!(result.data.exposure.time.is_none());
    }

    #[test]
    fn exposure_time_is_reduced() {
        assert_eq!(exposure_time((250, 1000)).as_deref(), Some("1/4"));
        assert_eq!(exposure_time((2, 1)).as_deref(), Some("2"));
    }

    #[test]
    fn invalid_datetime_is_partial() {
        let exif = vec![ascii(TAG_DATETIME_ORIGINAL, "2026:13:01 00:00:00")];
        let result = parse_bytes(build_tiff(Vec::new(), Some(exif), None));
        assert_eq!(result.state, SegmentState::Partial);
        assert!(result.data.captured_at.is_none());
    }

    #[test]
    fn big_endian_header_is_read() {
        let mut bytes = b"MM\0*".to_vec();
        bytes.extend_from_slice(&8u32.to_be_bytes());
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.extend_from_slice(&TAG_MAKE.to_be_bytes());
        bytes.extend_from_slice(&2u16.to_be_bytes());
        bytes.extend_from_slice(&3u32.to_be_bytes());
        bytes.extend_from_slice(b"AB\0\0");
        bytes.extend_from_slice(&0u32.to_be_bytes());

        let result = parse_bytes(bytes);
        assert_eq!(result.state, SegmentState::Parsed);
        assert_eq!(result.data.camera.make.as_deref(), Some("AB"));
    }

    #[test]
    fn gps_pointer_out_of_range_keeps_exif_and_marks_gps_corrupt() {
        let mut bytes = b"II*\0".to_vec();
        bytes.extend_from_slice(&8u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&TAG_GPS_IFD.to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&9999u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());

        let result = parse_bytes(bytes);
        assert_eq!(result.state, SegmentState::Parsed);
        assert_eq!(result.gps.state, SegmentState::Corrupt);
    }

    #[test]
    fn datetime_normalization_checks_ranges() {
        assert_eq!(
            normalize_datetime("2024:02:29 23:59:59").as_deref(),
            Some("2024-02-29T23:59:59")
        );
        assert_eq!(normalize_datetime("2023:02:29 00:00:00"), None);
        assert_eq!(normalize_datetime("2026-01-02 03:04:05"), None);
        assert_eq!(normalize_datetime("2026:01:02 24:00:00"), None);
    }
}
