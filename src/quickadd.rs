//! Todoist-style quick-add parsing: pulls structured fields out of a single
//! free-text line. Markers: `p1`-`p4` priority, `#project`, `@label`, plus
//! inline natural-language dates ("tomorrow", "next fri", "in 3 days") and
//! recurrence ("every day", "every mon", "every 3 days").

use chrono::NaiveDate;

use crate::dates::parse_date_from;
use crate::db::Priority;
use crate::recurrence::Recurrence;

#[derive(Debug, Default, Clone)]
pub struct QuickAdd {
    pub title: String,
    pub priority: Option<Priority>,
    pub due: Option<NaiveDate>,
    pub recurrence: Option<String>,
    pub project: Option<String>,
    pub labels: Vec<String>,
}

/// Parse `input` relative to `today`.
pub fn parse(input: &str, today: NaiveDate) -> QuickAdd {
    let mut out = QuickAdd::default();
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let mut title_words: Vec<&str> = Vec::new();
    let mut i = 0;

    while i < tokens.len() {
        let tok = tokens[i];
        let lower = tok.to_lowercase();

        // #project / @label markers
        if let Some(name) = tok.strip_prefix('#')
            && !name.is_empty()
        {
            out.project = Some(name.to_string());
            i += 1;
            continue;
        }
        if let Some(name) = tok.strip_prefix('@')
            && !name.is_empty()
        {
            out.labels.push(name.to_string());
            i += 1;
            continue;
        }

        // priority p1..p4
        if matches!(lower.as_str(), "p1" | "p2" | "p3" | "p4") {
            out.priority = Some(match lower.as_str() {
                "p1" => Priority::P1,
                "p2" => Priority::P2,
                "p3" => Priority::P3,
                _ => Priority::P4,
            });
            i += 1;
            continue;
        }

        // recurrence: "every ..." (try 3-token then 2-token spans)
        if lower == "every"
            && let Some((rec, used)) = try_recurrence(&tokens, i)
        {
            out.recurrence = Some(rec.canonical());
            i += used;
            continue;
        }

        // inline date phrase (try longest span first)
        if let Some((date, used)) = try_date(&tokens, i, today) {
            out.due = Some(date);
            i += used;
            continue;
        }

        title_words.push(tok);
        i += 1;
    }

    // A recurring task needs a start date; default to today.
    if out.recurrence.is_some() && out.due.is_none() {
        out.due = Some(today);
    }

    out.title = title_words.join(" ");
    out
}

/// Attempt to parse a recurrence beginning at `start` ("every" token).
/// Returns the rule and number of tokens consumed.
fn try_recurrence(tokens: &[&str], start: usize) -> Option<(Recurrence, usize)> {
    for len in (2..=3).rev() {
        if start + len <= tokens.len() {
            let phrase = tokens[start..start + len].join(" ");
            if let Some(rec) = Recurrence::parse(&phrase) {
                return Some((rec, len));
            }
        }
    }
    None
}

/// Attempt to parse a date phrase beginning at `start`.
fn try_date(tokens: &[&str], start: usize, today: NaiveDate) -> Option<(NaiveDate, usize)> {
    for len in (1..=3).rev() {
        if start + len <= tokens.len() {
            let phrase = tokens[start..start + len].join(" ");
            if let Some(d) = parse_date_from(&phrase, today) {
                return Some((d, len));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, 3).unwrap() // Wednesday
    }

    #[test]
    fn extracts_all_fields() {
        let qa = parse("call mom tomorrow p1 #Family @urgent", today());
        assert_eq!(qa.title, "call mom");
        assert_eq!(qa.priority, Some(Priority::P1));
        assert_eq!(qa.due, Some(today() + Duration::days(1)));
        assert_eq!(qa.project.as_deref(), Some("Family"));
        assert_eq!(qa.labels, vec!["urgent".to_string()]);
    }

    #[test]
    fn recurrence_defaults_due_to_today() {
        let qa = parse("water the berries every day", today());
        assert_eq!(qa.title, "water the berries");
        assert_eq!(qa.recurrence.as_deref(), Some("every day"));
        assert_eq!(qa.due, Some(today()));
    }

    #[test]
    fn multiword_date_and_recurrence() {
        let qa = parse("team meeting next mon every 2 weeks", today());
        // "every 2 weeks" isn't a supported rule -> stays in title; "next mon" is a date.
        assert_eq!(qa.due, NaiveDate::from_ymd_opt(2026, 6, 8));
        assert!(qa.title.contains("team meeting"));
    }

    #[test]
    fn plain_title_untouched() {
        let qa = parse("just a normal task", today());
        assert_eq!(qa.title, "just a normal task");
        assert!(qa.priority.is_none() && qa.due.is_none());
    }
}
