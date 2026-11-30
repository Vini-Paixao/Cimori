//! Native Cimori shell and shared view components. This is the real tiny-skia UI.
use isle_core::i18n::{tr, trf};
use super::*;
use crate::layout::BODY as CONTENT;
#[path = "ai_view.rs"]
mod ai_view;
#[path = "daily_view.rs"]
mod daily_view;
#[path = "system_view.rs"]
mod system_view;

impl PillRenderer {
    pub(super) fn hover_feedback(&mut self, canvas: f32, w: f32, h: f32, y: f32, s: &IslandState, cfg: &IsleConfig) {
        if !matches!(s.mode, PillMode::Expanded(_)) {
            return;
        }
        let Some((px, py)) = self.pointer else { return };
        let Some(hb) = compute_hitboxes(canvas, w, h, y, s)
            .into_iter()
            .find(|b| b.contains(px, py))
        else {
            return;
        };
        if s.ui.hover_highlight {
            self.round(
                hb.x, hb.y, hb.w, hb.h, 9.,
                Color::from_rgba8(245, 241, 235, if self.pressed { 26 } else { 12 }),
            );
        }
        if !s.ui.tooltips { return; }
        let title = match hb.action {
            UiAction::SwitchTab(t) => t.label().to_owned(),
            UiAction::AiOpen => tr("tip.assistant").into(),
            UiAction::ToggleCollapse if cfg.ui.arrow_pins && cfg.auto_hide => tr(if s.arrow_pinned { "tip.unpin" } else { "tip.pin" }).into(),
            UiAction::ToggleCollapse => tr("tip.collapse").into(),
            UiAction::OpenSettings => tr("tip.settings").into(),
            UiAction::ToggleMic => tr(if s.mic_muted { "tip.mic_on" } else { "tip.mic_off" }).into(),
            UiAction::ToggleMute => tr(if s.muted { "tip.sound_on" } else { "tip.sound_off" }).into(),
            UiAction::OpenMixer => tr("tip.mixer").into(),
            UiAction::SetInput(..) | UiAction::SetOutput(..) => return,
            UiAction::AudioMenu(input) => tr(if input { "tip.mic_menu" } else { "tip.output_menu" }).into(),
            UiAction::OpenPower => tr("tip.power").into(),
            UiAction::ControlRemove(t) => trf("tip.remove_tile", &[("name", &t.label())]),
            UiAction::ControlAdd(t) => trf("tip.add_tile", &[("name", &t.label())]),
            UiAction::Control(t) if hb.h < 50. => t.label().to_owned(),
            UiAction::AiNew => tr("tip.new_chat").into(),
            UiAction::AiBack => tr("tip.back").into(),
            UiAction::AiSend => tr("tip.send").into(),
            UiAction::AiStop => tr("tip.stop").into(),
            UiAction::AiScroll(n) => tr(if n > 0 { "tip.older" } else { "tip.newer" }).into(),
            UiAction::ClearNotifications => tr("tip.clear_all").into(),
            UiAction::SendReply => tr("tip.send_reply").into(),
            UiAction::ReplyNotification(..) => tr("tip.reply").into(),
            UiAction::CopyCode(..) => return,
            UiAction::TrayClick(i, _) => s.tray[i].display_name.clone(),
            UiAction::Timer(crate::pages::TimerAction::Reset) => tr("tip.reset").into(),
            UiAction::PinLyrics => tr(if s.lyrics_pinned { "tip.unpin_lyrics" } else { "tip.pin_lyrics" }).into(),
            UiAction::Media(k) => tr(match k {
                MediaKey::Previous => "tip.previous",
                MediaKey::Next => "tip.next",
                MediaKey::Shuffle => "tip.shuffle",
                MediaKey::Repeat => "tip.repeat",
                _ => {
                    if s.media.as_ref().is_some_and(|m| m.playing) {
                        "tip.pause"
                    } else {
                        "tip.play"
                    }
                }
            })
            .into(),
            _ => return,
        };
        let title = self.text.ellipsize(&title, w - 60., 10., Weight::Medium);
        let tw = self.text.width(&title, 10., Weight::Medium) + 18.;
        let left = (hb.x + hb.w / 2. - tw / 2.)
            .clamp((canvas - w) / 2. + 10., (canvas + w) / 2. - tw - 10.);
        let ty = if hb.y + hb.h + 31. < y + h {
            hb.y + hb.h + 6.
        } else {
            hb.y - 29.
        };
        self.round(left, ty, tw, 23., 7., ink());
        self.label(&title, left + 9., ty + 5., 10., Weight::Medium, white());
    }
    pub(super) fn centered_label(
        &mut self,
        text: &str,
        cx: f32,
        y: f32,
        size: f32,
        weight: Weight,
        color: Color,
    ) {
        let w = self.text.width(text, size, weight);
        self.label(text, cx - w / 2., y, size, weight, color);
    }
    pub(super) fn clipped_label(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        width: f32,
        size: f32,
        weight: Weight,
        color: Color,
    ) {
        let text = self.text.ellipsize(text, width.max(0.), size, weight);
        self.label(&text, x, y, size, weight, color);
    }
    pub(super) fn subtle_line(&mut self, x: f32, y: f32, w: f32) {
        self.round(x, y, w, 1., 0.5, line());
    }
    /// A control center menu's button: its icon, what is in use, and a chevron when there is a list.
    pub(super) fn picker(&mut self, hb: &crate::pages::HitBox, icon: Icon, name: &str, open: bool, list: bool) {
        self.round(hb.x, hb.y, hb.w, hb.h, 9., if open { tint() } else { surface() });
        self.ui_icon(icon, hb.x + 16., hb.y + hb.h / 2., 13., if open { accent() } else { white() });
        let room = hb.w - 34. - if list { 22. } else { 8. };
        let name = self.text.ellipsize(name, room, 11., Weight::Medium);
        self.label(&name, hb.x + 30., centered_top(hb.y, hb.h, 11.), 11., Weight::Medium, white());
        if list {
            self.ui_icon(if open { Icon::Up } else { Icon::Down }, hb.x + hb.w - 15., hb.y + hb.h / 2., 11., muted());
        }
    }
    /// A notification's "Copiar código" (mac-island 3.4.0), "Copiado" for a moment after a click.
    pub(super) fn code_chip(&mut self, hb: &crate::pages::HitBox, copied: bool) {
        let color = if copied { accent() } else { white() };
        self.round(hb.x, hb.y, hb.w, hb.h, hb.h / 2., if copied { tint() } else { surface() });
        self.ui_icon(Icon::Clipboard, hb.x + 15., hb.y + hb.h / 2., 12., color);
        let label = tr(if copied { "notices.code_copied" } else { "notices.copy_code" });
        let label = self.text.ellipsize(label, hb.w - 34., 11., Weight::Medium);
        self.label(&label, hb.x + 27., centered_top(hb.y, hb.h, 11.), 11., Weight::Medium, color);
    }
    /// A wireless device's battery: its name and level, red at 20% or less, lit while it charges.
    pub(super) fn battery_chip(&mut self, hb: &crate::pages::HitBox, device: &isle_core::state::DeviceBattery) {
        let color = if device.charging { accent() } else if device.percent <= 20 { Color::from_rgba8(255, 69, 58, 255) } else { muted() };
        self.round(hb.x, hb.y, hb.w, hb.h, 8., surface());
        let icon = match device.kind { isle_core::state::DeviceKind::Mouse => Icon::Mouse, isle_core::state::DeviceKind::Headset => Icon::Headphones };
        self.ui_icon(icon, hb.x + 14., hb.y + hb.h / 2., 12., if device.charging || device.percent <= 20 { color } else { white() });
        let level = format!("{}%", device.percent);
        let level_w = self.text.width(&level, 10., Weight::Semibold);
        self.label(&level, hb.x + hb.w - 9. - level_w, centered_top(hb.y, hb.h, 10.), 10., Weight::Semibold, color);
        let name = self.text.ellipsize(&device.name, hb.w - 40. - level_w, 10., Weight::Medium);
        self.label(&name, hb.x + 26., centered_top(hb.y, hb.h, 10.), 10., Weight::Medium, white());
    }
    pub(super) fn action_icon(&mut self, hb: &crate::pages::HitBox, icon: Icon, selected: bool) {
        self.round(
            hb.x,
            hb.y,
            hb.w,
            hb.h,
            10.,
            if selected { tint() } else { surface() },
        );
        self.ui_icon(
            icon,
            hb.x + hb.w / 2.,
            hb.y + hb.h / 2.,
            17.,
            if selected { accent() } else { white() },
        );
    }
    pub(super) fn empty_state(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        title: &str,
        detail: &str,
        icon: Icon,
    ) {
        self.ui_icon(icon, x + w / 2., y + 42., 34., accent());
        self.centered_label(title, x + w / 2., y + 76., 17., Weight::Medium, white());
        for (i, l) in self
            .text
            .wrap(detail, w - 64., 12., Weight::Regular, 3)
            .iter()
            .enumerate()
        {
            self.centered_label(
                l,
                x + w / 2.,
                y + 106. + i as f32 * 18.,
                12.,
                Weight::Regular,
                muted(),
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_expanded(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        canvas: f32,
        active: TabPage,
        state: &IslandState,
        _cfg: &IsleConfig,
    ) {
        // Port of ExpandedView._buildHeader (isle), one row: the tabs, then the music's bars, the mascot
        // (the assistant, isle's ✦), the usage rings, the date, the time in bold, the gear, Cimori's arrow.
        let head = crate::layout::header(x, y, w, state);
        let row_y = y + crate::layout::HEAD_Y;
        let mid = row_y + crate::layout::HEAD_H / 2.;
        if let Some(b) = &head.bars {
            // mac-island's playing bars: four, rising and falling out of step.
            // Seconds within the hour: the Unix ms as an f32 moved only every ~131 s, freezing the bars.
            let t = state.now_ms.rem_euclid(3_600_000) as f32 / 1000.;
            for i in 0..4 {
                let k = i as f32;
                let level = 0.35 + 0.65 * (0.5 + 0.5 * (t * (5.1 + k * 1.7) + k * 1.9).sin()).powf(1.4);
                let bh = 4. + 10. * if crate::window::animations_enabled() { level } else { 0.6 };
                self.round(b.x + 4. + k * 4.5, mid + 7. - bh, 3., bh, 1.5, accent());
            }
        }
        if let Some(m) = &head.mascot {
            let mood = if state.chat.error.is_some() { Mood::Error }
                else if state.chat.busy { Mood::Thinking } else { Mood::Ready };
            let size = 22.;
            self.avatar(m.x + (m.w - size) / 2., mid - size / 2., size, mood);
        }
        for (hb, id, pct) in &head.rings {
            let color = if id == "codex" { Color::from_rgba8(255, 255, 255, 220) } else { accent() };
            self.ring(hb.x + hb.w / 2., mid, 7.5, (*pct as f32 / 100.).clamp(0., 1.), color, 3.);
        }
        self.label(&state.date_text, head.date_x, centered_top(row_y, crate::layout::HEAD_H, 13.), 13., Weight::Regular, Color::from_rgba8(255, 255, 255, 230));
        self.label(&state.clock_text, head.time_x, centered_top(row_y, crate::layout::HEAD_H, 13.), 13., Weight::Semibold, white());
        self.ui_icon(Icon::Up, head.collapse.x + 15., mid, 16., if state.arrow_pinned {accent()} else {muted()});
        self.ui_icon(Icon::Gear, head.gear.x + 15., mid, 15., muted());
        // Port of ExpandedView._syncTabs (isle): the open tab on a pill with its name, the others' icons dimmed
        // (TAB_OPACITY 255 / 140); a red dot on a page with news.
        let open = crate::layout::open_tab(state);
        let nav = crate::layout::navigation(x, y, head.start, &state.modules, open);
        let pad = crate::layout::tab_pad(&nav);
        for hb in &nav {
            let UiAction::SwitchTab(tab) = hb.action else {
                continue;
            };
            let on = Some(tab) == open;
            if on {
                self.round(hb.x, hb.y, hb.w, hb.h, hb.h / 2., Color::from_rgba8(255, 255, 255, 23));
                // Its name only where the row left room for it (`navigation` drops it when crowded).
                if hb.w > 16. + pad * 2. + 1. {
                    self.label(tab.label(), hb.x + pad + 22., centered_top(hb.y, hb.h, 13.), 13., Weight::Semibold, white());
                }
            }
            let icon = match tab {
                TabPage::AiHub => Icon::Gauge,
                TabPage::ControlCenter => Icon::Controls,
                TabPage::CalendarWeather => Icon::Calendar,
                TabPage::Weather => Icon::Sun,
                TabPage::Media => Icon::Music,
                TabPage::Notifications => Icon::Bell,
                TabPage::Timer => Icon::Timer,
                TabPage::Tray => Icon::Tray,
                TabPage::Clipboard => Icon::Clipboard,
                TabPage::Shelf => Icon::Folder,
                TabPage::Usb => Icon::Usb,
                TabPage::Downloads => Icon::Download,
                TabPage::Power => Icon::Power,
            };
            let (cx, cy) = (hb.x + pad + 8., hb.y + hb.h / 2.);
            self.ui_icon(icon, cx, cy, 16., if on { white() } else { Color::from_rgba8(255, 255, 255, 140) });
            if !on && tab == TabPage::Notifications && state.notifications.unread_count() > 0 {
                self.round(cx + 5., cy - 9., 6., 6., 3., Color::from_rgba8(255, 69, 58, 255));
            }
        }
        self.subtle_line(x + 20., y + crate::layout::LINE_Y, w - 40.);
        self.panel_body(canvas,x,y,w,h,active,state);
    }
    pub(super) fn panel_contents(&mut self,canvas:f32,x:f32,y:f32,w:f32,h:f32,active:TabPage,state:&IslandState){
        match active {
            TabPage::AiHub => self.ai_view(x, y, w, h, state),
            TabPage::ControlCenter => self.control_view(canvas, x, y, w, h, state),
            TabPage::Notifications => self.notices_view(canvas, x, y, w, h, state),
            TabPage::Tray => self.tray_view(canvas, x, y, w, h, state),
            TabPage::Media => self.media_view(canvas, x, y, w, h, state),
            TabPage::CalendarWeather => self.agenda_view(canvas, x, y, w, h, state),
            TabPage::Weather => self.weather_view(canvas, x, y, w, h, state),
            TabPage::Timer => self.focus_view(canvas, x, y, w, h, state),
            TabPage::Clipboard | TabPage::Shelf | TabPage::Usb | TabPage::Downloads => {
                self.phase8_view(active, x, y, w, h, &state.phase8, state.now_ms)
            }
            TabPage::Power => self.power_view(canvas, x, y, w, h, state),
        }
    }
}
