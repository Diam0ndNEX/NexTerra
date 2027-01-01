use nexterra_core::weather::{local_wetness, next_wetness, season};
#[test]
fn season_peaks_in_summer() {
    assert_eq!(season(0), 400);
    assert_eq!(season(26), 1600);
    assert_eq!(season(52), 400);
    assert_eq!(season(13), 1000);
    let year: i64 = (0..52).map(season).sum();
    assert_eq!(year / 52, 1000);
}
#[test]
fn wetness_moves_but_stays_in_range() {
    let (mut w, mut lo, mut hi, mut sum) = (1000, 9999, 0, 0);
    for y in 0..1000 { w = next_wetness(w, 3, y); lo = lo.min(w); hi = hi.max(w); sum += w; }
    assert!(lo >= 400 && hi <= 1500);
    assert!(lo < 750 && hi > 1250, "dry and wet years must both happen: {lo}..{hi}");
    assert!((940..=1060).contains(&(sum / 1000)));
}
#[test]
fn local_wetness_is_local_and_repeatable() {
    assert_eq!(local_wetness(1, 2, 3), local_wetness(1, 2, 3));
    assert!((0..500).all(|r| (800..=1200).contains(&local_wetness(1, 0, r))));
    assert!((1..500).any(|r| local_wetness(1, 0, r) != local_wetness(1, 0, 0)));
}
