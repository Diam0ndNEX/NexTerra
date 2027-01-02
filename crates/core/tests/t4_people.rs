use nexterra_core::people::Band;
fn band(store: i64) -> Band { Band { children: 40, adults: 60, old: 10, store, hunger: 0, infected: false } }
#[test]
fn need_counts_each_age() {
    assert_eq!(band(0).people(), 110);
    assert_eq!(band(0).need(), 920);
}
#[test]
fn eating_uses_the_store_and_sets_hunger() {
    let mut b = band(1000);
    assert_eq!(b.eat(), 920);
    assert_eq!((b.store, b.hunger), (80, 0));
    assert_eq!(b.eat(), 80);
    assert_eq!((b.store, b.hunger), (0, 228));
    assert_eq!(Band::default().eat(), 0);
}
#[test]
fn growing_keeps_the_books_right() {
    let mut b = band(0);
    for t in 0..2000 {
        let before = b.people();
        let c = b.grow(9, t, 3);
        assert_eq!(b.people(), before + c.births - c.deaths);
        assert!(b.children >= 0 && b.adults >= 0 && b.old >= 0);
    }
}
#[test]
fn fed_people_grow_and_starving_people_shrink() {
    let run = |hunger| (0..20u64).map(|s| { let mut b = Band { hunger, ..band(0) }; for t in 0..1040 { b.grow(s, t, 1); } b.people() }).sum::<i64>();
    let (fed, starving) = (run(0), run(800));
    assert!(fed > 20 * 120, "fed: {fed}");
    assert!(starving < 20 * 20, "starving: {starving}");
}