use nexterra_core::world::World;
#[test]
fn ten_tribes_live_a_thousand_years() {
    let mut alive = 0;
    let mut crashes = 0;
    for seed in 1..=10 {
        let mut w = World::new(seed);
        let room: i64 = w.land.iter().map(|r| r.capacity).sum();
        let (mut peak, mut crashed) = (w.people(), false);
        for _ in 0..1000 {
            for _ in 0..52 { w.step(); }
            assert!(w.balanced());
            let p = w.people();
            peak = peak.max(p);
            crashed |= p * 100 < peak * 80;
        }
        println!("seed {seed}: {} people, fingerprint {:016x}", w.people(), w.hash());
        assert!(w.people() < room * 2, "too many people for the land");
        alive += (w.people() > 500) as u32;
        crashes += crashed as u32;
    }
    assert!(alive >= 9, "only {alive} of 10 tribes survived");
    assert!(crashes >= 7, "only {crashes} of 10 worlds had a real crash");
}
