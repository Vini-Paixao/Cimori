//! Scheduled commands run at the current local minute on their selected days.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduledCommand {
    pub id: u64,
    pub name: String,
    pub command: String,
    pub minute: u16,
    pub days: u8,
    pub once: bool,
    pub on: bool,
}

pub const EVERY_DAY: u8 = 0x7F;
pub const WEEKDAYS: u8 = 0x3E;
pub const WEEKEND: u8 = 0x41;

pub fn parse_time(s: &str) -> Option<u16> {
    let (hour, minute) = s.trim().split_once(':')?;
    if !(1..=2).contains(&hour.len()) || minute.len() != 2
        || !hour.bytes().chain(minute.bytes()).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let hour: u16 = hour.parse().ok()?;
    let minute: u16 = minute.parse().ok()?;
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

pub fn due(cmds: &[ScheduledCommand], minute_key: i64, last: i64) -> Vec<usize> {
    // ponytail: daylight saving's skipped minutes never run; see the mod's CommandMinutesDue.
    if minute_key <= last {
        return Vec::new();
    }
    let minute = minute_key.rem_euclid(1440) as u16;
    let weekday = (minute_key.div_euclid(1440) + 4).rem_euclid(7);
    cmds.iter().enumerate()
        .filter(|(_, cmd)| cmd.on && cmd.minute == minute && (cmd.once || cmd.days & (1 << weekday) != 0))
        .map(|(i, _)| i)
        .collect()
}

/// A command line as the settings list shows it, hiding nothing: a line break reads "⏎", any other
/// control character "·", and a run of spaces or tabs one space, so a command imported from someone's
/// backup can't push what it really runs out of sight.
pub fn shown_command(command: &str) -> String {
    let mut out = String::with_capacity(command.len());
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' | '\n' => {
                while chars.peek().is_some_and(|n| matches!(n, '\r' | '\n')) { chars.next(); }
                if !out.ends_with(' ') { out.push(' '); }
                out.push_str("⏎ ");
            }
            ' ' | '\t' => if !out.ends_with(' ') { out.push(' ') },
            // (Anything else that isn't plain text, invisible or turning the text around, a dot too.)
            c if !crate::chat::plain(c) => out.push('·'),
            c => out.push(c),
        }
    }
    out.trim().to_string()
}
