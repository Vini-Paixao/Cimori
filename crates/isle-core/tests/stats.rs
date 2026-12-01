use isle_core::stats::*;

#[test]
fn text_and_widest() {
    let s = Stats { cpu: Some(12), gpu: Some(30), ram: Some(48), temp_c: Some(54.4) };
    assert_eq!(text(&s, false), "CPU 12%  GPU 30%  RAM 48%  54°");
    assert_eq!(widest(&s, false), "CPU 100%  GPU 100%  RAM 100%  100°");
    assert_eq!(text(&s, true), "CPU 12%  GPU 30%  RAM 48%  130°");
}

#[test]
fn text_drops_missing() {
    assert_eq!(text(&Stats { cpu: Some(5), ram: Some(40), ..Default::default() }, false), "CPU 5%  RAM 40%");
    assert_eq!(text(&Stats::default(), false), "");
}

#[test]
fn fixed_temperature_never_shows() {
    let mut f = TempFilter::default();
    assert_eq!(f.feed(Some(17.0)), None);
    assert_eq!(f.feed(Some(17.0)), None);
    assert_eq!(f.feed(Some(18.0)), Some(18.0));
    assert_eq!(f.feed(Some(18.0)), Some(18.0)); // depois de mudar uma vez, fica
    assert_eq!(f.feed(None), None);
}
