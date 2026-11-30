use isle_core::state::ActivityKind::*;
use isle_core::system_notices::*;

fn snap(b: Option<(u8, bool)>) -> SystemSnapshot {
    SystemSnapshot { battery: b, ..Default::default() }
}

#[test]
fn first_snapshot_is_silent() {
    assert!(diff(None, &snap(Some((5, false))), &mut None).is_empty());
}

#[test]
fn charger_and_low_battery() {
    let mut w = None;
    let n = diff(Some(&snap(Some((80, false)))), &snap(Some((80, true))), &mut w);
    assert_eq!((n[0].kind, n[0].text.as_str(), n[0].percent), (Charger, "80%", Some(80)));
    let n = diff(Some(&snap(Some((21, false)))), &snap(Some((20, false))), &mut w);
    assert_eq!(n[0].kind, LowBattery);
    assert!(diff(Some(&snap(Some((20, false)))), &snap(Some((19, false))), &mut w).is_empty());
    diff(Some(&snap(Some((19, false)))), &snap(Some((19, true))), &mut w);
    assert_eq!(w, None, "o carregador zera os níveis já avisados");
}

#[test]
fn no_battery_no_notice() {
    assert!(diff(Some(&snap(None)), &snap(None), &mut None).is_empty());
}

#[test]
fn quiet_and_desktop() {
    let a = SystemSnapshot { quiet: Some(false), desktop: Some(VirtualDesktop { id: "A".into(), index: 0, name: None }), ..Default::default() };
    let b = SystemSnapshot { quiet: Some(true), desktop: Some(VirtualDesktop { id: "B".into(), index: 1, name: None }), ..Default::default() };
    let n = diff(Some(&a), &b, &mut None);
    assert!(n.iter().any(|n| n.kind == DoNotDisturb && n.text == "Ligado"));
    assert!(n.iter().any(|n| n.kind == Desktop && n.title == "Área de trabalho 2"));
    let named = SystemSnapshot { desktop: Some(VirtualDesktop { id: "C".into(), index: 2, name: Some("Jogos".into()) }), ..b.clone() };
    assert_eq!(diff(Some(&b), &named, &mut None)[0].title, "Jogos");
}
