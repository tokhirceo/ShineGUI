//! Calendar dates and timestamps without external crates (UTC).

use std::time::{SystemTime, UNIX_EPOCH};

/// A proleptic Gregorian calendar date.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// How dates are shown to the user. Storage is always ISO.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DateFormat {
    #[default]
    Iso,
    DayMonthYear,
    MonthDayYear,
}

/// How times of day are shown to the user.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TimeFormat {
    #[default]
    H24,
    H12,
}

impl DateFormat {
    pub const ALL: [DateFormat; 3] = [Self::Iso, Self::DayMonthYear, Self::MonthDayYear];

    pub fn key(self) -> &'static str {
        match self {
            Self::Iso => "iso",
            Self::DayMonthYear => "dmy",
            Self::MonthDayYear => "mdy",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|format| format.key() == key)
            .unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Iso => "2025-03-31",
            Self::DayMonthYear => "31.03.2025",
            Self::MonthDayYear => "03/31/2025",
        }
    }
}

impl TimeFormat {
    pub fn key(self) -> &'static str {
        match self {
            Self::H24 => "24h",
            Self::H12 => "12h",
        }
    }

    pub fn from_key(key: &str) -> Self {
        if key == "12h" { Self::H12 } else { Self::H24 }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::H24 => "24-hour (14:30)",
            Self::H12 => "12-hour (2:30 PM)",
        }
    }
}

pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const WEEKDAY_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        _ => 28,
    }
}

impl Date {
    /// Returns `None` for a date that does not exist.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month))
            .then_some(Self { year, month, day })
    }

    /// Parses strictly `YYYY-MM-DD`.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let digits = |range: std::ops::Range<usize>| -> Option<u32> {
            let part = text.get(range)?;
            part.bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| part.parse().ok())?
        };
        Self::new(
            i32::try_from(digits(0..4)?).ok()?,
            digits(5..7)?,
            digits(8..10)?,
        )
    }

    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Days since 1970-01-01.
    pub fn to_days(self) -> i64 {
        // Howard Hinnant's days_from_civil.
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let month = i64::from(self.month);
        let day_of_year =
            (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let day_of_era = z.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_part = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * month_part + 2) / 5 + 1) as u32;
        let month = if month_part < 10 {
            month_part + 3
        } else {
            month_part - 9
        } as u32;
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Self {
            year: year as i32,
            month,
            day,
        }
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_days(self.to_days() + days)
    }

    /// Adds calendar months, clamping the day (31 Jan + 1 month = 28/29 Feb).
    pub fn add_months(self, months: i32) -> Self {
        let index = self.year * 12 + self.month as i32 - 1 + months;
        let (year, month) = (index.div_euclid(12), index.rem_euclid(12) as u32 + 1);
        Self {
            year,
            month,
            day: self.day.min(days_in_month(year, month)),
        }
    }

    pub fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    /// 0 = Monday … 6 = Sunday.
    pub fn weekday(self) -> u32 {
        (self.to_days() + 3).rem_euclid(7) as u32
    }

    pub fn start_of_week(self) -> Self {
        self.add_days(-i64::from(self.weekday()))
    }

    pub fn today() -> Self {
        Self::from_days(unix_seconds().div_euclid(86_400))
    }

    pub fn format(self, format: DateFormat) -> String {
        match format {
            DateFormat::Iso => self.to_iso(),
            DateFormat::DayMonthYear => {
                format!("{:02}.{:02}.{:04}", self.day, self.month, self.year)
            }
            DateFormat::MonthDayYear => {
                format!("{:02}/{:02}/{:04}", self.month, self.day, self.year)
            }
        }
    }

    pub fn month_title(self) -> String {
        format!("{} {}", MONTH_NAMES[self.month as usize - 1], self.year)
    }
}

/// Formats an ISO date string for display; falls back to the input when it is not a date.
pub fn display_date(iso: &str, format: DateFormat) -> String {
    let head = iso.get(..iso.len().min(10)).unwrap_or(iso);
    Date::parse(head).map_or_else(|| iso.to_owned(), |date| date.format(format))
}

/// Formats the time part of a `YYYY-MM-DD HH:MM:SS` timestamp.
pub fn display_time(timestamp: &str, format: TimeFormat) -> String {
    let Some(time) = timestamp.get(11..16) else {
        return String::new();
    };
    let (Some(hour), Some(minute)) = (time.get(0..2), time.get(3..5)) else {
        return time.to_owned();
    };
    match (format, hour.parse::<u32>()) {
        (TimeFormat::H12, Ok(hour)) => {
            let suffix = if hour >= 12 { "PM" } else { "AM" };
            format!(
                "{}:{minute} {suffix}",
                if hour % 12 == 0 { 12 } else { hour % 12 }
            )
        }
        _ => time.to_owned(),
    }
}

fn unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

/// The current UTC time as `YYYY-MM-DD HH:MM:SS`.
pub fn now_timestamp() -> String {
    let seconds = unix_seconds();
    let (date, rest) = (
        Date::from_days(seconds.div_euclid(86_400)),
        seconds.rem_euclid(86_400),
    );
    format!(
        "{} {:02}:{:02}:{:02}",
        date.to_iso(),
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_real_iso_dates() {
        assert_eq!(Date::parse("2024-02-29"), Date::new(2024, 2, 29));
        for bad in [
            "2023-02-29",
            "2024-13-01",
            "2024-1-01",
            "24-01-01",
            "2024/01/01",
            "",
            "2024-01-0x",
        ] {
            assert_eq!(Date::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn day_arithmetic_round_trips_and_knows_weekdays() {
        let date = Date::new(2025, 3, 31).unwrap();
        assert_eq!(Date::from_days(date.to_days()), date);
        assert_eq!(Date::new(1970, 1, 1).unwrap().to_days(), 0);
        assert_eq!(date.weekday(), 0, "2025-03-31 is a Monday");
        assert_eq!(date.add_days(1), Date::new(2025, 4, 1).unwrap());
        assert_eq!(date.add_days(-31), Date::new(2025, 2, 28).unwrap());
        assert_eq!(Date::new(2025, 4, 2).unwrap().start_of_week(), date);
        for days in [-800_000, -1, 0, 1, 19_000, 800_000] {
            assert_eq!(Date::from_days(days).to_days(), days);
        }
    }

    #[test]
    fn months_clamp_and_cross_years() {
        let jan31 = Date::new(2024, 1, 31).unwrap();
        assert_eq!(jan31.add_months(1), Date::new(2024, 2, 29).unwrap());
        assert_eq!(jan31.add_months(-2), Date::new(2023, 11, 30).unwrap());
        assert_eq!(jan31.add_months(12), Date::new(2025, 1, 31).unwrap());
    }

    #[test]
    fn display_formats() {
        let date = Date::new(2025, 3, 7).unwrap();
        assert_eq!(date.format(DateFormat::DayMonthYear), "07.03.2025");
        assert_eq!(date.format(DateFormat::MonthDayYear), "03/07/2025");
        assert_eq!(
            display_date("2025-03-07 10:00:00", DateFormat::Iso),
            "2025-03-07"
        );
        assert_eq!(
            display_time("2025-03-07 14:05:09", TimeFormat::H12),
            "2:05 PM"
        );
        assert_eq!(
            display_time("2025-03-07 00:05:09", TimeFormat::H12),
            "12:05 AM"
        );
        assert_eq!(
            display_time("2025-03-07 14:05:09", TimeFormat::H24),
            "14:05"
        );
    }
}
