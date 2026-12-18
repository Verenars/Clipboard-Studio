//! Gregorian search boundaries in the current macOS time zone.
//! History supplies normalized date tokens, never an AppKit object.
use objc2_foundation::{
    NSCalendar, NSCalendarOptions, NSCalendarUnit, NSDate, NSDateComponents, NSTimeZone, ns_string,
};
use std::ops::Range;

#[cfg(test)]
const DAY: u64 = 86_400;

/// Resolve a folded relative date or an ISO date to a half-open Unix interval.
pub fn day(value: &str, now: u64) -> Option<Range<u64>> {
    day_in_zone(value, now, &NSTimeZone::localTimeZone())
}

/// Require YYYY-MM-DD. Foundation validates the actual calendar date.
fn iso_date(value: &str) -> Option<(isize, isize, isize)> {
    let mut parts = value.split('-');
    let mut component = |width| {
        let part = parts.next()?;
        if part.len() != width || !part.as_bytes().iter().all(u8::is_ascii_digit) {
            return None;
        }
        part.parse::<isize>().ok()
    };
    let year = component(4)?;
    let month = component(2)?;
    let day = component(2)?;
    if year < 1970
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || parts.next().is_some()
    {
        return None;
    }
    Some((year, month, day))
}

/// Resolve civil boundaries once per date term. A local day can be 23 or 25 hours.
fn day_in_zone(value: &str, now: u64, zone: &NSTimeZone) -> Option<Range<u64>> {
    let calendar = NSCalendar::calendarWithIdentifier(ns_string!("gregorian"))?;
    calendar.setTimeZone(zone);
    let date = match value {
        "bugun" | "today" => NSDate::dateWithTimeIntervalSince1970(now as f64),
        "dun" | "yesterday" => {
            let now = NSDate::dateWithTimeIntervalSince1970(now as f64);
            calendar
                .startOfDayForDate(&now)
                .dateByAddingTimeInterval(-1.)
        }
        _ => {
            let (year, month, day) = iso_date(value)?;
            let parts = NSDateComponents::new();
            parts.setYear(year);
            parts.setMonth(month);
            parts.setDay(day);
            // Midnight itself may be skipped when the clock advances.
            parts.setHour(12);
            if !parts.isValidDateInCalendar(&calendar) {
                return None;
            }
            calendar.dateFromComponents(&parts)?
        }
    };
    let start = calendar.startOfDayForDate(&date);
    let next = calendar.dateByAddingUnit_value_toDate_options(
        NSCalendarUnit::Day,
        1,
        &start,
        NSCalendarOptions::empty(),
    )?;
    let end = calendar.startOfDayForDate(&next).timeIntervalSince1970() as u64;
    let start = start.timeIntervalSince1970() as u64;
    (start < end).then_some(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates_reject_invalid_days_and_roll_over_leap_centuries() -> Result<(), &'static str> {
        let zone = NSTimeZone::timeZoneWithName(ns_string!("UTC")).ok_or("UTC")?;
        let day = |date| day_in_zone(date, 0, &zone);
        assert_eq!(day("1970-01-01"), Some(0..DAY));
        assert_eq!(day("2000-02-29"), Some(11_016 * DAY..11_017 * DAY));
        for date in [
            "2100-02-29",
            "2001-02-29",
            "2024-12-00",
            "2024-13-01",
            "2024-04-31",
            "2024-04-01-",
        ] {
            assert_eq!(day(date), None, "{date}");
        }
        Ok(())
    }

    #[test]
    fn local_midnight_can_fall_on_the_previous_utc_date() -> Result<(), &'static str> {
        let zone = NSTimeZone::timeZoneWithName(ns_string!("Europe/Istanbul")).ok_or("Istanbul")?;
        let midnight = 1_704_067_200 - 3 * 3600;
        let day = Some(midnight..midnight + DAY);
        assert_eq!(day_in_zone("2024-01-01", 0, &zone), day);
        assert_eq!(day_in_zone("bugun", midnight, &zone), day);
        assert_eq!(day_in_zone("yesterday", midnight + DAY, &zone), day);
        Ok(())
    }

    #[test]
    fn date_ranges_follow_both_daylight_saving_changes() -> Result<(), &'static str> {
        let zone =
            NSTimeZone::timeZoneWithName(ns_string!("America/New_York")).ok_or("New York")?;
        for (date, hours) in [("2024-03-10", 23), ("2024-11-03", 25)] {
            let range = day_in_zone(date, 0, &zone).ok_or("day")?;
            assert_eq!(range.end - range.start, hours * 3600);
            assert_eq!(
                day_in_zone("today", range.end - 1, &zone),
                Some(range.clone())
            );
            assert_eq!(day_in_zone("dun", range.end, &zone), Some(range));
        }
        Ok(())
    }
}
