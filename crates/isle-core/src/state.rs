// SPDX-License-Identifier: GPL-3.0
// Copyright (C) 2026 caliberda (https://github.com/cesarkali)
// Adapted for isle-win from Mac Island & Dock by caliberda v3.1.0 (kControls/MixerApp):
// control-center and NotificationPanel state with Portuguese labels.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AppearanceMode {
    Black,
    Glass { opacity: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TabPage {
    AiHub,
    ControlCenter,
    CalendarWeather,
    /// The forecast (the mod's weather panel).
    Weather,
    Media,
    Notifications,
    Shelf,
    Clipboard,
    Usb,
    Downloads,
    Timer,
    Tray,
    /// The power button's menu (not in the navigation: opened from its button).
    Power,
}

impl TabPage {
    /// The navigation, in isle's tab order (expanded.js TABS: music, notifications, focus, shelf, calendar,
    /// devices, usage): Cimori's own tabs beside their nearest isle page, its extras after, Uso last.
    pub const NAV: [TabPage; 12] = [
        TabPage::Media, TabPage::Notifications, TabPage::Timer, TabPage::Shelf, TabPage::Clipboard, TabPage::Downloads,
        TabPage::CalendarWeather, TabPage::Weather, TabPage::Usb, TabPage::ControlCenter, TabPage::Tray, TabPage::AiHub,
    ];
    /// The name the open tab shows beside its icon.
    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            TabPage::AiHub => "tab.ai",
            TabPage::ControlCenter => "tab.control",
            TabPage::CalendarWeather => "tab.agenda",
            TabPage::Weather => "tab.weather",
            TabPage::Media => "tab.media",
            TabPage::Notifications => "tab.notifications",
            TabPage::Shelf => "tab.shelf",
            TabPage::Clipboard => "tab.clipboard",
            TabPage::Usb => "tab.usb",
            TabPage::Downloads => "tab.downloads",
            TabPage::Timer => "tab.timer",
            TabPage::Tray => "tab.tray",
            TabPage::Power => "tab.power",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PillMode {
    /// Hidden to a thin line until the mouse reaches it (auto-hide).
    Minimized,
    CompactBar,
    PermissionPrompt,
    AlertBanner { title: String, subtitle: String,
    },
    Expanded(TabPage),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AiProviderKind {
    ClaudeCode,
    Codex,
    OpenCodeGo,
}

impl AiProviderKind {
    pub fn reset_ready_title(self) -> String {
        let name = match self {
            AiProviderKind::ClaudeCode => "Claude",
            AiProviderKind::Codex => "Codex",
            AiProviderKind::OpenCodeGo => "OpenCode",
        };
        crate::i18n::trf("usage.back", &[("name", &name)])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuotaAlertEvent {
    Threshold80(AiProviderKind),
    Threshold95(AiProviderKind),
    QuotaResetReady {
        provider: AiProviderKind,
        title: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuotaStatus {
    pub provider: AiProviderKind,
    pub used_pct: f32,
    pub reset_at_unix: Option<u64>,
    pub warned_80: bool,
    pub warned_95: bool,
    pub armed_for_reset: bool,
    pub last_notified_reset_unix: Option<u64>,
}

impl QuotaStatus {
    pub fn new(provider: AiProviderKind) -> Self {
        Self {
            provider,
            used_pct: 0.0,
            reset_at_unix: None,
            warned_80: false,
            warned_95: false,
            armed_for_reset: false,
            last_notified_reset_unix: None,
        }
    }

    pub fn update_reading(
        &mut self,
        used_pct: f32,
        reset_at_unix: Option<u64>,
        now_unix: u64,
    ) -> Option<QuotaAlertEvent> {
        let prev_reset = self.reset_at_unix;
        let prev_used = self.used_pct;

        let window_rolled_over = match (prev_reset, reset_at_unix) {
            (Some(old_r), _) if now_unix >= old_r && self.last_notified_reset_unix != Some(old_r) =>
            {
                true
            }
            _ => used_pct + 25.0 < prev_used && self.armed_for_reset,
        };

        self.used_pct = used_pct.clamp(0.0, 100.0);
        self.reset_at_unix = reset_at_unix;

        if window_rolled_over && self.armed_for_reset {
            self.warned_80 = false;
            self.warned_95 = false;
            self.armed_for_reset = false;
            self.last_notified_reset_unix = prev_reset.or( Some(now_unix) );
            return Some(QuotaAlertEvent::QuotaResetReady {
                provider: self.provider,
                title: self.provider.reset_ready_title(),
            });
        }

        if self.used_pct >= 95.0 {
            self.armed_for_reset = true;
            if !self.warned_95 {
                self.warned_95 = true;
                self.warned_80 = true;
                return Some(QuotaAlertEvent::Threshold95(self.provider));
            }
        } else if self.used_pct >= 80.0 {
            self.armed_for_reset = true;
            if !self.warned_80 {
                self.warned_80 = true;
                return Some(QuotaAlertEvent::Threshold80(self.provider));
            }
        }

        None
    }
}

/// What plays now (Windows' media session), as the pill shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    #[serde(skip)]
    pub artwork: Option<std::sync::Arc<crate::artwork::Artwork>>,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position_ms: i64,
    pub duration_ms: i64,
    /// Unix ms when `position_ms` was read: while playing, the song has moved on since.
    pub sampled_at_ms: i64,
    /// Shuffle and repeat, when the playing app takes them.
    #[serde(default)]
    pub shuffle: Option<bool>,
    #[serde(default)]
    pub repeat: Option<Repeat>,
}

/// A player's repeat: off, the whole list, or the one song (mac-island's order on its button).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat { #[default] Off, List, Track }

impl Repeat {
    /// What the button turns it to: all, then one, then off.
    pub fn next(self) -> Self {
        match self { Self::Off => Self::List, Self::List => Self::Track, Self::Track => Self::Off }
    }
}

impl MediaInfo {
    /// Where the song is at `now_ms`: moving on while it plays, never past its end.
    pub fn position_at(&self, now_ms: i64) -> i64 {
        let mut position = self.position_ms;
        if self.playing {
            position += (now_ms - self.sampled_at_ms).max(0);
        }
        if self.duration_ms > 0 {
            position = position.min(self.duration_ms);
        }
        position
    }
}

/// One limit of an AI plan: how much is used and when it starts over (zickrian/isle's usage `Window`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageWindow {
    /// "5 horas", "Semana", "Semana · Opus"…
    pub label: String,
    pub percent: f64,
    /// 0 when unknown.
    pub resets_at_ms: i64,
}

/// One AI's limits as last read (zickrian/isle's usage `Provider`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageProvider {
    /// "claude" or "codex".
    pub id: String,
    pub name: String,
    pub windows: Vec<UsageWindow>,
    /// The subscription as the CLI names it ("Pro", "Max"); empty when unknown.
    #[serde(default)]
    pub plan: String,
    /// When the numbers were read; 0 when never.
    pub updated_ms: i64,
    /// Why the numbers may be old or missing, a key of locales/ (`FROM_CODEX`); empty when fresh.
    pub note: String,
}

/// `UsageProvider::note` when the numbers come from Codex's last use.
pub const FROM_CODEX: &str = "usage.from_codex";

impl UsageWindow {
    /// The label as shown now: a key of locales/, then a model after " · " ("usage.week · Opus").
    pub fn text(&self) -> String {
        match self.label.split_once(" · ") {
            Some((head, model)) => format!("{} · {model}", crate::i18n::tr_or(head)),
            None => crate::i18n::tr_or(&self.label).to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PermissionCard {
    pub request_id: String,
    pub agent: String,
    pub tool_name: String,
    pub command: String,
    /// Where the agent runs, to bring its window forward from the card: its hook's parent
    /// processes and its project (named in its window's title, as a fallback).
    pub pids: Vec<u32>,
    pub project: String,
}

impl PermissionCard {
    /// Which card a button belongs to (the UI's actions are `Copy`, so not the id itself).
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.request_id.hash(&mut hasher);
        hasher.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionDecision {
    Allow,
    Deny,
    Always,
}

/// Controls shown in the same order as Mac Island & Dock's control center.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlTile {
    Wifi, Bluetooth, DoNotDisturb, NightLight, Project, Cast, Captions,
    Accessibility, TaskManager, Explorer,
    // Mac Island & Dock's ControlId catalog, not shown until added (ControlInfo::shownByDefault).
    WindowsSettings, Power,
    Hotspot, Airplane, DarkMode, Screenshot, Lock, Calculator, Emoji, Clipboard, ShowDesktop, OnScreenKeyboard, TouchKeyboard, WinX, Microphone, Brightness, Battery, PowerMode, Drives, RecycleBin, Timer, Pomodoro, Alarms, Stopwatch, Weather, NextEvent,
}

impl ControlTile {
    /// Port of ControlPanel::OnMouseUp's shortcuts that close the panel first (mac-island 3.1.1):
    /// keys pressed for the window in front, a picture taken without the island in it.
    pub fn closes_island(self) -> bool {
        matches!(self, Self::Cast | Self::Screenshot | Self::Lock | Self::Emoji | Self::Clipboard | Self::TaskManager
            | Self::Calculator | Self::Explorer | Self::ShowDesktop | Self::OnScreenKeyboard | Self::TouchKeyboard
            | Self::WindowsSettings | Self::WinX)
    }

    pub const ALL: [Self; 10] = [Self::Wifi, Self::Bluetooth, Self::DoNotDisturb,
        Self::NightLight, Self::Project, Self::Cast, Self::Captions,
        Self::Accessibility, Self::TaskManager, Self::Explorer,
    ];
    /// Every control the center can have: the defaults (`ALL`), then the ones added by hand.
    pub const CATALOG: [Self; 36] = [Self::Wifi, Self::Bluetooth, Self::DoNotDisturb,
        Self::NightLight, Self::Project, Self::Cast, Self::Captions,
        Self::Accessibility, Self::TaskManager, Self::Explorer,
        Self::WindowsSettings, Self::Power,
        Self::Hotspot, Self::Airplane, Self::DarkMode, Self::Screenshot, Self::Lock, Self::Calculator, Self::Emoji, Self::Clipboard, Self::ShowDesktop, Self::OnScreenKeyboard, Self::TouchKeyboard, Self::WinX, Self::Microphone, Self::Brightness, Self::Battery, Self::PowerMode, Self::Drives, Self::RecycleBin, Self::Timer, Self::Pomodoro, Self::Alarms, Self::Stopwatch, Self::Weather, Self::NextEvent,
    ];
    /// Port of PillActionPage (mac-island 3.4.0): the button's page in Windows' Settings, opened by its
    /// right click (like the quick settings' "Go to Settings"); the shortcuts have none.
    pub fn settings_page(self) -> Option<&'static str> {
        Some(match self {
            Self::Wifi => "ms-settings:network",
            Self::Bluetooth => "ms-settings:bluetooth",
            Self::NightLight => "ms-settings:nightlight",
            Self::Hotspot => "ms-settings:network-mobilehotspot",
            Self::Airplane => "ms-settings:network-airplanemode",
            Self::Project | Self::Cast | Self::Brightness => "ms-settings:display",
            Self::Captions => "ms-settings:easeofaccess-closedcaptioning",
            Self::Accessibility => "ms-settings:easeofaccess",
            _ => return None,
        })
    }
    /// `tile.<prefs::tile_key>` in locales/.
    pub fn label(self) -> &'static str {
        crate::i18n::lookup(&format!("tile.{}", crate::prefs::tile_key(self))).unwrap_or("")
    }
}

/// A system notice's kind in the live activities' wide layout (mac-island 3.2's NoticeKind, #7134):
/// its icon and the color of the circle it sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityKind { Volume, CapsLock, NumLock, Keyboard, Headset, HeadsetLow, MouseLow, Charger, LowBattery, DoNotDisturb, Desktop }

/// A system notice shown as a live activity: its kind and the level it tells, if any (a ring at the right).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    pub kind: ActivityKind,
    pub percent: Option<u8>,
}

/// What a wireless device is, for its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind { Mouse, Headset }

/// A wireless device's battery, for the control center's row (`ui.device_battery`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceBattery {
    pub kind: DeviceKind,
    pub name: String,
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppVolume {
    /// Executable path (or system/PID fallback), stable while the mixer is refreshed.
    pub id: String,
    pub name: String,
    pub volume_pct: u8,
    pub muted: bool,
}

/// A playback device; the default one is where sound goes now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioOutput {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IslandState {
    pub arrow_pinned: bool,
    /// The island kept open on the lyrics (isle 1.7.3).
    #[serde(skip)]
    pub lyrics_pinned: bool,
    #[serde(skip)]
    pub ui: crate::config::PillOptions,
    #[serde(skip)]
    pub phase8: crate::phase8::Phase8View,
    #[serde(skip)]
    pub line_hidden: bool,
    /// Files are dragged over this open island: "Solte para pôr na prateleira" over its panel.
    #[serde(skip)]
    pub drop_hint: bool,
    #[serde(skip)]
    pub panel_scroll:f32,
    /// The bar's items in the settings' order (`IsleConfig::bar_items`).
    #[serde(skip, default = "default_bar")]
    pub bar: Vec<crate::config::BarItem>,
    /// What the running Pomodoro, timer or stopwatch shows on the bar's Timer item.
    #[serde(skip)]
    pub timer_text: Option<String>,
    /// The countdown filling the pill (`ui.timer_fill`), if any.
    #[serde(skip)]
    pub timer_fill: Option<crate::timers::TimerFill>,
    /// Which modules are on (`IsleConfig::modules`): the navigation and the bar follow it.
    #[serde(skip)]
    pub modules: crate::config::Modules,
    /// The tray icons come from the Windhawk bridge.
    #[serde(skip)]
    pub tray_bridge: bool,
    /// The control center's buttons in the settings' order, and its sound sections.
    #[serde(skip, default = "all_tiles")]
    pub control_tiles: Vec<ControlTile>,
    #[serde(skip, default = "yes")]
    pub control_mixer: bool,
    #[serde(skip, default = "yes")]
    pub control_outputs: bool,
    #[serde(default)]
    pub tray: Vec<crate::tray::TrayItem>,
    #[serde(default)]
    pub tray_page: usize,
    #[serde(default)]
    pub tray_error: Option<String>,
    #[serde(default)]
    pub notifications: crate::notifications::NotificationCenter,
    #[serde(default)]
    pub notification_page: usize,
    #[serde(default)]
    pub notification_error: Option<String>,
    /// Snapshot of the toast shown as a banner, surviving dismissal from the Windows database.
    #[serde(skip)]
    pub notification_banner: Option<crate::notifications::Notification>,
    /// The reply being typed in the Avisos tab, if any.
    #[serde(default)]
    pub reply: Option<crate::notifications::Reply>,
    /// A notification's one-time code just copied: its id, arrival and when (its button says "Copiado").
    #[serde(skip)]
    pub code_copied: Option<(i64, i64, i64)>,
    pub appearance: AppearanceMode,
    pub mode: PillMode,
    pub dnd_active: bool,
    /// The banner is a lock or keyboard bubble grown out of the minimized line (mac-island 3.4, #7520).
    #[serde(default)]
    pub bubble: bool,
    /// The PC's use on the pill (`stats::text`) and the width it keeps (`stats::widest`).
    #[serde(default)]
    pub stats_text: String,
    #[serde(default)]
    pub stats_widest: String,
    /// The banner is a system notice in the live activities' wide layout (`ui.live_activities`).
    #[serde(default)]
    pub activity: Option<Activity>,
    /// Unix milliseconds at the last tick (each minute): what countdowns on the pill count from.
    pub now_ms: i64,
    pub clock_text: String,
    pub date_text: String,
    /// `date_text` with each weekday's name (`clock::week_variants`): the date's width is the widest's.
    #[serde(default)]
    pub date_week: Vec<String>,
    /// Local time minus UTC, in seconds (the Uso tab's "Atualizado 16:54").
    #[serde(default)]
    pub utc_offset_s: i64,
    pub ram_usage_pct: u8,
    pub volume_pct: u8,
    pub muted: bool,
    pub mic_muted: bool,
    pub audio_available: bool,
    pub mic_available: bool,
    pub app_volumes: Vec<AppVolume>,
    pub audio_outputs: Vec<AudioOutput>,
    /// The microphones, the same way (only while a control center is open).
    pub audio_inputs: Vec<AudioOutput>,
    /// The wireless devices' batteries (Bluetooth headsets, Compx mice), in the control center.
    #[serde(skip)]
    pub devices: Vec<DeviceBattery>,
    /// The control center's output (false) or microphone (true) list, while open.
    #[serde(skip)]
    pub audio_menu: Option<bool>,
    /// Events and holidays around today (see agenda.rs), by day then time.
    pub agenda: Vec<crate::agenda::AgendaItem>,
    /// Local days since 1970: today, and the day picked in the Agenda tab.
    pub today: i64,
    pub agenda_day: i64,
    pub wifi_name: Option<String>,
    pub wifi_connected: Option<bool>,
    /// A network cable with its link up; None unread.
    pub wired_connected: Option<bool>,
    /// Windows reaches the internet; None unread.
    pub internet: Option<bool>,
    pub bluetooth_on: Option<bool>,
    pub night_light_on: Option<bool>,
    pub control_error: Option<String>,
    pub usb_drives_count: usize,
    /// The forecast (Open-Meteo), and why it couldn't come; the weather panel's chosen day.
    pub weather: Option<crate::weather::Weather>,
    pub weather_error: Option<String>,
    pub weather_day: usize,
    /// The Timer tab: Pomodoro, countdown, stopwatch and reminders.
    #[serde(default)]
    pub timers: crate::timers::TimersView,
    pub fahrenheit: bool,
    pub next_countdown_text: Option<String>,
    pub media_title: Option<String>,
    pub active_lyric_line: Option<String>,
    pub pending_permission: Option<PermissionCard>,
    /// Asks waiting behind `pending_permission`.
    pub permission_waiting: usize,
    pub claude_quota: QuotaStatus,
    pub codex_quota: QuotaStatus,
    pub opencode_quota: QuotaStatus,
    pub last_chat_reply: Option<String>,
    #[serde(default)]
    pub chat: crate::chat::Chat,
    /// What plays now; `None` when nothing does.
    pub media: Option<MediaInfo>,
    /// The power button's options, the action asking to be confirmed, and whether Windows can hibernate.
    #[serde(skip)]
    pub power: crate::power::PowerOptions,
    #[serde(skip)]
    pub power_confirm: Option<crate::power::PowerAction>,
    #[serde(skip)]
    pub hibernate_allowed: bool,
    /// Windows has updates waiting for a restart (read as the power menu opens).
    #[serde(skip)]
    pub updates_waiting: bool,
    /// The control center's edit mode (mac-island's ControlPanel::SetEditing), and the control being
    /// dragged in it: (from, over).
    #[serde(skip)]
    pub control_editing: bool,
    #[serde(skip)]
    pub control_drag: Option<(usize, usize)>,
    /// Every AI plan's limits, for the AI tab.
    pub usage: Vec<UsageProvider>,
}

fn default_bar() -> Vec<crate::config::BarItem> {
    crate::config::IsleConfig::default().bar_items
}
fn all_tiles() -> Vec<ControlTile> {
    ControlTile::ALL.to_vec()
}
fn yes() -> bool {
    true
}

impl Default for IslandState {
    fn default() -> Self {
        Self {
            arrow_pinned: false,
            lyrics_pinned: false,
            ui: Default::default(),
            phase8: Default::default(),
            line_hidden: false,
            drop_hint: false,
            panel_scroll:0.,
            bar: default_bar(),
            timer_text: None,
            timer_fill: None,
            modules: Default::default(),
            tray_bridge: false,
            control_tiles: all_tiles(),
            control_mixer: true,
            control_outputs: true,
            tray: Vec::new(),
            tray_page: 0,
            tray_error: None,
            notifications: Default::default(),
            notification_page: 0,
            notification_error: None,
            notification_banner: None,
            reply: None,
            code_copied: None,
            appearance: AppearanceMode::Black,
            mode: PillMode::CompactBar,
            dnd_active: false,
            bubble: false,
            stats_text: String::new(),
            stats_widest: String::new(),
            activity: None,
            now_ms: 0,
            clock_text: "20:00".to_string(),
            date_text: String::new(),
            date_week: Vec::new(),
            utc_offset_s: 0,
            ram_usage_pct: 42,
            volume_pct: 0,
            muted: false,
            mic_muted: false,
            audio_available: false,
            mic_available: false,
            app_volumes: Vec::new(),
            audio_outputs: Vec::new(),
            audio_inputs: Vec::new(),
            devices: Vec::new(),
            audio_menu: None,
            agenda: Vec::new(),
            today: 0,
            agenda_day: 0,
            wifi_name: None,
            wifi_connected: None,
            wired_connected: None,
            internet: None,
            bluetooth_on: None,
            night_light_on: None,
            control_error: None,
            usb_drives_count: 0,
            weather: None,
            weather_error: None,
            weather_day: 0,
            timers: Default::default(),
            fahrenheit: false,
            next_countdown_text: None,
            media_title: None,
            active_lyric_line: None,
            pending_permission: None,
            permission_waiting: 0,
            claude_quota: QuotaStatus::new(AiProviderKind::ClaudeCode),
            codex_quota: QuotaStatus::new(AiProviderKind::Codex),
            opencode_quota: QuotaStatus::new(AiProviderKind::OpenCodeGo),
            last_chat_reply: None,
            chat: Default::default(),
            usage: Vec::new(),
            media: None,
            power: Default::default(),
            power_confirm: None,
            hibernate_allowed: true,
            updates_waiting: false,
            control_editing: false,
            control_drag: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_status_emits_80_95_and_single_native_reset_notification() {
        let mut quota = QuotaStatus::new(AiProviderKind::ClaudeCode);
        assert_eq!(
            quota.update_reading(82.0, Some(2000), 1000),
            Some(QuotaAlertEvent::Threshold80(AiProviderKind::ClaudeCode))
        );
        // Subsequent poll at 84% does not re-trigger 80% warning
        assert_eq!(quota.update_reading(84.0, Some(2000), 1100), None);
        assert_eq!(
            quota.update_reading(96.0, Some(2000), 1200),
            Some(QuotaAlertEvent::Threshold95(AiProviderKind::ClaudeCode))
        );
        // When reset_at (2000) is reached and usage drops, fire native "Claude de volta!" once
        assert_eq!(
            quota.update_reading(0.0, Some(2000 + 18000), 2001),
            Some(QuotaAlertEvent::QuotaResetReady {
                provider: AiProviderKind::ClaudeCode,
                title: "Claude de volta!".to_string(),
            })
        );
        // Next poll in the new window does not repeat the reset alert
        assert_eq!(quota.update_reading(2.0, Some(2000 + 18000), 2060), None);
    }
}

/// What the network control shows, as mac-island's Network control: a connected Wi-Fi with its
/// name, else the cable, else nothing connected. `alert` when Windows has no internet.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkTile {
    pub icon: crate::icons::Icon,
    pub title: String,
    pub subtitle: String,
    /// Connected with internet: lit like a control that's on.
    pub lit: bool,
    pub alert: bool,
}

impl IslandState {
    pub fn network_tile(&self) -> NetworkTile {
        use crate::i18n::tr;
        use crate::icons::Icon;
        let offline = self.internet == Some(false);
        let state = |connected: &str| if offline { tr("control.no_internet") } else { connected }.to_owned();
        let tile = |icon, title: &str, subtitle: String, lit, alert| NetworkTile { icon, title: title.to_owned(), subtitle, lit, alert };
        if self.wifi_connected == Some(true) {
            let name = self.wifi_name.as_deref().unwrap_or(tr("control.connected"));
            tile(Icon::Wifi, ControlTile::Wifi.label(), state(name), !offline, offline)
        } else if self.wired_connected == Some(true) {
            tile(Icon::Ethernet, tr("control.ethernet"), state(tr("control.connected")), !offline, offline)
        } else if self.wired_connected == Some(false) {
            tile(Icon::NoInternet, tr("control.network"), tr("control.disconnected").to_owned(), false, true)
        } else {
            // Unread yet: as before, Wi-Fi and its settings.
            let sub = self.wifi_name.as_deref().unwrap_or(tr("control.settings")).to_owned();
            tile(Icon::Wifi, ControlTile::Wifi.label(), sub, self.wifi_connected == Some(true), false)
        }
    }
}

#[cfg(test)]
mod network_tile_tests {
    use super::*;
    use crate::i18n::tr;
    use crate::icons::Icon;

    #[test]
    fn the_network_control_shows_wifi_else_the_cable_and_warns_without_internet() {
        let mut s = IslandState::default();
        s.wired_connected = Some(true);
        s.internet = Some(true);
        let t = s.network_tile();
        assert_eq!((t.icon, t.title.as_str(), t.subtitle.as_str(), t.lit, t.alert), (Icon::Ethernet, tr("control.ethernet"), tr("control.connected"), true, false));
        s.internet = Some(false);
        let t = s.network_tile();
        assert_eq!((t.subtitle.as_str(), t.lit, t.alert), (tr("control.no_internet"), false, true));
        // A connected Wi-Fi comes first, with its name.
        (s.wifi_connected, s.wifi_name, s.internet) = (Some(true), Some("Casa".into()), Some(true));
        let t = s.network_tile();
        assert_eq!((t.icon, t.subtitle.as_str(), t.alert), (Icon::Wifi, "Casa", false));
        // Nothing connected.
        (s.wifi_connected, s.wired_connected) = (Some(false), Some(false));
        let t = s.network_tile();
        assert_eq!((t.icon, t.title.as_str(), t.subtitle.as_str(), t.alert), (Icon::NoInternet, tr("control.network"), tr("control.disconnected"), true));
    }
}
