//! S3.7: war. Two peoples sharing a region fight when one is clearly
//! stronger; armies need food for the road; wars end through hunger,
//! losses, debt or a changed mind; the log and the memories say who
//! did what to whom; an exhausted defender loses the region.

use nexterra_core::events::{EV_CONQUEST, EV_WAR};
use nexterra_core::memory::MEM_WAR;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;
use std::path::Path;

fn run(w: &mut World, weeks: usize) {
    for _ in 0..weeks {
        w.step();
    }
}

/// The forced state changes head count and stores the ledger never
/// saw; count the difference, so balanced() stays true.
fn rebalance(w: &mut World, people_before: i64, food_before: i64) {
    let people_now: i64 = w.groups.iter().map(|g| g.band.people()).sum();
    let food_now: i64 = w.groups.iter().map(|g| g.band.store).sum();
    w.ledger.births += people_now - people_before;
    w.ledger.gathered += food_now - food_before;
}

/// Put two peoples in one region, one clearly stronger than the other,
/// and jump to the next war beat. Returns the war region.
fn war_setup(w: &mut World, weak_adults: i64, weak_courage: i64) -> usize {
    let region = w.homes()[0];
    // Move people 1's groups into people 0's region.
    let movers: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1)
        .collect();
    let people_before: i64 = w.groups.iter().map(|g| g.band.people()).sum();
    let food_before: i64 = w.groups.iter().map(|g| g.band.store).sum();
    for &gi in &movers {
        w.groups[gi].region = region;
    }
    // The strong side: many adults, well fed, brave.
    let strong_groups: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 0 && w.groups[gi].region == region)
        .collect();
    if let Some(&gi) = strong_groups.first() {
        w.groups[gi].band.adults = 400;
        w.groups[gi].band.store = 5000;
    }
    // The weak side: few adults, brave enough to fight.
    let weak_groups: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1 && w.groups[gi].region == region)
        .collect();
    if let Some(&gi) = weak_groups.first() {
        w.groups[gi].band.adults = weak_adults;
        w.groups[gi].band.store = 5000;
    }
    // The rest of the weak people stands down and keeps its store, so
    // hunger does not kill them before the war decides anything.
    for &gi in weak_groups.iter().skip(1) {
        w.groups[gi].band.adults = 0;
        w.groups[gi].band.store = 5000;
    }
    w.dials[0].dial_mut(7).value = 500;
    w.dials[1].dial_mut(7).value = weak_courage;
    w.groups.sort();
    rebalance(w, people_before, food_before);
    // Jump to the next war beat (tick % 8 == 1).
    w.tick = (w.tick / 8 + 1) * 8 + 1;
    w.step();
    region
}

#[test]
fn two_peoples_in_one_region_fight() {
    let mut w = World::new(7);
    let region = war_setup(&mut w, 60, 500);
    // The fight happened, and both sides lost soldiers.
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_WAR),
        "the peoples fought"
    );
    assert!(w.ledger.deaths > 0, "soldiers fell");
    // The defender remembers who attacked it.
    let remembered = w.groups.iter().any(|g| {
        g.region == region
            && g.people_id == 1
            && g.memories.items.iter().any(|m| m.kind == MEM_WAR)
    });
    assert!(remembered, "the defender remembers the war");
    // The war debt is on the books.
    assert!(w.war_debt[0] > 0 || w.war_debt[1] > 0, "war has a debt");
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_hungry_army_stays_home() {
    // The strong side must feed its army along the route: with an empty
    // store and a road to walk, no war starts.
    let mut w = World::new(7);
    let home = w.homes()[0];
    // A far region with a road to walk, and thin land: one of the
    // costliest reachable regions with the lowest capacity, so the
    // weekly gather cannot fill the store past the march cost.
    let far = (0..nexterra_core::land::REGIONS)
        .filter(|&r| w.routes[home * nexterra_core::land::REGIONS + r] >= 26)
        .min_by_key(|&r| w.land[r].capacity)
        .expect("a food-desert region");
    let movers: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1 || w.groups[gi].people_id == 0)
        .collect();
    let people_before: i64 = w.groups.iter().map(|g| g.band.people()).sum();
    let food_before: i64 = w.groups.iter().map(|g| g.band.store).sum();
    for &gi in &movers {
        w.groups[gi].region = far;
    }
    // Empty the region: what grows there in a week is a few dozen
    // shares, far below what a marching army carries.
    w.wild[far] = 0;
    // The strong side has no food for the road.
    let strong: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 0)
        .collect();
    for &gi in &strong {
        w.groups[gi].band.store = 0;
        w.groups[gi].band.adults = 400;
    }
    let weak: Vec<usize> = (0..w.groups.len())
        .filter(|&gi| w.groups[gi].people_id == 1)
        .collect();
    if let Some(&gi) = weak.first() {
        w.groups[gi].band.adults = 60;
        w.groups[gi].band.store = 5000;
    }
    w.dials[0].dial_mut(7).value = 500;
    w.dials[1].dial_mut(7).value = 500;
    w.groups.sort();
    rebalance(&mut w, people_before, food_before);
    w.tick = (w.tick / 8 + 1) * 8 + 1;
    w.step();
    assert!(
        !w.events
            .events
            .iter()
            .any(|e| e.kind == EV_WAR && e.place == far as i64),
        "a hungry army does not march"
    );
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_changed_mind_stops_the_war() {
    // The defender is too afraid to fight: no war, no losses.
    let mut w = World::new(7);
    let region = war_setup(&mut w, 60, 100);
    assert!(
        !w.events
            .events
            .iter()
            .any(|e| e.kind == EV_WAR && e.place == region as i64),
        "a frightened defender does not fight"
    );
    // No war happened: no debt was taken and nobody remembers one.
    assert_eq!(w.war_debt[0], 0, "no war debt was taken");
    assert_eq!(w.war_debt[1], 0, "no war debt was taken");
    let war_memory = w
        .groups
        .iter()
        .any(|g| g.memories.items.iter().any(|m| m.kind == MEM_WAR));
    assert!(!war_memory, "nobody remembers a war");
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn an_exhausted_defender_loses_the_region() {
    let mut w = World::new(7);
    let region = war_setup(&mut w, 20, 500);
    // The defender was exhausted by the losses: the region is
    // conquered and a country stands under the attacker's leader.
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_CONQUEST),
        "the region was conquered"
    );
    assert!(
        w.country_of[region] >= 0,
        "the region belongs to a country"
    );
    let ci = w.country_of[region] as usize;
    assert_eq!(w.countries[ci].leader_people, 0, "the attacker rules");
    assert_eq!(w.countries[ci].capital, w.homes()[0], "the capital is home");
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_war_world_survives_a_save_roundtrip() {
    let mut a = World::new(7);
    war_setup(&mut a, 60, 500);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s3_war_roundtrip.txt");
    save(&a, &path).expect("save");
    let mut b = load(&path).expect("load");
    assert_eq!(a.war_cooldown, b.war_cooldown, "cooldowns survived");
    assert_eq!(a.war_debt, b.war_debt, "debts survived");
    assert_eq!(a.countries.len(), b.countries.len(), "countries survived");
    assert_eq!(a.country_of, b.country_of, "regions survived");
    assert_eq!(
        a.plague_resistant, b.plague_resistant,
        "resistance survived"
    );
    // The loaded world keeps running.
    run(&mut b, 104);
    assert!(b.balanced(), "the loaded books stay balanced");
}
