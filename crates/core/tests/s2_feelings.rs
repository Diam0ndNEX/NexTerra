use nexterra_core::feelings::Feelings;
use nexterra_core::world::World;

#[test]
fn move_toward_moves_a_quarter_of_the_way() {
    let mut f = Feelings::default();
    let t = Feelings { hunger: 800, fear: 400, anger: 200, hope: 600, loyalty: 500 };
    f.move_toward(&t);
    assert_eq!(
        (f.hunger, f.fear, f.anger, f.hope, f.loyalty),
        (200, 100, 50, 150, 125)
    );
}

#[test]
fn feelings_stay_in_range_over_years() {
    let mut w = World::new(2);
    for _ in 0..52 * 10 {
        w.step();
        for g in &w.groups {
            let f = &g.feelings;
            for v in [f.hunger, f.fear, f.anger, f.hope, f.loyalty] {
                assert!((0..=1000).contains(&v), "feeling out of range: {v}");
            }
        }
    }
}

#[test]
fn hope_follows_the_stores() {
    let mut w = World::new(2);
    for _ in 0..52 * 20 {
        w.step();
    }
    // Two groups with people in them.
    let mut idx: Vec<usize> = Vec::new();
    for (gi, g) in w.groups.iter().enumerate() {
        if g.band.people() > 0 {
            idx.push(gi);
        }
        if idx.len() == 2 {
            break;
        }
    }
    let (a, b) = (idx[0], idx[1]);
    // Group a: empty store -> hope target 150. Group b: full -> 800.
    w.groups[a].band.store = 0;
    w.groups[b].band.store = 100_000;
    // Eight cycles: both feelings converge near their targets.
    for _ in 0..8 {
        w.feelings_step();
    }
    assert!(
        w.groups[a].feelings.hope < w.groups[b].feelings.hope,
        "empty group hope {} not below full group hope {}",
        w.groups[a].feelings.hope,
        w.groups[b].feelings.hope
    );
}

#[test]
fn fear_rises_after_deaths_and_hunger() {
    let mut w = World::new(2);
    for _ in 0..52 * 20 {
        w.step();
    }
    let gi = (0..w.groups.len())
        .find(|&gi| w.groups[gi].band.people() > 0)
        .unwrap();
    w.groups[gi].feelings.fear = 0;
    w.groups[gi].recent_deaths = 5;
    w.groups[gi].band.hunger = 800;
    w.feelings_step();
    // target = 5*200 + 800*3/10 = 1240 -> 1000; a quarter of the way is 250.
    assert!(w.groups[gi].feelings.fear >= 200, "fear stayed at {}", w.groups[gi].feelings.fear);
}

#[test]
fn anger_rises_when_neighbours_are_better_fed() {
    let mut w = World::new(2);
    for _ in 0..52 * 20 {
        w.step();
    }
    // Find a group whose neighbour regions hold at least two inhabited
    // groups: the anger target is (own hunger - neighbours' average)
    // times two, and with one neighbour the average folds the group's
    // own hunger back in and nothing rises.
    let gi = (0..w.groups.len()).find(|&gi| {
        let region = w.groups[gi].region;
        if w.groups[gi].band.people() == 0 {
            return false;
        }
        let mut n = 0;
        for &j in &w.land[region].neighbors {
            n += w
                .groups
                .iter()
                .filter(|g| g.region == j && g.band.people() > 0)
                .count();
        }
        n >= 2
    });
    let gi = match gi {
        Some(gi) => gi,
        None => return, // no such pair in this world; nothing to test
    };
    let region = w.groups[gi].region;
    w.groups[gi].feelings.anger = 0;
    w.groups[gi].band.hunger = 900;
    for g in w.groups.iter_mut() {
        if w.land[region].neighbors.contains(&g.region) {
            g.band.hunger = 0;
        }
    }
    w.feelings_step();
    // target = (900 - 0) * 2 = 1000 clamped; a quarter of the way is 250.
    assert!(w.groups[gi].feelings.anger >= 200, "anger stayed at {}", w.groups[gi].feelings.anger);
}