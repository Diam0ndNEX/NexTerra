use nexterra_core::{land::Kind, world::World};
#[test]
fn a_new_world_has_one_tribe_on_land() {
    for seed in 1..=10 {
        let w = World::new(seed);
        let homes: Vec<usize> = (0..w.bands.len()).filter(|&i| w.bands[i].people() > 0).collect();
        assert!((2..=4).contains(&homes.len()));
        assert!(homes.iter().all(|&i| w.land[i].kind != Kind::Water));
        assert_eq!(w.people(), 125 * homes.len() as i64);
        assert!(w.balanced());
    }
}
#[test]
fn every_person_and_every_food_unit_is_accounted_for() {
    for seed in 1..=5 {
        let mut w = World::new(seed);
        for _ in 0..52 * 30 {
            w.step();
            assert!(w.balanced(), "books wrong at tick {}", w.tick);
            assert!(w.wild.iter().all(|&f| f >= 0));
            assert!(w.bands.iter().all(|b| b.children >= 0 && b.adults >= 0 && b.old >= 0 && b.store >= 0 && (0..=1000).contains(&b.hunger)));
        }
        assert!(w.ledger.births > 0 && w.ledger.deaths > 0 && w.ledger.gathered > 0 && w.ledger.eaten > 0 && w.ledger.spoiled > 0);
    }
}
#[test]
fn same_seed_gives_the_same_history() {
    let run = |seed| { let mut w = World::new(seed); for _ in 0..1040 { w.step(); } w.hash() };
    assert_eq!(run(3), run(3));
    assert_ne!(run(3), run(4));
}
