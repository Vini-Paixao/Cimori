//! The PC's use for the pill (mac-island 3.2–3.4's processor, video and memory items), read every two
//! seconds while the item is on the pill: the processor from GetSystemTimes, the memory from
//! GlobalMemoryStatusEx, the video card and the processor's temperature from Windows' performance
//! counters (no driver, no administrator), as mac-island does.
use isle_core::stats::Stats;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(2);

/// Reads on a thread of its own while `on` holds; each reading that changed goes to `on_event`.
pub fn spawn(on: Arc<AtomicBool>, on_event: impl Fn(Stats) + Send + 'static) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        let mut reader = None;
        let mut last = None;
        loop {
            std::thread::sleep(EVERY);
            if !on.load(Ordering::Relaxed) {
                // (Off: the counters closed, read afresh when it comes back.)
                reader = None;
                last = None;
                continue;
            }
            let now = reader.get_or_insert_with(win::Reader::new).read();
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                on_event(now);
            }
        }
    });
    #[cfg(not(windows))]
    let _ = (on, on_event);
}

#[cfg(windows)]
mod win {
    use isle_core::stats::{Stats, TempFilter};
    use windows::core::w;
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
        PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA,
    };
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::GetSystemTimes;

    pub struct Reader {
        query: isize,
        gpu: Option<isize>,
        thermal: Option<isize>,
        times: Option<(u64, u64)>,
        temp: TempFilter,
    }

    fn ticks(t: FILETIME) -> u64 {
        (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
    }

    impl Reader {
        pub fn new() -> Self {
            let mut query = 0;
            let _ = unsafe { PdhOpenQueryW(None, 0, &mut query) };
            let add = |path| unsafe {
                let mut counter = 0;
                (query != 0 && PdhAddEnglishCounterW(query, path, 0, &mut counter) == 0).then_some(counter)
            };
            let gpu = add(w!(r"\GPU Engine(*engtype_3D)\Utilization Percentage"));
            let thermal = add(w!(r"\Thermal Zone Information(*)\Temperature"));
            if query != 0 {
                unsafe { PdhCollectQueryData(query) };
            }
            let mut reader = Self { query, gpu, thermal, times: None, temp: TempFilter::default() };
            // (A first sample, so the first reading already has the processor.)
            let _ = reader.cpu();
            reader
        }

        /// Every instance's value of a counter with a wildcard (none: `None`).
        fn values(counter: Option<isize>) -> Option<Vec<f64>> {
            let counter = counter?;
            let (mut size, mut count) = (0u32, 0u32);
            if unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) } != PDH_MORE_DATA {
                return None;
            }
            let items = (size as usize).div_ceil(std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
            let mut buffer = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); items.max(1)];
            if unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buffer.as_mut_ptr())) } != 0 {
                return None;
            }
            let values = buffer[..count as usize]
                .iter()
                .filter(|item| item.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA)
                .map(|item| unsafe { item.FmtValue.Anonymous.doubleValue })
                .collect::<Vec<_>>();
            (!values.is_empty()).then_some(values)
        }

        fn cpu(&mut self) -> Option<u8> {
            let (mut idle, mut kernel, mut user) = Default::default();
            unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
            // (Kernel time counts the idle time too.)
            let now = (ticks(idle), ticks(kernel) + ticks(user));
            let (was_idle, was_total) = self.times.replace(now)?;
            let total = now.1.saturating_sub(was_total);
            (total > 0).then(|| (100 - now.0.saturating_sub(was_idle) * 100 / total).min(100) as u8)
        }

        pub fn read(&mut self) -> Stats {
            if self.query != 0 {
                unsafe { PdhCollectQueryData(self.query) };
            }
            let mut memory = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            let ram = unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok().then_some(memory.dwMemoryLoad.min(100) as u8);
            // The 3D engines of every app add up to the card's use (mac-island's GPU item).
            let gpu = Self::values(self.gpu).map(|v| v.iter().sum::<f64>().clamp(0.0, 100.0).round() as u8);
            // Kelvin; the hottest zone. Zero or less reads as none.
            let kelvin = Self::values(self.thermal).and_then(|v| v.into_iter().reduce(f64::max)).filter(|k| *k > 0.0);
            let temp_c = self.temp.feed(kelvin.map(|k| (k - 273.15) as f32));
            Stats { cpu: self.cpu(), gpu, ram, temp_c }
        }
    }

    impl Drop for Reader {
        fn drop(&mut self) {
            if self.query != 0 {
                unsafe { PdhCloseQuery(self.query) };
            }
        }
    }
}
