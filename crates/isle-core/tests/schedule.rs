use isle_core::schedule::*;

fn cmd(minute: u16, days: u8, once: bool) -> ScheduledCommand {
    ScheduledCommand { id: 1, name: "n".into(), command: "c".into(), minute, days, once, on: true }
}

// 2026-11-11 (Wednesday) 07:30, in local minutes since 1970.
fn wed_0730() -> i64 {
    isle_core::agenda::days_from_civil(2026, 11, 11) * 1440 + 7 * 60 + 30
}

#[test]
fn runs_on_its_minute_and_day() {
    let c = [cmd(450, WEEKDAYS, false), cmd(450, WEEKEND, false), cmd(451, EVERY_DAY, false)];
    assert_eq!(due(&c, wed_0730(), wed_0730() - 1), vec![0]);
}

#[test]
fn never_twice_never_late() {
    let c = [cmd(450, EVERY_DAY, false)];
    assert!(due(&c, wed_0730(), wed_0730()).is_empty(), "o mesmo minuto não roda de novo");
    assert!(due(&c, wed_0730() + 5, wed_0730() - 600).is_empty(), "não roda atrasado");
}

#[test]
fn once_any_day_and_off_is_off() {
    assert_eq!(due(&[cmd(450, 0, true)], wed_0730(), 0), vec![0]);
    let mut off = cmd(450, EVERY_DAY, false);
    off.on = false;
    assert!(due(&[off], wed_0730(), 0).is_empty());
}

#[test]
fn times() {
    assert_eq!(parse_time("07:30"), Some(450));
    assert_eq!(parse_time("7:05"), Some(425));
    assert_eq!(parse_time("24:00"), None);
    assert_eq!(parse_time("ab"), None);
}

#[test]
fn shown_command_hides_nothing() {
    assert_eq!(shown_command("calc  \t\t   & del x"), "calc & del x");
    assert_eq!(shown_command("echo ok\r\ndel x"), "echo ok ⏎ del x");
    assert_eq!(shown_command("a\u{0}b\u{1b}c"), "a·b·c");
}

#[test]
fn shown_command_marks_invisible_unicode() {
    assert_eq!(shown_command("calc\u{202E}lmth.exe"), "calc·lmth.exe");
    assert_eq!(shown_command("a\u{200B}b\u{FEFF}c\u{00A0}d"), "a·b·c·d");
    assert_eq!(shown_command("ação"), "ação");
}
