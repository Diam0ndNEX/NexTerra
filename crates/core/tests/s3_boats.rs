//! S3.2b/S3.4: water — island peoples discover boats through the
//! knowledge system (the S3.2b plain rule became the boats discovery),
//! and with boats, coast regions within three water regions of each
//! other become neighbours for travel at a high cost.

use nexterra_core::knowledge;
use nexterra_core::land::{Kind, REGIONS};
use nexterra_core::routes;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("nexterra_s3_2b_{name}.nex"));
    p
}

/// The land-mass size of every region, by flood fill, as the test sees
/// it (independent of the world's own copy).
fn masses(w: &World) -> Vec<usize> {
    let mut size = vec![0usize; REGIONS];
    let mut stack: Vec<usize> = Vec::new();
    for start in 0..REGIONS {
        if w.land[start].kind == Kind::Water || size[start] > 0 {
            continue;
        }
        let mut comp = Vec::new();
        stack.push(start);
        size[start] = usize::MAX;
        while let Some(i) = stack.pop() {
            comp.push(i);
            for &j in &w.land[i].neighbors {
                if w.land[j].kind != Kind::Water && size[j] == 0 {
                    size[j] = usize::MAX;
                    stack.push(j);
                }
            }
        }
        for &i in &comp {
            size[i] = comp.len();
        }
    }
    size
}

/// The region of a people's first group: the world numbers people by
/// home region, so the lowest home of each people is its first group.
/// None when the people has died out.
fn home_of(w: &World, t: usize) -> Option<usize> {
    w.groups
        .iter()
        .find(|g| g.people_id == t)
        .map(|g| g.region)
}

#[test]
fn island_peoples_discover_boats_through_the_knowledge_system() {
    for seed in 1..=10u64 {
        let mut w = World::new(seed);
        assert_eq!(w.boats.len(), 30, "seed {seed}: one boat flag per people");
        // Boats start undiscovered: the island rule of S3.2b became
        // the boats discovery in S3.4.
        assert!(
            w.boats.iter().all(|&b| !b),
            "seed {seed}: boats start undiscovered"
        );
        // Twenty years: island peoples practise boats from the first
        // week (their home need is met and gatherers practise them)
        // and reach the top long before this.
        for _ in 0..1040 {
            w.step();
        }
        let mass = masses(&w);
        for t in 0..30usize {
            // The boat flag is exactly the made flag of the boats
            // discovery, for every people, living or dead.
            assert_eq!(
                w.boats[t],
                w.made[t][knowledge::BOATS],
                "seed {seed} people {t}: flag and made disagree"
            );
            if let Some(home) = home_of(&w, t) {
                if mass[home] < 30 {
                    assert!(
                        w.made[t][knowledge::BOATS],
                        "seed {seed} people {t}: island peoples should have boats"
                    );
                }
            }
        }
        // The route matrix agrees with the boat flags and the cleared
        // forests: when any people has boats, the matrix was built with
        // them, and a cleared forest counts as grass.
        let any = w.boats.iter().any(|&b| b);
        let mut eff = w.land.clone();
        for i in 0..REGIONS {
            if w.cleared[i] && eff[i].kind == Kind::Forest {
                eff[i].kind = Kind::Grass;
            }
        }
        let fresh = routes::build(&eff, any);
        assert_eq!(w.routes, fresh, "seed {seed}: matrix and boats disagree");
    }
}

#[test]
fn boats_and_routes_survive_a_save_roundtrip() {
    let p = scratch("roundtrip");
    let mut a = World::new(6);
    // Twenty years: island peoples discover boats, and the flags, the
    // made sets and the skills must survive the roundtrip.
    for _ in 0..1040 {
        a.step();
    }
    save(&a, &p).unwrap();
    let b = load(&p).unwrap();
    assert_eq!(a.boats, b.boats);
    assert_eq!(a.made, b.made);
    assert_eq!(a.skills, b.skills);
    assert_eq!(a.routes, b.routes);
    std::fs::remove_file(&p).ok();
}

#[test]
fn five_hundred_twenty_weeks_stay_balanced() {
    let mut w = World::new(7);
    for _ in 0..520 {
        w.step();
    }
    assert!(w.balanced(), "books unbalanced after 520 weeks");
}