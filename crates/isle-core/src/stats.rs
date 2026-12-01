//! The PC's use on the pill (mac-island 3.2–3.4's processor, video and memory items): the figures read
//! and how the pill says them.

/// One reading; a figure Windows didn't give is `None` and left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub cpu: Option<u8>,
    pub gpu: Option<u8>,
    pub ram: Option<u8>,
    /// The processor's temperature in °C, once `TempFilter` let it through.
    pub temp_c: Option<f32>,
}

/// Keeps out a temperature that never changes: some motherboards report a fixed figure (17° all the
/// time, mac-island 3.4's fix #7685). Only once a reading differs from the first does it show, and then
/// it keeps showing.
#[derive(Debug, Default)]
pub struct TempFilter {
    first: Option<f32>,
    moved: bool,
}

impl TempFilter {
    pub fn feed(&mut self, reading: Option<f32>) -> Option<f32> {
        let now = reading?;
        let first = *self.first.get_or_insert(now);
        self.moved |= (now - first).abs() >= 0.5;
        self.moved.then_some(now)
    }
}

fn shown(s: &Stats, fahrenheit: bool, percent: impl Fn(u8) -> String, degrees: impl Fn(f32) -> String) -> String {
    let parts = [("CPU", s.cpu), ("GPU", s.gpu), ("RAM", s.ram)]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| format!("{name} {}%", percent(v))));
    let temp = s.temp_c.map(|c| if fahrenheit { c * 9.0 / 5.0 + 32.0 } else { c }).map(|t| format!("{}°", degrees(t)));
    parts.chain(temp).collect::<Vec<_>>().join("  ")
}

/// "CPU 12%  GPU 30%  RAM 48%  54°" (empty when nothing was read).
pub fn text(s: &Stats, fahrenheit: bool) -> String {
    shown(s, fahrenheit, |v| v.to_string(), |t| format!("{t:.0}"))
}

/// The same with every figure at its widest, the width the pill keeps so it doesn't twitch.
pub fn widest(s: &Stats, fahrenheit: bool) -> String {
    shown(s, fahrenheit, |_| "100".into(), |_| "100".into())
}
