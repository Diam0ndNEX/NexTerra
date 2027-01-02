//! S3.10: disease. Plague breaks out in crowded hungry places,
//! spreads along routes, and spares the resistant; the survivors
//! become resistant for good.

use nexterra_core::events::EV_PLAGUE;
use nexterra_core::memory::MEM_PLAGUE;
use nexterra_core::rng::draw;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;
use std::path::Path;

fn run(w: &mut World, weeks: usize) {
    for _ in 0..weeks {
        w.step();
    }
}

/// Put two peoples in one crowded, hungry region and find the year
/// whose outbreak gate opens for it. Returns the region and the tick.
fn plague_setup(w: &mut World) -> (usize, u64) {
    let region = w.homes()[0];
    let movers: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1)
        .collect();
    for &gi in &movers {
        w.groups[gi].region = region;
    }
    for gi in 0..w.groups.len() {
        if w.groups[gi].region == region {
            w.groups[gi].band.hunger = 300;
        }
    }
    w.groups.sort();
    // The outbreak gate: one region in eight per year. Find the year
    // where it opens for this region.
    let mut t = (w.tick / 52 + 1) * 52;
    for _ in 0..200 {
        if draw(w.seed, 60, t, region as u64) % 8 == 0 {
            return (region, t);
        }
        t += 52;
    }
    panic!("no outbreak within 200 years");
}

#[test]
fn plague_breaks_out_in_a_crowd_and_survivors_are_resistant() {
    let mut w = World::new(7);
    let (region, tick) = plague_setup(&mut w);
    let deaths_before = w.ledger.deaths;
    w.tick = tick;
    w.step();
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_PLAGUE && e.place == region as i64),
        "the plague broke out"
    );
    assert!(w.ledger.deaths > deaths_before, "the plague took lives");
    // Both peoples survived and are now resistant.
    assert!(w.plague_resistant[0], "the strong people survived");
    assert!(w.plague_resistant[1], "the weak people survived");
    // The dead are remembered.
    assert!(
        w.groups
            .iter()
            .any(|g| g.region == region && g.memories.items.iter().any(|m| m.kind == MEM_PLAGUE)),
        "the plague is remembered"
    );
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_resistant_people_is_spared() {
    let mut w = World::new(7);
    let (region, tick) = plague_setup(&mut w);
    // People 1 is resistant before the outbreak: its groups never catch
    // the plague, and no plague memory lands in them.
    w.plague_resistant[1] = true;
    w.tick = tick;
    w.step();
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_PLAGUE),
        "the plague still broke out"
    );
    let spared = w
        .groups
        .iter()
        .filter(|g| g.region == region && g.people_id == 1)
        .all(|g| !g.memories.items.iter().any(|m| m.kind == MEM_PLAGUE));
    assert!(spared, "the resistant people was spared");
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn plague_spreads_along_routes() {
    let mut w = World::new(7);
    let region = w.homes()[0];
    let movers: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1)
        .collect();
    for &gi in &movers {
        w.groups[gi].region = region;
    }
    for gi in 0..w.groups.len() {
        if w.groups[gi].region == region {
            w.groups[gi].band.hunger = 300;
        }
    }
    // A nearby region of a third people, cheap enough to catch the
    // plague from the outbreak.
    let near = (0..nexterra_core::land::REGIONS)
        .find(|&r| {
            r != region && {
                let c = w.routes[region * nexterra_core::land::REGIONS + r];
                c >= 0 && c <= 4
            }
        })
        .expect("a nearby region");
    let third: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 2)
        .collect();
    for &gi in &third {
        w.groups[gi].region = near;
    }
    w.groups.sort();
    // The spread gate depends on the group's index: find the year
    // where the outbreak opens and the spread reaches this group.
    let gi_near = (0..w.groups.len())
        .find(|&gi| w.groups[gi].region == near)
        .expect("a group in the nearby region");
    let idx = (near * nexterra_core::land::REGIONS + gi_near) as u64;
    let mut t = (w.tick / 52 + 1) * 52;
    let mut chosen = None;
    for _ in 0..200 {
        if draw(w.seed, 60, t, region as u64) % 8 == 0
            && draw(w.seed, 61, t, idx) % 2 == 0
        {
            chosen = Some(t);
            break;
        }
        t += 52;
    }
    let tick = chosen.expect("an outbreak with spread within 200 years");
    w.tick = tick;
    w.step();
    // The third people caught it and survived: resistant.
    assert!(
        w.plague_resistant[2],
        "the nearby people caught the plague and survived"
    );
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_plague_world_survives_a_save_roundtrip() {
    let mut a = World::new(7);
    let (_, tick) = plague_setup(&mut a);
    a.tick = tick;
    a.step();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s3_plague_roundtrip.txt");
    save(&a, &path).expect("save");
    let mut b = load(&path).expect("load");
    assert_eq!(
        a.plague_resistant, b.plague_resistant,
        "resistance survived"
    );
    assert_eq!(
        a.groups.iter().map(|g| g.band.infected).collect::<Vec<_>>(),
        b.groups.iter().map(|g| g.band.infected).collect::<Vec<_>>(),
        "infection survived"
    );
    assert_eq!(a.ledger.deaths, b.ledger.deaths, "deaths survived");
    run(&mut b, 104);
    assert!(b.balanced(), "the loaded books stay balanced");
}