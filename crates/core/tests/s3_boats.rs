//! S3.2b: water — island peoples discover boats out of necessity, and
//! with boats, coast regions within three water regions of each other
//! become neighbours for travel at a high cost.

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
/// it (the world keeps its own copy).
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

#[test]
fn island_peoples_get_boats_and_mainland_peoples_do_not() {
    for seed in 1..=10u64 {
        let w = World::new(seed);
        assert_eq!(w.boats.len(), 30, "seed {seed}: one boat flag per people");
        let mass = masses(&w);
        // Homes, by people index: the world numbers people by home
        // region, so the lowest home of each people is its first group.
        for t in 0..30usize {
            let home = w
                .groups
                .iter()
                .find(|g| g.people_id == t)
                .map(|g| g.region)
                .expect("every people has a group");
            let expected = mass[home] < 30;
            assert_eq!(
                w.boats[t], expected,
                "seed {seed} people {t}: island rule broken"
            );
        }
        // The route matrix agrees with the boat flags: when any people
        // has boats, the matrix was built with them.
        let any = w.boats.iter().any(|&b| b);
        let fresh = routes::build(&w.land, any);
        assert_eq!(w.routes, fresh, "seed {seed}: matrix and boats disagree");
    }
}

#[test]
fn boats_and_routes_survive_a_save_roundtrip() {
    // Both are derived state: they are not saved, and they rebuild
    // identically after a load.
    let p = scratch("roundtrip");
    let a = World::new(6);
    save(&a, &p).unwrap();
    let b = load(&p).unwrap();
    assert_eq!(a.boats, b.boats);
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