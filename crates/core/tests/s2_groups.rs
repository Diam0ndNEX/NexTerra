use nexterra_core::actions::Choice;
use nexterra_core::learning::Learning;
use nexterra_core::memory::Memories;
use nexterra_core::feelings::Feelings;
use nexterra_core::group::{merge_small, Group, Work};
use nexterra_core::land::Kind;
use nexterra_core::people::Band;
use nexterra_core::world::{World, MAX_GROUPS};

fn band(children: i64) -> Band {
    Band { children, adults: 0, old: 0, store: 100, hunger: 0, infected: false }
}

fn group(region: usize, work: Work, children: i64) -> Group {
    Group {
        region,
        people_id: 0,
        work,
        band: band(children),
        feelings: Feelings::default(),
        recent_deaths: 0,
        choice: Choice::default(),
        memories: Memories::new(),
        learning: Learning::new(),
        apart_years: 0,
        blend_years: 0,
    }
}

#[test]
fn starting_world_has_groups_on_land() {
    for seed in 1..=5 {
        let w = World::new(seed);
        // Thirty tribes, each with a hunter and a gatherer group.
        assert_eq!(w.groups.len(), 60, "seed {seed}: groups");
        let mut regions: Vec<usize> = w.groups.iter().map(|g| g.region).collect();
        regions.sort_unstable();
        regions.dedup();
        assert_eq!(w.groups.len(), regions.len() * 2);
        assert_eq!(w.people(), 150 * regions.len() as i64);
        for r in &regions {
            let has_h = w.groups.iter().any(|g| g.region == *r && g.work == Work::Hunter);
            let has_g = w.groups.iter().any(|g| g.region == *r && g.work == Work::Gatherer);
            assert!(has_h && has_g, "seed {seed} region {r} lacks a kind");
            assert!(w.land[*r].kind != Kind::Water);
        }
        assert!(w.groups.windows(2).all(|x| x[0].region <= x[1].region));
    }
}

#[test]
fn both_kinds_survive_200_years() {
    for seed in 1..=4 {
        let mut w = World::new(seed);
        for _ in 0..52 * 200 {
            w.step();
        }
        let hunters = w
            .groups
            .iter()
            .filter(|g| g.work == Work::Hunter && g.band.people() > 0)
            .count();
        let gatherers = w
            .groups
            .iter()
            .filter(|g| g.work == Work::Gatherer && g.band.people() > 0)
            .count();
        assert!(
            hunters > 0 && gatherers > 0,
            "seed {seed} after 200 years: {hunters} hunters, {gatherers} gatherers"
        );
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