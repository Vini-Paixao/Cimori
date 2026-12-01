use isle_core::neon::*;

#[test]
fn presets() {
    assert_eq!(palette(0, (0, 0, 0))[0], (143, 97, 255));
    assert_eq!(palette(9, (0, 0, 0)), palette(4, (0, 0, 0)), "fora da lista: a última pronta");
}

#[test]
fn own_color() {
    let p = palette(OWN, (255, 0, 0));
    assert_eq!(p[1], (255, 0, 0));
    assert_eq!(p[0], (255, 0, 170));
    assert_eq!(p[3], (89, 255, 255));
}

#[test]
fn phase_moves_with_speed() {
    use isle_core::neon::neon_phase;
    assert_eq!(neon_phase(0, 50), 0.0);
    assert!(neon_phase(1000, 100) > neon_phase(1000, 50));
    assert!((0.0..1.0).contains(&neon_phase(123_456, 50)));
}
