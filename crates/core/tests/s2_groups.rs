use nexterra_core::feelings::Feelings;
use nexterra_core::group::{merge_small, Group, Work};
use nexterra_core::land::Kind;
use nexterra_core::people::Band;
use nexterra_core::world::{World, MAX_GROUPS};

fn band(children: i64) -> Band {
    Band { children, adults: 0, old: 0, store: 100, hunger: 0 }
}

fn group(region: usize, work: Work, children: i64) -> Group {
    Group {
        region,
        people_id: 0,
        work,
        band: band(children),
        feelings: Feelings::default(),
        recent_deaths: 0,
    }
}

#[test]
fn starting_world_has_groups_on_land() {
    for seed in 1..=5 {
        let w = World::new(seed);
        assert!((2..=4).contains(&w.groups.len()));
        assert_eq!(w.people(), 125 * w.groups.len() as i64);
        for g in &w.groups {
            assert!(w.land[g.region].kind != Kind::Water);
        }
        assert!(w.groups.windows(2).all(|x| x[0].region <= x[1].region));
    }
}

#[test]
fn harvest_caps_by_work_and_season() {
    // Winter (season 400) and summer (season 1600).
    assert_eq!(Work::Hunter.harvest_cap(10, 400), 240);
    assert_eq!(Work::Hunter.harvest_cap(10, 1600), 240);
    assert!(Work::Gatherer.harvest_cap(10, 400) < 240);
    assert!(Work::Gatherer.harvest_cap(10, 1600) > 240);
}

#[test]
fn small_groups_merge_into_similar() {
    let mut gs = vec![
        group(5, Work::Hunter, 10),
        group(5, Work::Hunter, 100),
        group(5, Work::Gatherer, 10),
        group(6, Work::Hunter, 10),
    ];
    merge_small(&mut gs);
    // The two hunters in region 5 became one group of 110.
    let h5: Vec<&Group> = gs.iter().filter(|g| g.region == 5 && g.work == Work::Hunter).collect();
    assert_eq!(h5.len(), 1);
    assert_eq!(h5[0].band.children, 110);
    // The lonely gatherer and the group in region 6 stay.
    assert_eq!(gs.len(), 3);
}

#[test]
fn books_stay_balanced_with_groups() {
    let mut w = World::new(2);
    for _ in 0..52 * 50 {
        w.step();
        assert!(w.balanced(), "books wrong at tick {}", w.tick);
        assert!(w.groups.windows(2).all(|x| x[0].region <= x[1].region));
        assert!(w.groups.len() <= MAX_GROUPS);
        assert!(w.wild.iter().all(|&f| f >= 0));
    }
    assert!(w.groups.len() > 4, "the tribe should spread, only {} groups", w.groups.len());
}

#[test]
fn same_seed_same_history() {
    let run = |seed| {
        let mut w = World::new(seed);
        for _ in 0..520 {
            w.step();
        }
        w.hash()
    };
    assert_eq!(run(3), run(3));
    assert_ne!(run(3), run(4));
}