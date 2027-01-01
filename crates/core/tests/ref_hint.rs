use nexterra_core::world::World;
#[test]
fn reference_population_hint() {
    let mut w = World::new(1);
    for _ in 0..52 * 10 { w.step(); }
    assert_eq!(w.people(), 651, "year 10");
    for _ in 0..52 * 90 { w.step(); }
    assert_eq!(w.people(), 3674, "year 100");
}
