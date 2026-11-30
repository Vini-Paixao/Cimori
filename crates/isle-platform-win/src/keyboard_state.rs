// SPDX-License-Identifier: GPL-3.0
// Copyright (C) 2026 caliberda (https://github.com/cesarkali)
// Mac Island & Dock 3.2–3.4's lock key and keyboard language bubbles (ShowLockKey, the input
// language's bubble): what changed, for the island to say it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyboardEvent {
    CapsLock(bool),
    NumLock(bool),
    /// The keyboard language of the window in front changed, by its name ("Português (Brasil)").
    Language(String),
    /// Ctrl+Tab and the others, taken while the mouse is on the open panel (isle 1.7.0).
    Tab(TabKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabKey { Next, Previous, Nth(usize) }

static PANEL_KEYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the hook takes Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+PgUp/PgDn and Ctrl+1–9 for the island: only
/// while the mouse is on its open panel, so the app in front keeps them otherwise.
pub fn set_panel_keys(on: bool) {
    PANEL_KEYS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Which tab key a key with Ctrl held is (`vk`, Shift held), if any.
pub fn tab_key(vk: u32, shift: bool) -> Option<TabKey> {
    match vk {
        0x09 => Some(if shift { TabKey::Previous } else { TabKey::Next }),
        0x21 => Some(TabKey::Previous),
        0x22 => Some(TabKey::Next),
        0x31..=0x39 => Some(TabKey::Nth((vk - 0x31) as usize)),
        _ => None,
    }
}

/// Watches Caps Lock, Num Lock and the keyboard's language on a thread of its own, for as long as
/// the app runs.
pub fn spawn(on_event: impl Fn(KeyboardEvent) + Send + 'static) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        if let Err(err) = unsafe { win::run(&on_event) } {
            tracing::warn!("teclado: {err:#}");
        }
    });
    #[cfg(not(windows))]
    let _ = on_event;
}

/// A language change worth saying: in the same window as before (switching to an app that keeps
/// another language is not one, as mac-island 3.2's fix #7260), to a new language.
pub fn language_changed(before: (isize, u16), now: (isize, u16)) -> bool {
    before.0 == now.0 && before.1 != now.1 && before.1 != 0 && now.1 != 0
}

