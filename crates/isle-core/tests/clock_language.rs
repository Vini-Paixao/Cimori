//! On its own: the language is global, and clock.rs's tests expect pt-BR while they run in parallel.
use isle_core::config::IsleConfig;

#[test]
fn week_variants_follow_language() {
    let t = isle_core::agenda::days_from_civil(2026, 11, 11) * 86_400 + 22 * 3600;
    let c = IsleConfig { clock_weekday_full: true, ..IsleConfig::default() };
    isle_core::i18n::set(isle_core::i18n::resolve("en-US", &[]));
    let v = isle_core::clock::week_variants(t, &c);
    isle_core::i18n::set(isle_core::i18n::resolve("pt-BR", &[]));
    assert!(v.iter().any(|d| d.starts_with("Wednesday")), "{v:?}");
}
