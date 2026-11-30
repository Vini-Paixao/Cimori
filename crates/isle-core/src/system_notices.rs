//! The system's notices (mac-island 3.2's status notices, Island::NoteCharger, NoteQuiet and
//! NoteDesktopSwitch): the charger plugged in, the PC's battery low, Do not disturb turned on or off
//! and another virtual desktop, each told once as it changes.
use crate::i18n::{tr, trf};
use crate::state::ActivityKind;

/// A virtual desktop: Windows' id for it, its place among them and the name the user gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualDesktop {
    pub id: String,
    pub index: usize,
    pub name: Option<String>,
}

/// The system as last read; `None` where it can't be told (no battery, Do not disturb unreadable).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SystemSnapshot {
    /// (percent, charging)
    pub battery: Option<(u8, bool)>,
    /// Do not disturb, preferably from the user-selected profile.
    pub quiet: Option<bool>,
    /// A raw WNF reading can include Windows' automatic rules for games and full screen.
    pub quiet_fallback: bool,
    pub desktop: Option<VirtualDesktop>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemNotice {
    pub kind: ActivityKind,
    pub title: String,
    pub text: String,
    pub percent: Option<u8>,
}

/// What changed from `before` to `now`, worth a notice. The first reading (`before` none) only notes
/// where things are. `warned`: the lowest battery level told, until the charger comes.
pub fn diff(before: Option<&SystemSnapshot>, now: &SystemSnapshot, warned: &mut Option<f64>) -> Vec<SystemNotice> {
    let Some(before) = before else { return Vec::new() };
    let mut notices = Vec::new();
    let notice = |kind, title: String, text: String, percent| SystemNotice { kind, title, text, percent };
    if let (Some((was, was_charging)), Some((percent, charging))) = (before.battery, now.battery) {
        if charging {
            *warned = None;
            if !was_charging {
                notices.push(notice(ActivityKind::Charger, tr("notice.charging").into(), format!("{percent}%"), Some(percent)));
            }
        } else if let Some(level) = crate::battery::low_level(f64::from(was), f64::from(percent), *warned) {
            *warned = Some(level);
            notices.push(notice(ActivityKind::LowBattery, tr("notice.low_battery").into(), format!("{percent}%"), Some(percent)));
        }
    }
    if let (Some(was), Some(quiet)) = (before.quiet, now.quiet) {
        if was != quiet {
            let text = tr(if quiet { "banner.on" } else { "banner.off" }).into();
            notices.push(notice(ActivityKind::DoNotDisturb, tr("notice.quiet").into(), text, None));
        }
    }
    if let (Some(was), Some(desktop)) = (&before.desktop, &now.desktop) {
        if was.id != desktop.id {
            let title = desktop.name.clone().unwrap_or_else(|| trf("notice.desktop_n", &[("n", &(desktop.index + 1))]));
            notices.push(notice(ActivityKind::Desktop, title, String::new(), None));
        }
    }
    notices
}
