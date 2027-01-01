use nexterra_core::land::{generate, Kind, REGIONS};
#[test]
fn neighbors_work_both_ways_and_are_sorted() {
    let l = generate(1);
    assert_eq!(l.len(), REGIONS);
    assert_eq!(l[0].neighbors, vec![1, 25]);
    assert_eq!(l[26].neighbors, vec![1, 2, 25, 27, 51, 52]);
    for i in 0..REGIONS {
        assert!(l[i].neighbors.windows(2).all(|w| w[0] < w[1]));
        for &j in &l[i].neighbors { assert!(l[j].neighbors.contains(&i), "{i} and {j}"); }
    }
}
#[test]
fn kinds_have_the_right_share_and_capacity() {
    for seed in 1..=10 {
        let l = generate(seed);
        assert_eq!(l.iter().filter(|r| r.kind == Kind::Water).count(), 150);
        assert_eq!(l.iter().filter(|r| r.kind == Kind::Mountain).count(), 60);
        for r in &l {
            let (lo, hi) = match r.kind { Kind::Water => (0, 0), Kind::Desert => (20, 60), Kind::Mountain => (30, 90), Kind::Grass => (150, 300), Kind::Forest => (200, 400) };
            assert!(r.capacity >= lo && r.capacity <= hi);
        }
    }
}
#[test]
fn same_seed_same_land_other_seed_other_land() {
    assert_eq!(generate(5), generate(5));
    assert_ne!(generate(5), generate(6));
}
#[test]
fn land_matches_the_reference() {
    assert_eq!(generate(1).iter().map(|r| r.capacity).sum::<i64>(), 67732);
}
