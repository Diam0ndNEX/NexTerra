//! S3.1: thirty tribes, far apart, each its own people with its own
//! dials and a generated name.

use nexterra_core::group::Work;
use nexterra_core::land::WIDTH;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("nexterra_s3_1_{name}.nex"));
    p
}

fn homes_of(w: &World) -> Vec<usize> {
    let mut homes: Vec<usize> = Vec::new();
    for g in w.groups.iter() {
        if !homes.contains(&g.region) {
            homes.push(g.region);
        }
    }
    homes.sort();
    homes
}

fn min_pair_d2(homes: &[usize]) -> i64 {
    let mut min = i64::MAX;
    for a in 0..homes.len() {
        for b in a + 1..homes.len() {
            let dx = (homes[a] % WIDTH) as i64 - (homes[b] % WIDTH) as i64;
            let dy = (homes[a] / WIDTH) as i64 - (homes[b] / WIDTH) as i64;
            let d2 = dx * dx + dy * dy;
            if d2 < min {
                min = d2;
            }
        }
    }
    min
}

#[test]
fn every_world_starts_thirty_far_apart_peoples() {
    for seed in 1..=4u64 {
        let w = World::new(seed);
        assert_eq!(w.dials.len(), 30, "seed {seed}: dial sets");
        assert_eq!(w.leaders.len(), 30, "seed {seed}: leader slots");
        assert_eq!(w.names.len(), 30, "seed {seed}: names");
        for n in w.names.iter() {
            assert!(!n.is_empty(), "seed {seed}: empty name");
            assert!(!n.contains(' '), "seed {seed}: name has a space");
        }
        let homes = homes_of(&w);
        assert_eq!(homes.len(), 30, "seed {seed}: distinct homes");
        for &h in homes.iter() {
            assert!(w.land[h].capacity > 0, "seed {seed}: a home sits on water");
        }
        // Far apart: at least two regions between any two homes.
        assert!(
            min_pair_d2(&homes) >= 4,
            "seed {seed}: homes closer than two regions apart"
        );
        // Every tribe: one hunter group, one gatherer group, 150 people,
        // and a dial set and a name of its own.
        for t in 0..30usize {
            let mut hunters = 0;
            let mut gatherers = 0;
            let mut farmers = 0;
            let mut people = 0;
            for g in w.groups.iter() {
                if g.people_id != t {
                    continue;
                }
                people += g.band.people();
                match g.work {
                    Work::Hunter => hunters += 1,
                    Work::Gatherer => gatherers += 1,
                    Work::Farmer => farmers += 1,
                }
            }
            assert_eq!(hunters, 1, "seed {seed} tribe {t}: hunter groups");
            assert_eq!(gatherers, 1, "seed {seed} tribe {t}: gatherer groups");
            assert_eq!(farmers, 0, "seed {seed} tribe {t}: farmers at start");
            assert_eq!(people, 150, "seed {seed} tribe {t}: people");
        }
        assert!(w.balanced(), "seed {seed}: books unbalanced at start");
    }
}

#[test]
fn different_seeds_name_differently() {
    let a = World::new(1);
    let b = World::new(2);
    let mut differs = false;
    for i in 0..30 {
        if a.names[i] != b.names[i] {
            differs = true;
            break;
        }
    }
    assert!(differs, "seeds 1 and 2 name every tribe alike");
}

#[test]
fn the_same_seed_gives_the_same_world() {
    let mut a = World::new(5);
    let mut b = World::new(5);
    assert_eq!(a.hash(), b.hash());
    // And stepping both keeps them alike.
    for _ in 0..200 {
        a.step();
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a, b);
}

#[test]
fn save_roundtrip_carries_names_and_dials() {
    let p = scratch("roundtrip");
    let a = World::new(2);
    save(&a, &p).unwrap();
    let b = load(&p).unwrap();
    assert_eq!(a, b);
    assert_eq!(b.names, a.names);
    assert_eq!(b.dials.len(), 30);
    std::fs::remove_file(&p).ok();
}

#[test]
fn five_hundred_twenty_weeks_stay_balanced() {
    let mut w = World::new(3);
    for _ in 0..520 {
        w.step();
    }
    assert!(w.balanced(), "books unbalanced after 520 weeks");
}