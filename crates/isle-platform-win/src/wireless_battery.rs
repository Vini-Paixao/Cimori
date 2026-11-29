// SPDX-License-Identifier: GPL-3.0
//! The battery of 2.4 GHz mice on a Compx receiver (USB vendor 0x3554: Redragon's 4K mice, Pulsar,
//! ATK, VXE…), read the way their makers' software does: the "power" command on the receiver's
//! interface 1, answered by the mouse. Protocol as in Linux's hid-pulsar proposal (Nikolas Koesling,
//! 2026, after python-pulsar-mouse-tool): 17-byte reports, ID 0x08, a checksum of 0x55 minus the sum.

pub const COMPX_VENDOR: u16 = 0x3554;
const REPORT_ID: u8 = 0x08;
const CMD_POWER: u8 = 0x04;
pub const REPORT_LEN: usize = 17;

/// A mouse's battery, by its receiver (`key`, the USB product ID: one per receiver).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WirelessBattery {
    pub key: String,
    pub percent: u8,
    pub charging: bool,
}

fn checksum(report: &[u8]) -> u8 {
    0x55u8.wrapping_sub(report[..REPORT_LEN - 1].iter().fold(0u8, |sum, b| sum.wrapping_add(*b)))
}

/// The "power" request: `08 04 00 … 00 49`.
pub fn power_request() -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1] = CMD_POWER;
    report[REPORT_LEN - 1] = checksum(&report);
    report
}

/// Its answer: the level (byte 6, 0–100), charging (byte 7) and the voltage in mV (bytes 8–9, big
/// endian); None for another report or one that doesn't add up.
pub fn parse_power(report: &[u8]) -> Option<(u8, bool, u16)> {
    let ok = report.len() >= REPORT_LEN && report[0] == REPORT_ID && report[1] == CMD_POWER
        && report[REPORT_LEN - 1] == checksum(report) && report[6] <= 100 && report[7] <= 1;
    ok.then(|| (report[6], report[7] == 1, u16::from_be_bytes([report[8], report[9]])))
}

