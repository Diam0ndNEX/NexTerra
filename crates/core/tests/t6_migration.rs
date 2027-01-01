use nexterra_core::{land::Kind, world::World};
#[test]
fn the_tribe_spreads_over_land_only() {
    let mut w = World::new(2);
    let start = w.bands.iter().filter(|b| b.people() > 0).count();
    for _ in 0..52 * 150 {
        w.step();
        assert!(w.balanced(), "moving people must not create or lose anyone");
        for i in 0..w.bands.len() { assert!(w.bands[i].people() == 0 || w.land[i].kind != Kind::Water); }
    }
    let now = w.bands.iter().filter(|b| b.people() > 0).count();
    assert!(now >= start * 3, "{start} bands became {now}");
}
