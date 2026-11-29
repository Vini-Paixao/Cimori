// SPDX-License-Identifier: GPL-3.0
// Copyright (C) 2026 caliberda (https://github.com/cesarkali)
// Port of the power button's menu from Mac Island & Dock 3.1.1 (PowerAction, PowerActionOn,
// PowerAsks, OnlyPowerAction, PowerPanel::Name/Question/ConfirmName): which actions it offers and
// which ask first. Running them is isle-platform-win's `power::run`.

use serde::{Deserialize, Serialize};

/// The power button's actions, in the menu's order (mac-island's PowerAction).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerAction {
    Sleep,
    Hibernate,
    Restart,
    ShutDown,
    Lock,
    SignOut,
    /// Restart and Shut down installing the updates waiting first (mac-island 3.4.0): shown only while
    /// Windows has some, under their plain action's switch.
    UpdateRestart,
    UpdateShutDown,
}

impl PowerAction {
    pub const ALL: [Self; 8] = [Self::Sleep, Self::Hibernate, Self::Restart, Self::ShutDown, Self::Lock, Self::SignOut,
        Self::UpdateRestart, Self::UpdateShutDown];

    /// Whether it installs Windows' updates first.
    pub fn installs_updates(self) -> bool { matches!(self, Self::UpdateRestart | Self::UpdateShutDown) }

    /// Port of PowerPanel::ConfirmName: the confirmation button's word.
    pub fn confirm_name(self) -> &'static str {
        if self.installs_updates() { crate::i18n::tr("power.update") } else { self.name() }
    }

    /// Port of PowerPanel::Name.
    pub fn name(self) -> &'static str {
        crate::i18n::tr(match self {
            Self::Sleep => "power.sleep",
            Self::Hibernate => "power.hibernate",
            Self::Restart => "power.restart",
            Self::ShutDown => "power.shut_down",
            Self::Lock => "power.lock",
            Self::SignOut => "power.sign_out",
            Self::UpdateRestart => "power.update_restart",
            Self::UpdateShutDown => "power.update_shut_down",
        })
    }

    /// Port of PowerPanel::Question (only the actions that ask).
    pub fn question(self) -> &'static str {
        crate::i18n::tr(match self {
            Self::Restart => "power.ask_restart",
            Self::ShutDown => "power.ask_shut_down",
            Self::UpdateRestart => "power.ask_update_restart",
            Self::UpdateShutDown => "power.ask_update_shut_down",
            _ => "power.ask_sign_out",
        })
    }
}

/// Each action on or off, and whether restarting, shutting down and signing out ask first
/// (mac-island's islandPower*, all on by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerOptions {
    pub sleep: bool,
    pub hibernate: bool,
    pub restart: bool,
    pub shut_down: bool,
    pub lock: bool,
    pub sign_out: bool,
    pub confirm: bool,
}

impl Default for PowerOptions {
    fn default() -> Self {
        Self { sleep: true, hibernate: true, restart: true, shut_down: true, lock: true, sign_out: true, confirm: true }
    }
}

impl PowerOptions {
    /// Port of PowerActionOn.
    pub fn on(&self, action: PowerAction) -> bool {
        match action {
            PowerAction::Sleep => self.sleep,
            PowerAction::Hibernate => self.hibernate,
            PowerAction::Restart | PowerAction::UpdateRestart => self.restart,
            PowerAction::ShutDown | PowerAction::UpdateShutDown => self.shut_down,
            PowerAction::Lock => self.lock,
            PowerAction::SignOut => self.sign_out,
        }
    }

    /// Port of PowerAsks: restarting, shutting down and signing out ask first, if chosen.
    pub fn asks(&self, action: PowerAction) -> bool {
        self.confirm && (matches!(action, PowerAction::Restart | PowerAction::ShutDown | PowerAction::SignOut) || action.installs_updates())
    }

    /// The menu's rows (PowerPanel::Shown): the actions on, Hibernate only when Windows allows it, the
    /// updating ones only while updates wait.
    pub fn shown(&self, hibernate_allowed: bool, updates_waiting: bool) -> Vec<PowerAction> {
        PowerAction::ALL
            .into_iter()
            .filter(|a| self.on(*a) && (*a != PowerAction::Hibernate || hibernate_allowed) && (!a.installs_updates() || updates_waiting))
            .collect()
    }

    /// Port of OnlyPowerAction: the one action shown, if only one is (a click on the button runs it,
    /// unless it asks first).
    pub fn only(&self, hibernate_allowed: bool, updates_waiting: bool) -> Option<PowerAction> {
        match self.shown(hibernate_allowed, updates_waiting).as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_on_asks_only_for_what_cannot_be_undone() {
        let o = PowerOptions::default();
        assert_eq!(o.shown(true, true), PowerAction::ALL.to_vec());
        assert_eq!(o.shown(true, false).len(), 6, "the updating ones only while updates wait");
        assert_eq!(o.shown(false, false).len(), 5, "no Hibernate when Windows does not allow it");
        let asking: Vec<_> = PowerAction::ALL.into_iter().filter(|a| o.asks(*a)).collect();
        assert_eq!(asking, [PowerAction::Restart, PowerAction::ShutDown, PowerAction::SignOut,
            PowerAction::UpdateRestart, PowerAction::UpdateShutDown]);
        assert!(!PowerOptions { confirm: false, ..o }.asks(PowerAction::ShutDown));
        assert_eq!(o.only(true, false), None);
        // Restart's switch off takes its updating row with it.
        assert!(!PowerOptions { restart: false, ..o }.shown(true, true).contains(&PowerAction::UpdateRestart));
    }

    #[test]
    fn a_single_action_left_is_the_buttons_own() {
        let none = PowerOptions { sleep: false, hibernate: false, restart: false, shut_down: false, lock: false, sign_out: false, confirm: true };
        assert_eq!(PowerOptions { lock: true, ..none }.only(true, true), Some(PowerAction::Lock));
        // Hibernate alone, where Windows does not allow it: nothing to run.
        assert_eq!(PowerOptions { hibernate: true, ..none }.only(false, false), None);
        assert_eq!(PowerOptions { hibernate: true, lock: true, ..none }.only(false, false), Some(PowerAction::Lock));
    }
}
