// SPDX-License-Identifier: GPL-3.0
// Copyright (C) 2026 caliberda (https://github.com/cesarkali)
// Port of ReadCustomAiUsage from Mac Island & Dock 3.3.0 (islandAiCustom, made by Pedro, #7307): other
// services' limits, read from a JSON file another tool of the user keeps up to date.

use crate::state::{UsageProvider, UsageWindow};
use serde_json::Value;

/// At most this many services a file, this many limits each, and this long a name or label.
const MAX_SERVICES: usize = 8;
const MAX_WINDOWS: usize = 6;
const MAX_TEXT: usize = 64;
/// A file this big at most (MI's ReadFileEnd cap).
pub const MAX_FILE: u64 = 256 * 1024;

/// A time as seconds or milliseconds (MI's AiCustomSeconds), as Unix milliseconds; 0 when it isn't one.
fn when_ms(value: &Value) -> i64 {
    let Some(n) = value.as_f64().filter(|n| n.is_finite() && *n > 0.0) else { return 0 };
    if n < 1e11 { (n * 1000.0) as i64 } else if n < 1e14 { n as i64 } else { 0 }
}

fn short(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

/// The services of one file: one object, a list of them, or `{"providers": [...]}`. Each is
/// `{"name", "windows": [{"label", "used_percentage" (or "used"), "resets_at"}], "pill_name",
/// "updated_at"}`; one without a usable limit is left out. `written_ms` (the file's time) stands
/// for a missing `updated_at`; `file` keeps their ids apart from another file's.
pub fn parse(text: &str, written_ms: i64, file: usize) -> Vec<UsageProvider> {
    let Ok(root) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let items: Vec<&Value> = match &root {
        Value::Array(list) => list.iter().collect(),
        Value::Object(map) => match map.get("providers") {
            Some(Value::Array(list)) => list.iter().collect(),
            _ => vec![&root],
        },
        _ => Vec::new(),
    };
    items.into_iter().filter_map(|item| {
        let name = item.get("name")?.as_str().filter(|n| !n.is_empty())?;
        let windows: Vec<UsageWindow> = item.get("windows")?.as_array()?.iter().filter_map(|w| {
            // (Not NaN either, as Python writes it.)
            let used = w.get("used_percentage").or_else(|| w.get("used"))?.as_f64().filter(|u| *u >= 0.0)?;
            Some(UsageWindow {
                label: short(w.get("label").and_then(Value::as_str).unwrap_or("")),
                percent: used.min(100.0),
                resets_at_ms: w.get("resets_at").map_or(0, when_ms),
            })
        }).take(MAX_WINDOWS).collect();
        if windows.is_empty() { return None; }
        let updated = item.get("updated_at").map_or(0, when_ms);
        Some(UsageProvider {
            id: format!("custom:{file}:{}", short(name)),
            name: short(item.get("pill_name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(name)),
            windows,
            plan: String::new(),
            updated_ms: if updated > 0 { updated } else { written_ms },
            note: String::new(),
        })
    }).take(MAX_SERVICES).collect()
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn one_service_a_list_or_providers() {
        let one = r#"{"name": "Gemini", "pill_name": "Gem", "windows": [{"label": "5h", "used_percentage": 42, "resets_at": 1767225600}]}"#;
        let got = parse(one, 5, 0);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].name.as_str(), got[0].windows[0].percent, got[0].windows[0].resets_at_ms), ("Gem", 42.0, 1_767_225_600_000));
        assert_eq!(got[0].updated_ms, 5, "the file's time without updated_at");
        let list = r#"{"providers": [{"name": "A", "windows": [{"used": 150, "resets_at": 1767225600000}]}, {"name": "B", "windows": []}]}"#;
        let got = parse(list, 0, 1);
        assert_eq!(got.len(), 1, "a service without limits is left out");
        assert_eq!((got[0].windows[0].percent, got[0].windows[0].resets_at_ms), (100.0, 1_767_225_600_000));
        assert_eq!(parse(r#"[{"name": "C", "windows": [{"used": 1}]}]"#, 0, 2)[0].id, "custom:2:C");
        assert!(parse("not json", 0, 0).is_empty());
    }
}
