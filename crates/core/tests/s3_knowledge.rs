//! S3.4: knowledge — about forty discoveries in a text file, each with
//! needs (earlier discoveries, land, people). Every people holds a
//! skill from 0 to 1000 per discovery; it grows with use and contact,
//! shrinks when few people practise it, and a skill that reaches 1000
//! is a discovery made.

use nexterra_core::knowledge;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("nexterra_s3_4_{name}.nex"));
    p
}

#[test]
fn skills_grow_with_use_and_a_discovery_is_made() {
    let mut w = World::new(2);
    // Two years: fire (no needs, both works practise it) is growing
    // everywhere but not yet made.
    for _ in 0..104 {
        w.step();
    }
    for t in 0..30 {
        assert!(
            w.skills[t][knowledge::FIRE] > 0,
            "people {t}: fire should be growing"
        );
        assert!(
            w.skills[t][knowledge::FIRE] < 1000,
            "people {t}: fire should not be made this early"
        );
    }
    // Forty years: fire is made by nearly everyone. A people in
    // famine can die out before its skill reaches the top, so the
    // claim is about the many, not the all.
    for _ in 0..1976 {
        w.step();
    }
    let fire_made = w.made.iter().filter(|m| m[knowledge::FIRE]).count();
    assert!(
        fire_made >= 25,
        "fire should be discovered by most peoples, got {fire_made} of 30"
    );
    assert!(
        w.skills
            .iter()
            .any(|s| s[knowledge::STONE_TOOLS] > 0),
        "stone tools should follow fire"
    );
}

#[test]
fn a_discovery_needs_its_earlier_discoveries() {
    let mut w = World::new(2);
    // At the start nothing is known: stone tools (needs fire) cannot
    // grow even though hunters practise it.
    for _ in 0..100 {
        w.step();
    }
    for t in 0..30 {
        assert_eq!(
            w.skills[t][knowledge::STONE_TOOLS], 0,
            "people {t}: stone tools need fire first"
        );
    }
    // Once fire is known by anyone, stone tools start growing.
    for _ in 0..600 {
        w.step();
    }
    assert!(
        w.made.iter().any(|m| m[knowledge::FIRE]),
        "fire should be known by now"
    );
    assert!(
        w.skills
            .iter()
            .any(|s| s[knowledge::STONE_TOOLS] > 0),
        "stone tools should grow once fire is known"
    );
}

#[test]
fn skills_shrink_when_few_people_practise() {
    let mut w = World::new(3);
    // Push one people below the practice minimum and give it a head
    // start in fire.
    let t = 0;
    for g in w.groups.iter_mut() {
        if g.people_id == t {
            g.band.adults = 2;
            g.band.children = 0;
            g.band.old = 0;
        }
    }
    w.skills[t][knowledge::FIRE] = 300;
    let before = w.skills[t][knowledge::FIRE];
    for _ in 0..10 {
        w.step();
    }
    // The decay rule only bites while the people lives; if the band
    // died, the skill stands, so check the people first.
    let alive = w.groups.iter().any(|g| g.people_id == t);
    if alive {
        assert!(
            w.skills[t][knowledge::FIRE] < before,
            "skill should shrink when few practise"
        );
    }
}

#[test]
fn knowledge_survives_a_save_roundtrip() {
    let p = scratch("roundtrip");
    let mut a = World::new(4);
    for _ in 0..600 {
        a.step();
    }
    save(&a, &p).unwrap();
    let mut b = load(&p).unwrap();
    assert_eq!(a.skills, b.skills);
    assert_eq!(a.made, b.made);
    assert_eq!(a.boats, b.boats);
    // The world continues identically after a load.
    for _ in 0..52 {
        a.step();
        b.step();
    }
    assert_eq!(a, b);
    std::fs::remove_file(&p).ok();
}