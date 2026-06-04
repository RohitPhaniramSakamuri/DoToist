//! Recurrence rules: parse a stored rule string and compute the next due date.
//! Rules are stored verbatim on `tasks.recurrence` (e.g. "every mon").

use chrono::{Datelike, Duration, NaiveDate, Weekday};

use crate::dates::{add_months, next_weekday, parse_weekday};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recurrence {
    /// Every day.
    Daily,
    /// Monday–Friday.
    Weekdays,
    /// Every N days (N >= 1).
    EveryNDays(u32),
    /// Weekly, anchored to a specific weekday.
    Weekly(Weekday),
    /// Every 7 days from the current date (no fixed weekday).
    EveryWeek,
    /// Monthly, same day-of-month (clamped).
    Monthly,
}

impl Recurrence {
    /// Parse rules like "every day", "every weekday", "every 3 days",
    /// "every mon", "every week", "every month". Case-insensitive.
    pub fn parse(input: &str) -> Option<Self> {
        let s = input.trim().to_lowercase();
        let s = s.strip_prefix("every").map(str::trim).unwrap_or(s.as_str());
        match s {
            "day" | "" => return Some(Recurrence::Daily),
            "weekday" | "weekdays" => return Some(Recurrence::Weekdays),
            "week" | "7 days" => return Some(Recurrence::EveryWeek),
            "month" => return Some(Recurrence::Monthly),
            _ => {}
        }
        if let Some(wd) = parse_weekday(s) {
            return Some(Recurrence::Weekly(wd));
        }
        // "N days"
        let tokens: Vec<&str> = s.split_whitespace().collect();
        if tokens.len() == 2
            && (tokens[1] == "days" || tokens[1] == "day")
            && let Ok(n) = tokens[0].parse::<u32>()
            && n >= 1
        {
            return Some(Recurrence::EveryNDays(n));
        }
        None
    }

    /// Canonical rule string (what we store in the DB).
    pub fn canonical(self) -> String {
        match self {
            Recurrence::Daily => "every day".into(),
            Recurrence::Weekdays => "every weekday".into(),
            Recurrence::EveryNDays(n) => format!("every {n} days"),
            Recurrence::EveryWeek => "every week".into(),
            Recurrence::Monthly => "every month".into(),
            Recurrence::Weekly(wd) => format!("every {}", weekday_abbr(wd)),
        }
    }

    /// Compute the next due date strictly after `from`.
    pub fn next(self, from: NaiveDate) -> NaiveDate {
        match self {
            Recurrence::Daily => from + Duration::days(1),
            Recurrence::EveryNDays(n) => from + Duration::days(n as i64),
            Recurrence::EveryWeek => from + Duration::weeks(1),
            Recurrence::Monthly => add_months(from, 1),
            Recurrence::Weekly(wd) => next_weekday(from, wd, true),
            Recurrence::Weekdays => {
                let mut d = from + Duration::days(1);
                while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
                    d += Duration::days(1);
                }
                d
            }
        }
    }
}

fn weekday_abbr(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "mon",
        Weekday::Tue => "tue",
        Weekday::Wed => "wed",
        Weekday::Thu => "thu",
        Weekday::Fri => "fri",
        Weekday::Sat => "sat",
        Weekday::Sun => "sun",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_variants() {
        assert_eq!(Recurrence::parse("every day"), Some(Recurrence::Daily));
        assert_eq!(
            Recurrence::parse("EVERY Weekday"),
            Some(Recurrence::Weekdays)
        );
        assert_eq!(
            Recurrence::parse("every 3 days"),
            Some(Recurrence::EveryNDays(3))
        );
        assert_eq!(
            Recurrence::parse("every mon"),
            Some(Recurrence::Weekly(Weekday::Mon))
        );
        assert_eq!(Recurrence::parse("every week"), Some(Recurrence::EveryWeek));
        assert_eq!(Recurrence::parse("every month"), Some(Recurrence::Monthly));
        assert_eq!(Recurrence::parse("sometimes"), None);
    }

    #[test]
    fn next_daily_and_n() {
        let d = NaiveDate::from_ymd_opt(2026, 6, 3).unwrap();
        assert_eq!(
            Recurrence::Daily.next(d),
            NaiveDate::from_ymd_opt(2026, 6, 4).unwrap()
        );
        assert_eq!(
            Recurrence::EveryNDays(5).next(d),
            NaiveDate::from_ymd_opt(2026, 6, 8).unwrap()
        );
    }

    #[test]
    fn next_weekly_skips_to_target() {
        // Wed Jun 3 -> next Mon is Jun 8.
        let d = NaiveDate::from_ymd_opt(2026, 6, 3).unwrap();
        assert_eq!(
            Recurrence::Weekly(Weekday::Mon).next(d),
            NaiveDate::from_ymd_opt(2026, 6, 8).unwrap()
        );
    }

    #[test]
    fn weekdays_skip_weekend() {
        // Fri Jun 5 -> next weekday is Mon Jun 8.
        let fri = NaiveDate::from_ymd_opt(2026, 6, 5).unwrap();
        assert_eq!(
            Recurrence::Weekdays.next(fri),
            NaiveDate::from_ymd_opt(2026, 6, 8).unwrap()
        );
    }

    #[test]
    fn monthly_rollover() {
        // Jan 31 -> Feb 28 (clamped).
        let jan31 = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(
            Recurrence::Monthly.next(jan31),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
    }
}
