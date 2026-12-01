//! The bar's clock and date, as the settings say (Mac Island & Dock's clock options).
use crate::agenda::civil_from_days;
use crate::config::{DateOrder, IsleConfig};

/// The short weekday of `days` since 1970 (a Thursday), in the language now.
pub fn weekday_short(days: i64) -> &'static str {
    crate::i18n::nth("date.weekdays_short", (days + 4).rem_euclid(7) as usize)
}
/// The weekday of `days` since 1970, short or whole (mac-island 3.4's "Weekday in full"): the whole
/// name's first word ("Segunda-feira" is "segunda"), lowercase where the short one is.
pub fn weekday_name(days: i64, full: bool) -> String {
    let short = weekday_short(days);
    if !full {
        return short.to_string();
    }
    let whole = crate::i18n::nth("date.weekdays", (days + 4).rem_euclid(7) as usize);
    let word = whole.split('-').next().unwrap_or(whole);
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if short.starts_with(char::is_lowercase) => first.to_lowercase().chain(chars).collect(),
        _ => word.to_string(),
    }
}

/// `date_text` with each of the week's seven names in today's place (none without the weekday): the
/// pill takes the widest one's width, so it keeps its width from one day to the next.
pub fn week_variants(local_secs: i64, cfg: &IsleConfig) -> Vec<String> {
    if !cfg.clock_weekday {
        return Vec::new();
    }
    let day = local_secs.div_euclid(86_400);
    let today = weekday_name(day, cfg.clock_weekday_full);
    let date = date_text(local_secs, cfg);
    let rest = &date[today.len()..];
    (0..7).map(|d| weekday_name(day + d, cfg.clock_weekday_full) + rest).collect()
}

/// The short name of `month` (1-12).
pub fn month_short(month: u32) -> &'static str {
    crate::i18n::nth("date.months_short", month.saturating_sub(1) as usize)
}

/// `local_secs`: seconds since 1970 in local time.
pub fn clock_text(local_secs: i64, cfg: &IsleConfig) -> String {
    let s = local_secs.rem_euclid(86_400);
    let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
    let (shown, suffix) = if cfg.clock_24h {
        (h, "")
    } else {
        ((h + 11) % 12 + 1, if h < 12 { " AM" } else { " PM" })
    };
    let hours = if cfg.clock_24h { format!("{shown:02}") } else { shown.to_string() };
    if cfg.clock_seconds {
        format!("{hours}:{m:02}:{sec:02}{suffix}")
    } else {
        format!("{hours}:{m:02}{suffix}")
    }
}

pub fn date_text(local_secs: i64, cfg: &IsleConfig) -> String {
    let days = local_secs.div_euclid(86_400);
    let (y, mo, d) = civil_from_days(days);
    let mut parts = Vec::new();
    if cfg.clock_weekday {
        parts.push(weekday_name(days, cfg.clock_weekday_full));
    }
    if cfg.clock_date {
        let month = month_short(mo as u32);
        let month_first = cfg.date_order == DateOrder::MonthDay;
        let date = match (cfg.month_number, month_first) {
            (true, false) => format!("{d:02}/{mo:02}"),
            (true, true) => format!("{mo:02}/{d:02}"),
            (false, false) => format!("{d} {month}"),
            (false, true) => format!("{month} {d}"),
        };
        parts.push(date);
        if cfg.clock_year {
            parts.push(y.to_string());
        }
    }
    parts.join(" ")
}
