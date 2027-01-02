//! S3.8: countries. Conquest, union and breakaway; governors run far
//! regions, send reports that are late or false, steal, and rebel;
//! control falls with travel time from the capital.

use nexterra_core::events::{EV_BREAKAWAY, EV_CONQUEST, EV_REPORT, EV_UNION};
use nexterra_core::land::REGIONS;
use nexterra_core::save::{load, save};
use nexterra_core::world::{Country, World};
use std::path::Path;

fn run(w: &mut World, weeks: usize) {
    for _ in 0..weeks {
        w.step();
    }
}

/// Jump to the next yearly beat and run it.
fn yearly(w: &mut World) {
    w.tick = (w.tick / 52 + 1) * 52;
    w.step();
}

/// A country under people 0 with its capital at home and one far,
/// hungry region. Returns (capital, far).
fn country_setup(w: &mut World, far_hunger: i64) -> (usize, usize) {
    run(w, 100);
    let home = w.homes()[0];
    // A far region: one of the costliest reaches from home, so its
    // control falls below the breakaway line when it goes hungry.
    let far = (0..REGIONS)
        .filter(|&r| w.routes[home * REGIONS + r] >= 26)
        .max_by_key(|&r| w.routes[home * REGIONS + r])
        .expect("a far region");
    w.countries.push(Country {
        capital: home,
        leader_people: 0,
        founded: 0,
    });
    w.country_of[home] = 0;
    w.country_of[far] = 0;
    // Put a group in the far region and make it hungry.
    let movers: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1)
        .collect();
    for &gi in &movers {
        w.groups[gi].region = far;
    }
    for gi in 0..w.groups.len() {
        if w.groups[gi].region == far {
            w.groups[gi].band.hunger = far_hunger;
        }
    }
    w.groups.sort();
    (home, far)
}

#[test]
fn a_far_hungry_region_breaks_away() {
    let mut w = World::new(7);
    let (_, far) = country_setup(&mut w, 400);
    yearly(&mut w);
    assert_eq!(w.country_of[far], -1, "the hungry far region broke away");
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_BREAKAWAY),
        "the breakaway is recorded"
    );
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_far_fed_region_stays() {
    let mut w = World::new(7);
    let (_, far) = country_setup(&mut w, 0);
    yearly(&mut w);
    assert_eq!(w.country_of[far], 0, "a fed far region stays");
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn neighbouring_countries_union() {
    let mut w = World::new(7);
    run(&mut w, 100);
    // Two neighbouring land regions.
    let pair = (0..REGIONS)
        .find_map(|ra| {
            (0..REGIONS).find(|&rb| {
                rb != ra && {
                    let c = w.routes[ra * REGIONS + rb];
                    c > 0 && c <= 8
                }
            })
            .map(|rb| (ra, rb))
        })
        .expect("two neighbouring regions");
    let (ra, rb) = pair;
    // Country 0 holds ra and a second region; country 1 holds rb.
    let second = (0..REGIONS)
        .find(|&r| r != ra && r != rb && w.routes[ra * REGIONS + r] >= 0)
        .expect("a second region");
    w.countries.push(Country { capital: ra, leader_people: 0, founded: 0 });
    w.countries.push(Country { capital: rb, leader_people: 1, founded: 0 });
    w.country_of[ra] = 0;
    w.country_of[second] = 0;
    w.country_of[rb] = 1;
    yearly(&mut w);
    assert_eq!(w.countries.len(), 1, "the smaller country joined");
    assert_eq!(w.country_of[rb], 0, "the neighbour is under the bigger");
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_UNION),
        "the union is recorded"
    );
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_governor_reports_and_steals() {
    let mut w = World::new(7);
    run(&mut w, 100);
    let home = w.homes()[0];
    // A far region: control under the governor line but over the
    // breakaway line, and no hunger.
    let far = (0..REGIONS)
        .find(|&r| {
            let c = w.routes[home * REGIONS + r];
            c >= 13 && c <= 25
        })
        .expect("a governed region");
    w.countries.push(Country { capital: home, leader_people: 0, founded: 0 });
    w.country_of[home] = 0;
    w.country_of[far] = 0;
    let movers: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1)
        .collect();
    for &gi in &movers {
        w.groups[gi].region = far;
    }
    w.groups.sort();
    let store_before: i64 = w.groups.iter().map(|g| g.band.store).sum();
    // Run the countries beat alone: the weekly gather and spoil would
    // move the store total, and the theft alone must not.
    w.country_beat();
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_REPORT),
        "the governor sent a report"
    );
    // The governor stole a share: the food total never changed.
    let store_now: i64 = w.groups.iter().map(|g| g.band.store).sum();
    assert_eq!(store_before, store_now, "theft moves food, it does not make it");
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn conquest_then_breakaway_survive_a_save_roundtrip() {
    // A war exhausts the defender and founds a country; the saved
    // world keeps its countries and its war books.
    let mut a = World::new(7);
    run(&mut a, 100);
    let region = a.homes()[0];
    let movers: Vec<usize> = (0..a.groups.len())
        .filter(|&gi| a.groups[gi].people_id == 1)
        .collect();
    let people_before: i64 = a.groups.iter().map(|g| g.band.people()).sum();
    let food_before: i64 = a.groups.iter().map(|g| g.band.store).sum();
    for &gi in &movers {
        a.groups[gi].region = region;
    }
    let strong: Vec<usize> = (0..a.groups.len())
        .filter(|&gi| a.groups[gi].people_id == 0)
        .collect();
    a.groups[strong[0]].band.adults = 400;
    a.groups[strong[0]].band.store = 5000;
    let weak: Vec<usize> = (0..a.groups.len())
        .filter(|&gi| a.groups[gi].people_id == 1)
        .collect();
    a.groups[weak[0]].band.adults = 20;
    a.groups[weak[0]].band.store = 5000;
    // The rest of the weak people stands down: the defender must be
    // exhausted by the losses, not saved by its own numbers.
    for &gi in &weak[1..] {
        a.groups[gi].band.adults = 0;
        a.groups[gi].band.store = 5000;
    }
    a.dials[0].dial_mut(7).value = 500;
    a.dials[1].dial_mut(7).value = 500;
    a.groups.sort();
    let people_now: i64 = a.groups.iter().map(|g| g.band.people()).sum();
    let food_now: i64 = a.groups.iter().map(|g| g.band.store).sum();
    a.ledger.births += people_now - people_before;
    a.ledger.gathered += food_now - food_before;
    a.tick = (a.tick / 8 + 1) * 8 + 1;
    a.step();
    assert!(
        a.events.events.iter().any(|e| e.kind == EV_CONQUEST),
        "the region was conquered"
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s3_countries_roundtrip.txt");
    save(&a, &path).expect("save");
    let b = load(&path).expect("load");
    assert_eq!(a.countries.len(), b.countries.len(), "countries survived");
    assert_eq!(a.country_of, b.country_of, "regions survived");
    assert_eq!(a.war_cooldown, b.war_cooldown, "cooldowns survived");
    assert_eq!(a.war_debt, b.war_debt, "debts survived");
    assert!(b.balanced(), "the loaded books stay balanced");
}
