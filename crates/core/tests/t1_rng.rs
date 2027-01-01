use nexterra_core::rng::{between, chance_count, draw};
#[test]
fn draw_matches_known_values() {
    assert_eq!(draw(0, 0, 0, 0), 0);
    assert_eq!(draw(1, 2, 3, 4), 7757094168233479661);
    assert_eq!(draw(42, 10, 5199, 499), 13334311524091547972);
}
#[test]
fn between_includes_both_ends() {
    assert_eq!(between(0, -5, 5), -5);
    assert_eq!(between(10, -5, 5), 5);
    assert_eq!(between(11, -5, 5), -5);
}
#[test]
fn chance_count_is_fair_and_never_too_big() {
    assert_eq!(chance_count(0, 500_000, 0), 0);
    assert_eq!(chance_count(3, 500_000, 499_999), 2);
    assert_eq!(chance_count(3, 500_000, 500_000), 1);
    assert_eq!(chance_count(10, 5_000_000, 0), 10);
    let total: i64 = (0..100_000).map(|i| chance_count(65, 2300, draw(7, 1, i, 0))).sum();
    assert!((14_400..=15_500).contains(&total), "total was {total}, expected about 14950");
}
