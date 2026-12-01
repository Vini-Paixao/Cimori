//! System notices read off the UI thread. Quiet hours follows Mac Island 3.4's
//! DoNotDisturbChosen, with IsDoNotDisturbOn as a fallback.

use isle_core::system_notices::{SystemSnapshot, VirtualDesktop};
use windows_core::GUID;

fn guid_text(bytes: &[u8; 16]) -> String {
    let id = GUID::from_values(
        u32::from_le_bytes(bytes[..4].try_into().unwrap()),
        u16::from_le_bytes(bytes[4..6].try_into().unwrap()),
        u16::from_le_bytes(bytes[6..8].try_into().unwrap()),
        bytes[8..].try_into().unwrap(),
    );
    format!("{{{id:?}}}")
}

pub fn desktop_from(
    ids: &[u8],
    current: &[u8],
    name_of: impl Fn(&str) -> Option<String>,
) -> Option<VirtualDesktop> {
    let current = current.try_into().ok()?;
    let index = ids.chunks_exact(16).position(|id| id == current)?;
    let id = guid_text(current);
    let name = name_of(&id);
    Some(VirtualDesktop { id, index, name })
}

pub fn spawn(on_event: impl Fn(SystemSnapshot) + Send + 'static) {
    #[cfg(windows)]
    std::thread::spawn(move || win::watch(on_event));
    #[cfg(not(windows))]
    let _ = on_event;
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::{ffi::c_void, thread, time::Duration};
    use windows::{
        core::{s, w, HRESULT, PCWSTR, PWSTR},
        Win32::System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_LOCAL_SERVER,
                COINIT_MULTITHREADED,
            },
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            Registry::{
                RegGetValueW, HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, RRF_RT_REG_BINARY,
                RRF_RT_REG_SZ,
            },
        },
    };

    pub(super) fn watch(on_event: impl Fn(SystemSnapshot)) {
        let com_ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
        let wnf = quiet_query();
        let mut last = None;
        loop {
            let chosen = com_ready.then(quiet_chosen).flatten();
            let quiet = chosen.or_else(|| quiet_active(wnf?));
            let snapshot = SystemSnapshot {
                battery: battery(),
                quiet,
                quiet_fallback: chosen.is_none() && quiet.is_some(),
                desktop: desktop(),
            };
            if last.as_ref() != Some(&snapshot) {
                last = Some(snapshot.clone());
                on_event(snapshot);
            }
            thread::sleep(Duration::from_secs(1));
        }
    }

    fn battery() -> Option<(u8, bool)> {
        let mut status = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut status).ok()? };
        (status.BatteryFlag & 128 == 0 && status.BatteryLifePercent <= 100)
            .then_some((status.BatteryLifePercent, status.ACLineStatus == 1))
    }

    const QUIET_SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);

    #[windows::core::interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
    unsafe trait IQuietHoursSettings: windows::core::IUnknown {
        fn get_user_selected_profile(&self, id: *mut PWSTR) -> HRESULT;
    }

    fn quiet_chosen() -> Option<bool> {
        let settings: IQuietHoursSettings =
            unsafe { CoCreateInstance(&QUIET_SETTINGS, None, CLSCTX_LOCAL_SERVER).ok()? };
        let mut id = PWSTR::null();
        let result = unsafe { settings.get_user_selected_profile(&mut id) };
        let chosen = if result.is_ok() && !id.is_null() {
            unsafe { id.to_string() }
                .ok()
                .map(|id| !id.eq_ignore_ascii_case("Microsoft.QuietHoursProfile.Unrestricted"))
        } else {
            None
        };
        unsafe { CoTaskMemFree(Some(id.0.cast())) };
        chosen
    }

    type QuietQuery = unsafe extern "system" fn(
        *const u64,
        *const c_void,
        *const c_void,
        *mut u32,
        *mut u32,
        *mut u32,
    ) -> i32;

    fn quiet_query() -> Option<QuietQuery> {
        unsafe {
            let module = GetModuleHandleW(w!("ntdll.dll")).ok()?;
            let query = GetProcAddress(module, s!("NtQueryWnfStateData"))?;
            Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                QuietQuery,
            >(query))
        }
    }

    fn quiet_active(query: QuietQuery) -> Option<bool> {
        const ACTIVE_PROFILE_CHANGED: u64 = 0x0D83063EA3BF1C75;
        let mut profile = 0;
        let mut stamp = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            query(
                &ACTIVE_PROFILE_CHANGED,
                std::ptr::null(),
                std::ptr::null(),
                &mut stamp,
                &mut profile,
                &mut size,
            )
        };
        (status >= 0 && size as usize == std::mem::size_of::<u32>()).then_some(profile != 0)
    }

    const DESKTOPS: PCWSTR =
        w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops");

    fn desktop() -> Option<VirtualDesktop> {
        let ids = registry_value(DESKTOPS, w!("VirtualDesktopIDs"), RRF_RT_REG_BINARY)?;
        let current = registry_value(DESKTOPS, w!("CurrentVirtualDesktop"), RRF_RT_REG_BINARY)?;
        desktop_from(&ids, &current, |id| {
            let key: Vec<u16> = format!(
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops\Desktops\{id}"
            )
            .encode_utf16()
            .chain(Some(0))
            .collect();
            let raw = registry_value(PCWSTR(key.as_ptr()), w!("Name"), RRF_RT_REG_SZ)?;
            let name: Vec<u16> = raw
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .take_while(|&unit| unit != 0)
                .collect();
            (!name.is_empty()).then(|| String::from_utf16_lossy(&name))
        })
    }

    fn registry_value(key: PCWSTR, value: PCWSTR, flags: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
        let mut len = 0;
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key,
                value,
                flags,
                None,
                None,
                Some(&mut len),
            )
            .ok()
            .ok()?;
            let mut buf = vec![0; len as usize];
            RegGetValueW(
                HKEY_CURRENT_USER,
                key,
                value,
                flags,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut len),
            )
            .ok()
            .ok()?;
            buf.truncate(len as usize);
            Some(buf)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_by_its_id() {
        let a = [1u8; 16];
        let b = [2u8; 16];
        let ids: Vec<u8> = a.iter().chain(b.iter()).copied().collect();
        let d = desktop_from(&ids, &b, |id| (id == guid_text(&b)).then(|| "Jogos".into())).unwrap();
        assert_eq!((d.index, d.name.as_deref()), (1, Some("Jogos")));
        assert_eq!(d.id, guid_text(&b));
        assert!(desktop_from(&ids, &[9u8; 16], |_| None).is_none());
    }
}
