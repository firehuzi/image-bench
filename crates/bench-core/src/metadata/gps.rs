//! GPS IFD decoding: decimal degrees, hemisphere signs, and altitude.
//!
//! No reverse geocoding. Values are raw; redaction belongs to the CLI.

use super::SegmentState;

/// Raw GPS tags, already read from the IFD. Values are kept as decoded numbers
/// so this module never touches the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GpsRaw {
    /// `N` / `S`.
    pub lat_ref: Option<u8>,
    /// Degrees, minutes, seconds.
    pub lat: Option<[f64; 3]>,
    /// `E` / `W`.
    pub lon_ref: Option<u8>,
    pub lon: Option<[f64; 3]>,
    /// 0 = above sea level, 1 = below.
    pub alt_ref: Option<u8>,
    pub alt: Option<f64>,
    /// True when at least one GPS tag was seen.
    pub any_tag: bool,
    /// A recognized tag had an unusable type or value.
    pub type_error: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GpsParseResult {
    pub state: SegmentState,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub altitude_m: Option<f64>,
    pub limit_hit: bool,
    pub parse_failed: bool,
}

/// Convert raw GPS tags into decimal degrees.
///
/// `parsed` requires both coordinates and both hemisphere references. A missing
/// reference means the sign cannot be determined, so the segment is `corrupt`
/// rather than guessed.
pub fn decode(raw: &GpsRaw) -> GpsParseResult {
    if !raw.any_tag {
        return GpsParseResult::default();
    }
    if raw.type_error {
        return corrupt(false);
    }

    let (lat_ref, lat) = match (raw.lat_ref, raw.lat) {
        (Some(reference), Some(value)) => (reference, value),
        _ => return corrupt(false),
    };
    let (lon_ref, lon) = match (raw.lon_ref, raw.lon) {
        (Some(reference), Some(value)) => (reference, value),
        _ => return corrupt(false),
    };

    let latitude = match (degrees(lat), sign(lat_ref, b'N', b'S')) {
        (Some(value), Some(negative)) => {
            let value = if negative { -value } else { value };
            if (-90.0..=90.0).contains(&value) {
                Some(value)
            } else {
                None
            }
        }
        _ => None,
    };
    let longitude = match (degrees(lon), sign(lon_ref, b'E', b'W')) {
        (Some(value), Some(negative)) => {
            let value = if negative { -value } else { value };
            if (-180.0..=180.0).contains(&value) {
                Some(value)
            } else {
                None
            }
        }
        _ => None,
    };

    let (latitude, longitude) = match (latitude, longitude) {
        (Some(latitude), Some(longitude)) => (latitude, longitude),
        _ => return corrupt(false),
    };

    let altitude_m = raw.alt.map(|value| {
        if raw.alt_ref == Some(1) {
            -value
        } else {
            value
        }
    });

    GpsParseResult {
        state: SegmentState::Parsed,
        latitude: Some(latitude),
        longitude: Some(longitude),
        altitude_m,
        limit_hit: false,
        parse_failed: false,
    }
}

fn corrupt(limit_hit: bool) -> GpsParseResult {
    GpsParseResult {
        state: SegmentState::Corrupt,
        parse_failed: true,
        limit_hit,
        ..GpsParseResult::default()
    }
}

fn sign(reference: u8, positive: u8, negative: u8) -> Option<bool> {
    if reference.eq_ignore_ascii_case(&positive) {
        Some(false)
    } else if reference.eq_ignore_ascii_case(&negative) {
        Some(true)
    } else {
        None
    }
}

fn degrees(value: [f64; 3]) -> Option<f64> {
    let (deg, min, sec) = (value[0], value[1], value[2]);
    if !deg.is_finite() || !min.is_finite() || !sec.is_finite() {
        return None;
    }
    if deg < 0.0 || !(0.0..60.0).contains(&min) || !(0.0..60.0).contains(&sec) {
        return None;
    }
    Some(deg + min / 60.0 + sec / 3600.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(lat_ref: u8, lat: [f64; 3], lon_ref: u8, lon: [f64; 3]) -> GpsRaw {
        GpsRaw {
            lat_ref: Some(lat_ref),
            lat: Some(lat),
            lon_ref: Some(lon_ref),
            lon: Some(lon),
            any_tag: true,
            ..GpsRaw::default()
        }
    }

    #[test]
    fn north_east_is_positive() {
        let result = decode(&raw(b'N', [31.0, 13.0, 49.44], b'E', [121.0, 28.0, 25.32]));
        assert_eq!(result.state, SegmentState::Parsed);
        let latitude = result.latitude.expect("latitude");
        let longitude = result.longitude.expect("longitude");
        assert!((latitude - 31.2304).abs() < 1e-6);
        assert!((longitude - 121.4737).abs() < 1e-6);
    }

    #[test]
    fn south_west_is_negative() {
        let result = decode(&raw(b'S', [33.0, 51.0, 0.0], b'W', [70.0, 39.0, 0.0]));
        assert_eq!(result.latitude, Some(-33.85));
        assert_eq!(result.longitude, Some(-70.65));
    }

    #[test]
    fn altitude_below_sea_level_is_negative() {
        let mut value = raw(b'N', [0.0, 0.0, 0.0], b'E', [0.0, 0.0, 0.0]);
        value.alt = Some(12.5);
        value.alt_ref = Some(1);
        assert_eq!(decode(&value).altitude_m, Some(-12.5));
    }

    #[test]
    fn missing_reference_is_corrupt_not_guessed() {
        let mut value = raw(b'N', [10.0, 0.0, 0.0], b'E', [20.0, 0.0, 0.0]);
        value.lat_ref = None;
        let result = decode(&value);
        assert_eq!(result.state, SegmentState::Corrupt);
        assert!(result.latitude.is_none());
    }

    #[test]
    fn out_of_range_minutes_are_corrupt() {
        let result = decode(&raw(b'N', [10.0, 60.0, 0.0], b'E', [20.0, 0.0, 0.0]));
        assert_eq!(result.state, SegmentState::Corrupt);
    }

    #[test]
    fn empty_gps_is_absent() {
        assert_eq!(decode(&GpsRaw::default()).state, SegmentState::Absent);
    }
}