/// Reads the mice on Compx receivers on a thread of its own while `on`: every five minutes, every
/// minute while one doesn't answer (asleep, or away), its last reading kept meanwhile. `on_event` gets
/// them all each round.
pub fn spawn(on: std::sync::Arc<std::sync::atomic::AtomicBool>, on_event: impl Fn(Vec<WirelessBattery>) + Send + 'static) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        let mut known: Vec<WirelessBattery> = Vec::new();
        loop {
            if !on.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_secs(5));
                continue;
            }
            let receivers = win::receivers();
            let mut missing = false;
            let mut now = Vec::new();
            for (key, path) in &receivers {
                match win::read(path) {
                    Some((percent, charging, _)) => now.push(WirelessBattery { key: key.clone(), percent, charging }),
                    None => {
                        missing = true;
                        now.extend(known.iter().find(|b| &b.key == key).cloned());
                    }
                }
            }
            on_event(now.clone());
            known = now;
            std::thread::sleep(std::time::Duration::from_secs(if missing { 60 } else { 300 }));
        }
    });
    #[cfg(not(windows))]
    let _ = (on, on_event);
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW, CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_SUCCESS,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidD_SetOutputReport, HidP_GetCaps, HIDP_CAPS,
        PHIDP_PREPARSED_DATA,
    };
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) { let _ = unsafe { CloseHandle(self.0) }; }
    }

    /// The Compx receivers' command collections (interface 1, 17-byte reports both ways), by their
    /// product ID.
    pub fn receivers() -> Vec<(String, String)> {
        let mut found = Vec::new();
        unsafe {
            let guid = HidD_GetHidGuid();
            let mut size = 0u32;
            if CM_Get_Device_Interface_List_SizeW(&mut size, &guid, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return found;
            }
            let mut list = vec![0u16; size as usize];
            if CM_Get_Device_Interface_ListW(&guid, PCWSTR::null(), &mut list, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return found;
            }
            for path in list.split(|c| *c == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy) {
                let lower = path.to_lowercase();
                let Some(pid) = lower.split("vid_3554&pid_").nth(1).map(|rest| rest.chars().take(4).collect::<String>()) else { continue };
                if !lower.contains("&mi_01") { continue; }
                let Some(handle) = open(&path) else { continue };
                let mut data = PHIDP_PREPARSED_DATA::default();
                if !HidD_GetPreparsedData(handle.0, &mut data).as_bool() { continue; }
                let mut caps = HIDP_CAPS::default();
                let ok = HidP_GetCaps(data, &mut caps).is_ok();
                let _ = HidD_FreePreparsedData(data);
                if ok && caps.InputReportByteLength as usize == REPORT_LEN && caps.OutputReportByteLength as usize == REPORT_LEN {
                    found.push((pid.to_uppercase(), path));
                }
            }
        }
        found
    }

    fn open(path: &str) -> Option<Handle> {
        let handle = unsafe {
            CreateFileW(&HSTRING::from(path), (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE,
                None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None)
        };
        handle.ok().map(Handle)
    }

    /// Sends the power request and waits up to 2.5 s for its answer (a mouse waking up takes a moment)
    /// among the input reports (the maker's software, if open, asks things too). The read is already
    /// waiting, on a handle of its own, as the request goes: the answer comes back at once.
    pub fn read(path: &str) -> Option<(u8, bool, u16)> {
        let reader = open(path)?;
        let event = Handle(unsafe { CreateEventW(None, true, false, None) }.ok()?);
        let mut sent = false;
        let until = std::time::Instant::now() + std::time::Duration::from_millis(2500);
        while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
            let mut report = [0u8; REPORT_LEN];
            let mut overlapped = OVERLAPPED { hEvent: event.0, ..Default::default() };
            let mut got = 0u32;
            unsafe {
                let _ = ReadFile(reader.0, Some(&mut report), None, Some(&mut overlapped));
                if !sent {
                    sent = true;
                    let writer = open(path)?;
                    let mut request = power_request();
                    if !HidD_SetOutputReport(writer.0, request.as_mut_ptr().cast(), REPORT_LEN as u32).as_bool() {
                        let _ = CancelIoEx(reader.0, Some(&overlapped));
                        let _ = GetOverlappedResult(reader.0, &overlapped, &mut got, true);
                        return None;
                    }
                }
                let handle = &reader;
                if WaitForSingleObject(event.0, left.as_millis() as u32) != WAIT_OBJECT_0 {
                    let _ = CancelIoEx(handle.0, Some(&overlapped));
                    let _ = GetOverlappedResult(handle.0, &overlapped, &mut got, true);
                    return None;
                }
                if GetOverlappedResult(handle.0, &overlapped, &mut got, false).is_err() { return None; }
            }
            if let Some(reading) = parse_power(&report[..got as usize]) {
                return Some(reading);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_power_request_and_a_real_answer() {
        assert_eq!(power_request(), [0x08, 0x04, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x49]);
        // A Redragon M916-PRO-4K on its receiver (3554:F54F): 35%, not charging, 3762 mV.
        let answer = [0x08, 0x04, 0, 0, 0, 0x02, 0x23, 0x00, 0x0E, 0xB2, 0, 0, 0, 0, 0, 0, 0x64];
        assert_eq!(parse_power(&answer), Some((35, false, 3762)));
        // The status answer, and one with a wrong checksum: not a reading.
        assert_eq!(parse_power(&[0x08, 0x03, 0, 0, 0, 0x01, 0x01, 0x67, 0xC9, 0x0F, 0, 0, 0, 0, 0, 0, 0x09]), None);
        let mut broken = answer;
        broken[16] = 0x65;
        assert_eq!(parse_power(&broken), None);
    }

    /// On a PC with a Compx receiver: `cargo test -p isle-platform-win reads_a_real_mouse -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn reads_a_real_mouse() {
        let receivers = win::receivers();
        assert!(!receivers.is_empty(), "no Compx receiver");
        for (key, path) in receivers {
            println!("{key}: {:?}", (0..3).find_map(|_| win::read(&path)));
        }
    }
}
