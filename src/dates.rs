//! Lightweight natural-language date parsing (no heavy dependencies).
//! Understands: today/tomorrow/yesterday, weekday names (+ "next <wd>"),
//! "in N days/weeks", "next week/month", and ISO `YYYY-MM-DD`.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// Parse `input` relative to `today`. Returns `None` if unrecognized.
pub fn parse_date_from(input: &str, today: NaiveDate) -> Option<NaiveDate> {
    let s = input.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }

    match s.as_str() {
        "today" | "tod" => return Some(today),
        "tomorrow" | "tom" | "tmr" => return Some(today + Duration::days(1)),
        "yesterday" => return Some(today - Duration::days(1)),
        "next week" => return Some(today + Duration::weeks(1)),
        "next month" => return Some(add_months(today, 1)),
        _ => {}
    }

    // ISO date
    if let Ok(d) = NaiveDate::parse_from_str(&s, "%Y-%m-%d") {
        return Some(d);
    }

    let tokens: Vec<&str> = s.split_whitespace().collect();

    // "in N day(s)/week(s)"
    if tokens.len() == 3
        && tokens[0] == "in"
        && let Ok(n) = tokens[1].parse::<i64>()
    {
        match tokens[2] {
            "day" | "days" => return Some(today + Duration::days(n)),
            "week" | "weeks" => return Some(today + Duration::weeks(n)),
            "month" | "months" => return Some(add_months(today, n)),
            _ => {}
        }
    }

    // "next <weekday>" — the weekday strictly after today.
    if tokens.len() == 2
        && tokens[0] == "next"
        && let Some(wd) = parse_weekday(tokens[1])
    {
        return Some(next_weekday(today, wd, true));
    }

    // Bare weekday — the next occurrence (today counts).
    if tokens.len() == 1
        && let Some(wd) = parse_weekday(tokens[0])
    {
        return Some(next_weekday(today, wd, false));
    }

    None
}

/// Map a weekday name or 3-letter abbreviation to a `Weekday`.
pub fn parse_weekday(s: &str) -> Option<Weekday> {
    match s.trim().to_lowercase().as_str() {
        "mon" | "monday" => Some(Weekday::Mon),
        "tue" | "tues" | "tuesday" => Some(Weekday::Tue),
        "wed" | "weds" | "wednesday" => Some(Weekday::Wed),
        "thu" | "thur" | "thurs" | "thursday" => Some(Weekday::Thu),
        "fri" | "friday" => Some(Weekday::Fri),
        "sat" | "saturday" => Some(Weekday::Sat),
        "sun" | "sunday" => Some(Weekday::Sun),
        _ => None,
    }
}

/// Next date landing on `wd`. If `strict`, today never counts (always future).
pub fn next_weekday(from: NaiveDate, wd: Weekday, strict: bool) -> NaiveDate {
    let mut d = from;
    if strict {
        d += Duration::days(1);
    }
    while d.weekday() != wd {
        d += Duration::days(1);
    }
    d
}

/// Add `n` calendar months, clamping the day to the target month's length.
pub fn add_months(date: NaiveDate, n: i64) -> NaiveDate {
    let total = date.year() as i64 * 12 + (date.month0() as i64) + n;
    let year = (total.div_euclid(12)) as i32;
    let month0 = total.rem_euclid(12) as u32;
    let month = month0 + 1;
    let last = last_day_of_month(year, month);
    let day = date.day().min(last);
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date)
}

fn last_day_of_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let first_next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap();
    (first_next - Duration::days(1)).day()
}

/// Render a due date as a friendly chip ("Today", "Tomorrow", "Mon", "Jun 12").
pub fn humanize(date: NaiveDate, today: NaiveDate) -> String {
    let delta = (date - today).num_days();
    match delta {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        2..=6 => date.format("%a").to_string(),
        -6..=-2 => format!("{} (overdue)", date.format("%a")),
        _ => date.format("%b %-d").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> NaiveDate {
        // A known Wednesday.
        NaiveDate::from_ymd_opt(2026, 6, 3).unwrap()
    }

    #[test]
    fn relative_words() {
        let t = base();
        assert_eq!(parse_date_from("today", t), Some(t));
        assert_eq!(parse_date_from("Tomorrow", t), Some(t + Duration::days(1)));
        assert_eq!(parse_date_from("yesterday", t), Some(t - Duration::days(1)));
    }

    #[test]
    fn in_n_units() {
        let t = base();
        assert_eq!(parse_date_from("in 3 days", t), Some(t + Duration::days(3)));
        assert_eq!(
            parse_date_from("in 2 weeks", t),
            Some(t + Duration::weeks(2))
        );
    }

    #[test]
    fn weekdays() {
        let t = base(); // Wed Jun 3 2026
        // Bare "fri" -> coming Friday (Jun 5).
        assert_eq!(
            parse_date_from("fri", t),
            NaiveDate::from_ymd_opt(2026, 6, 5)
        );
        // Bare "wed" today counts -> same day.
        assert_eq!(parse_date_from("wed", t), Some(t));
        // "next wed" is strictly next week.
        assert_eq!(
            parse_date_from("next wed", t),
            NaiveDate::from_ymd_opt(2026, 6, 10)
        );
    }

    #[test]
    fn iso_and_unknown() {
        let t = base();
        assert_eq!(
            parse_date_from("2026-12-25", t),
            NaiveDate::from_ymd_opt(2026, 12, 25)
        );
        assert_eq!(parse_date_from("someday", t), None);
    }

    #[test]
    fn month_arithmetic_clamps() {
        // Jan 31 + 1 month -> Feb 28 (2026 not a leap year).
        let jan31 = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(
            add_months(jan31, 1),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
    }
}
