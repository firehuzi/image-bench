//! ISO 8601 UTC formatting for `mtime` (SPEC §9.5). Second precision, no
//! external date crate.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn iso8601_utc(time: SystemTime) -> Option<String> {
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs() as i64,
        Err(error) => {
            let magnitude = error.duration().as_secs() as i64;
            // Sub-second times before the epoch still belong to the previous
            // second boundary; keep it simple and truncate toward the past.
            if error.duration().subsec_nanos() > 0 {
                -magnitude - 1
            } else {
                -magnitude
            }
        }
    };

    let days = seconds.div_euclid(86_400);
    let second_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days)?;
    let hour = second_of_day / 3_600;
    let minute = (second_of_day % 3_600) / 60;
    let second = second_of_day % 60;

    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

/// Howard Hinnant's `civil_from_days`, with Euclidean division so dates before
/// 1970 are handled too.
fn civil_from_days(days: i64) -> Option<(i64, u32, u32)> {
    let z = days.checked_add(719_468)?;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year =
        day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    Some((year, month as u32, day as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn epoch_formats() {
        assert_eq!(
            iso8601_utc(UNIX_EPOCH).as_deref(),
            Some("1970-01-01T00:00:00Z")
        );
    }

    #[test]
    fn known_instant_formats() {
        let time = UNIX_EPOCH + Duration::from_secs(1_767_225_600);
        assert_eq!(iso8601_utc(time).as_deref(), Some("2026-01-01T00:00:00Z"));
    }

    #[test]
    fn leap_day_formats() {
        let time = UNIX_EPOCH + Duration::from_secs(1_709_164_800);
        assert_eq!(iso8601_utc(time).as_deref(), Some("2024-02-29T00:00:00Z"));
    }

    #[test]
    fn before_epoch_formats() {
        let time = UNIX_EPOCH - Duration::from_secs(86_400);
        assert_eq!(iso8601_utc(time).as_deref(), Some("1969-12-31T00:00:00Z"));
    }
}