#[cfg(windows)]
mod win {
    use super::*;
    use anyhow::Result;
    use std::cell::Cell;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::Globalization::{GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SLOCALIZEDDISPLAYNAME};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, GetKeyboardLayout, VK_CAPITAL, VK_NUMLOCK};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, KBDLLHOOKSTRUCT,
        PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, MSG, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN,
        WM_SYSKEYDOWN, WM_TIMER, LLKHF_UP,
    };

    const LOCK_PRESSED: u32 = WM_APP + 41;
    const TAB_PRESSED: u32 = WM_APP + 42;

    thread_local! {
        static THREAD: Cell<u32> = const { Cell::new(0) };
        /// Caps Lock and Num Lock held down (the hook sees each repeat; a press flips once).
        static HELD: Cell<(bool, bool)> = const { Cell::new((false, false)) };
    }

    /// The hook only notes a press; its toggle is counted on the watcher's thread.
    unsafe extern "system" fn keyboard(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
        if code >= 0 {
            let key = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
            let down = (message.0 as u32 == WM_KEYDOWN || message.0 as u32 == WM_SYSKEYDOWN) && (key.flags.0 & LLKHF_UP.0) == 0;
            let ctrl = || unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) } < 0;
            let shift = || unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) } < 0;
            if PANEL_KEYS.load(std::sync::atomic::Ordering::Relaxed) && ctrl() {
                if let Some(tab) = tab_key(key.vkCode, shift()) {
                    // Taken: the app in front never sees it (its key-up passes, harmless alone).
                    if down {
                        let code = match tab { TabKey::Next => 100, TabKey::Previous => 101, TabKey::Nth(n) => n };
                        let _ = unsafe { PostThreadMessageW(THREAD.with(Cell::get), TAB_PRESSED, WPARAM(code), LPARAM(0)) };
                    }
                    return LRESULT(1);
                }
            }
            let which = match key.vkCode { v if v == VK_CAPITAL.0 as u32 => Some(0), v if v == VK_NUMLOCK.0 as u32 => Some(1), _ => None };
            if let Some(which) = which {
                HELD.with(|held| {
                    let (mut caps, mut num) = held.get();
                    let slot = if which == 0 { &mut caps } else { &mut num };
                    if down && !*slot {
                        let _ = unsafe { PostThreadMessageW(THREAD.with(Cell::get), LOCK_PRESSED, WPARAM(which), LPARAM(0)) };
                    }
                    *slot = down;
                    held.set((caps, num));
                });
            }
        }
        unsafe { CallNextHookEx(None, code, message, data) }
    }

    fn language_name(lang: u16) -> String {
        let mut locale = [0u16; 85];
        let n = unsafe { LCIDToLocaleName(lang as u32, Some(&mut locale), 0) };
        if n <= 0 { return format!("{lang:04X}"); }
        let mut name = [0u16; 128];
        let len = unsafe { GetLocaleInfoEx(windows::core::PCWSTR(locale.as_ptr()), LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut name)) };
        if len <= 1 { return String::from_utf16_lossy(&locale[..n as usize - 1]); }
        String::from_utf16_lossy(&name[..len as usize - 1])
    }

    /// The window in front and its keyboard language.
    fn front_language() -> (isize, u16) {
        unsafe {
            let window = GetForegroundWindow();
            let thread = GetWindowThreadProcessId(window, None);
            (window.0 as isize, (GetKeyboardLayout(thread).0 as usize & 0xFFFF) as u16)
        }
    }

    pub unsafe fn run(on_event: &dyn Fn(KeyboardEvent)) -> Result<()> {
        THREAD.with(|t| t.set(unsafe { GetCurrentThreadId() }));
        // ponytail: the lock keys' state is ours from the first reading, flipped at each press; a key
        // toggled where the hook can't see it (another session) stays off by one until the next press.
        let mut caps = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0;
        let mut num = unsafe { GetKeyState(VK_NUMLOCK.0 as i32) } & 1 != 0;
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), GetModuleHandleW(None)?, 0)? };
        // The language: read twice a second (Windows has no event for another app's change).
        unsafe { SetTimer(None, 0, 500, None) };
        let mut language = front_language();
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            match message.message {
                LOCK_PRESSED if message.wParam.0 == 0 => { caps = !caps; on_event(KeyboardEvent::CapsLock(caps)); }
                LOCK_PRESSED => { num = !num; on_event(KeyboardEvent::NumLock(num)); }
                TAB_PRESSED => on_event(KeyboardEvent::Tab(match message.wParam.0 {
                    100 => TabKey::Next,
                    101 => TabKey::Previous,
                    n => TabKey::Nth(n),
                })),
                WM_TIMER => {
                    let now = front_language();
                    if language_changed(language, now) {
                        on_event(KeyboardEvent::Language(language_name(now.1)));
                    }
                    language = now;
                }
                _ => { unsafe { DispatchMessageW(&message) }; }
            }
        }
        let _ = unsafe { UnhookWindowsHookEx(hook) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{language_changed, tab_key, TabKey};

    #[test]
    fn the_tab_keys() {
        assert_eq!(tab_key(0x09, false), Some(TabKey::Next));
        assert_eq!(tab_key(0x09, true), Some(TabKey::Previous));
        assert_eq!(tab_key(0x31, false), Some(TabKey::Nth(0)));
        assert_eq!(tab_key(0x39, false), Some(TabKey::Nth(8)));
        assert_eq!(tab_key(0x41, false), None, "Ctrl+A stays the app's");
    }

    #[test]
    fn only_a_change_in_the_same_window_is_said() {
        assert!(language_changed((7, 0x0416), (7, 0x0409)), "pt-BR to en-US in the same app");
        assert!(!language_changed((7, 0x0416), (9, 0x0409)), "another app in front, with its own language");
        assert!(!language_changed((7, 0x0416), (7, 0x0416)));
        assert!(!language_changed((7, 0), (7, 0x0409)), "nothing read before");
    }
}
