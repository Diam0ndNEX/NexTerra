//! S3.2: routes — the cheapest path between every pair of regions,
//! built once and rebuilt at most once a year when something changed.

use nexterra_core::land::{Kind, REGIONS};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("nexterra_s3_2_{name}.nex"));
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
fn every_land_region_reaches_its_mass_and_no_beyond() {
    let w = World::new(1);
    let mass = masses(&w);
    let land: Vec<usize> = (0..REGIONS).filter(|&i| w.land[i].kind != Kind::Water).collect();
    for &a in land.iter().step_by(7) {
        for &b in land.iter().step_by(11) {
            let got = w.routes[a * REGIONS + b];
            if mass[a] == mass[b] {
                assert!(got >= 0, "region {a} cannot reach {b} on the same mass");
            } else {
                assert_eq!(got, -1, "regions {a} and {b} are on different masses");
            }
        }
    }
    // Water has no routes at all until boats.
    let water = (0..REGIONS).find(|&i| w.land[i].kind == Kind::Water).unwrap();
    for b in 0..REGIONS {
        assert_eq!(w.routes[water * REGIONS + b], -1);
    }
}

#[test]
fn the_matrix_obeyes_the_triangle_inequality() {
    let w = World::new(2);
    let land: Vec<usize> = (0..REGIONS).filter(|&i| w.land[i].kind != Kind::Water).collect();
    let sample: Vec<usize> = land.iter().step_by(23).copied().collect();
    for &a in sample.iter() {
        for &c in sample.iter() {
            let ac = w.routes[a * REGIONS + c];
            if ac < 0 {
                continue;
            }
            for &b in sample.iter() {
                let ab = w.routes[a * REGIONS + b];
                let bc = w.routes[b * REGIONS + c];
                if ab >= 0 && bc >= 0 {
                    assert!(ac <= ab + bc, "{a}->{b}->{c} breaks the triangle rule");
                }
            }
        }
    }
}

#[test]
fn routes_survive_a_save_roundtrip_unchanged() {
    let p = scratch("roundtrip");
    let a = World::new(3);
    save(&a, &p).unwrap();
    let b = load(&p).unwrap();
    assert_eq!(a.routes, b.routes, "derived routes must rebuild identically");
    std::fs::remove_file(&p).ok();
}

#[test]
fn five_hundred_twenty_weeks_stay_balanced() {
    let mut w = World::new(4);
    for _ in 0..520 {
        w.step();
    }
    assert!(w.balanced(), "books unbalanced after 520 weeks");
    // The matrix is still whole after the run.
    assert_eq!(w.routes.len(), REGIONS * REGIONS);
}

#[test]
fn the_real_map_respects_the_cost_table() {
    // Recompute the entry cost of every region from the table, then
    // check: every one-step route costs at least the entry cost, and
    // at least one direct step is exactly optimal.
    let w = World::new(1);
    let enter = |j: usize| -> i64 {
        let r = &w.land[j];
        if r.kind == Kind::Water {
            return -1;
        }
        if r.neighbors.iter().any(|&k| w.land[k].kind == Kind::Water) {
            return 1;
        }
        match r.kind {
            Kind::Grass => 1,
            Kind::Forest => 2,
            Kind::Desert => 2,
            Kind::Mountain => 4,
            Kind::Water => -1,
        }
    };
    let mut exact = 0;
    for i in 0..REGIONS {
        if w.land[i].kind == Kind::Water {
            continue; // water has no routes until boats
        }
        for &j in &w.land[i].neighbors {
            let c = enter(j);
            if c < 0 {
                continue;
            }
            let got = w.routes[i * REGIONS + j];
            assert!(got >= c, "step {i}->{j} costs {got}, under the floor {c}");
            if got == c {
                exact += 1;
            }
        }
    }
    assert!(exact > 0, "no direct step is ever optimal");
    // A route to oneself is free.
    for i in (0..REGIONS).step_by(37) {
        if w.land[i].kind != Kind::Water {
            assert_eq!(w.routes[i * REGIONS + i], 0);
        }
    }
}