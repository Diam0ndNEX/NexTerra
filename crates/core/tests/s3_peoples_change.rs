//! S3.9: peoples change — groups that live apart from their own people
//! for two generations become a new people with a copy of the dials;
//! minorities in mixed regions blend into the majority people or
//! harden against it.

use nexterra_core::events::{EV_PEOPLE_JOIN, EV_PEOPLE_SPLIT};
use nexterra_core::land::REGIONS;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn run(w: &mut World, weeks: usize) {
    for _ in 0..weeks {
        w.step();
    }
}

/// The forcing below changes head count and stores the ledger never
/// saw; count the difference, so balanced() stays true.
fn rebalance_after_forcing(w: &mut World, people_before: i64, food_before: i64) {
    let people_now: i64 = w.groups.iter().map(|g| g.band.people()).sum();
    let food_now: i64 = w.groups.iter().map(|g| g.band.store).sum();
    w.ledger.births += people_now - people_before;
    w.ledger.gathered += food_now - food_before;
}

/// Move one group of a two-group people to a far, roomy region, set its
/// apart counter one year short, and jump to the yearly beat where the
/// split happens. Returns (the moved group's old people, the far
/// region, the mate's region, the old people's dials and skills before
/// the beat).
fn force_a_split(w: &mut World) -> (usize, usize, usize, [i64; 8], [i16; 40]) {
    let mut pick: Option<(usize, usize, usize)> = None;
    'outer: for gi in 0..w.groups.len() {
        let g = &w.groups[gi];
        let mates: Vec<usize> = (0..w.groups.len())
            .filter(|&k| k != gi && w.groups[k].people_id == g.people_id)
            .collect();
        if mates.len() != 1 {
            continue;
        }
        let mate_region = w.groups[mates[0]].region;
        // The farthest roomy region from the mate's region.
        let mut best_j = usize::MAX;
        let mut best_c = 40i64;
        for j in 0..REGIONS {
            if j == g.region || j == mate_region || w.land[j].capacity <= 0 {
                continue;
            }
            let c = w.routes[j * REGIONS + mate_region];
            if c > best_c {
                best_c = c;
                best_j = j;
            }
        }
        if best_j != usize::MAX {
            pick = Some((gi, mates[0], best_j));
            break 'outer;
        }
    }
    let (gi, mate, far) = pick.expect("a two-group people and a far region");
    let old_people = w.groups[gi].people_id;
    let mate_region = w.groups[mate].region;
    // Move the group far away and feed it well, so crowding and hunger
    // do not push it back before the beat.
    let people_before: i64 = w.groups.iter().map(|g| g.band.people()).sum();
    let food_before: i64 = w.groups.iter().map(|g| g.band.store).sum();
    w.groups[gi].region = far;
    w.groups[gi].apart_years = 39;
    w.groups[gi].band.store = 5000;
    w.groups[gi].band.hunger = 0;
    rebalance_after_forcing(w, people_before, food_before);
    w.groups.sort();
    // The old people's dials and skills as they stand before the beat:
    // the beat copies them, and the same step's weekly pass grows the
    // skills afterwards.
    let old_dials = w.dials[old_people].values();
    let old_skills = w.skills[old_people];
    // Jump to the next yearly beat: the beat runs inside the step whose
    // tick is a multiple of 52. Jumping, not stepping, keeps migration
    // from shuffling the scene before the beat.
    w.tick = (w.tick / 52 + 1) * 52;
    w.step();
    (old_people, far, mate_region, old_dials, old_skills)
}

#[test]
fn an_apart_group_becomes_a_new_people() {
    let mut w = World::new(7);
    run(&mut w, 300);
    let (old_people, far, mate_region, old_dials, old_skills) = force_a_split(&mut w);
    println!(
        "diag: names={} split_events={} routes={} mate_region={}",
        w.names.len(),
        w.events.events.iter().filter(|e| e.kind == EV_PEOPLE_SPLIT).count(),
        w.routes[far * REGIONS + mate_region],
        mate_region
    );
    for g in w
        .groups
        .iter()
        .filter(|g| g.people_id == old_people || g.region == far)
    {
        println!(
            "diag: region={} people={} apart={} blend={} store={} hunger={}",
            g.region, g.people_id, g.apart_years, g.blend_years, g.band.store, g.band.hunger
        );
    }
    // Exactly one people split: the moved group's people became a new
    // people. No other group stands at forty years of apartness.
    assert_eq!(w.names.len(), 31, "exactly one split");
    let new_people = w.names.len() - 1;
    // The moved group now belongs to the new people.
    assert!(
        w.groups
            .iter()
            .any(|g| g.region == far && g.people_id == new_people),
        "the moved group belongs to the new people"
    );
    // The copy: the dials are the old people's exactly; the skills
    // copied too, but the year's learning grew a few points of them
    // inside the same step before the copy was made.
    assert_eq!(w.dials[new_people].values(), old_dials, "the dials copied");
    for d in 0..w.skills[new_people].len() {
        let diff = (w.skills[new_people][d] - old_skills[d]).abs();
        assert!(diff <= 10, "the skills copied, skill {d} differs by {diff}");
    }
    // An event remembers the split.
    assert!(
        w.events.events.iter().any(|e| e.kind == EV_PEOPLE_SPLIT),
        "the split is remembered"
    );
    // The old people keeps its other group.
    assert!(
        w.groups.iter().any(|g| g.people_id == old_people),
        "the old people keeps a group"
    );
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_minority_blends_into_the_majority_and_joins() {
    let mut w = World::new(11);
    run(&mut w, 200);
    // A big group of one people and a smaller group of another, in the
    // region with the most room, for thirty years.
    let a = 0;
    let b = (0..w.groups.len())
        .find(|&k| w.groups[k].people_id != w.groups[a].people_id)
        .expect("two peoples stand");
    let pa = w.groups[a].people_id;
    let pb = w.groups[b].people_id;
    let region = (0..REGIONS)
        .filter(|&r| w.land[r].capacity > 0)
        .max_by_key(|&r| w.land[r].capacity)
        .expect("land stands");
    let people_before: i64 = w.groups.iter().map(|g| g.band.people()).sum();
    let food_before: i64 = w.groups.iter().map(|g| g.band.store).sum();
    w.groups[a].region = region;
    w.groups[b].region = region;
    w.groups[a].band.adults = 400;
    w.groups[b].band.adults = 30;
    w.groups[a].band.store = 5000;
    w.groups[b].band.store = 5000;
    w.groups[a].band.hunger = 0;
    w.groups[b].band.hunger = 0;
    // The minority has blended for twenty-nine years; one more year
    // and it joins.
    w.groups[b].blend_years = 29;
    rebalance_after_forcing(&mut w, people_before, food_before);
    w.groups.sort();
    let before_count = w
        .groups
        .iter()
        .filter(|g| g.region == region && g.people_id == pa)
        .count();
    // Jump to the yearly beat: the beat runs inside the step whose
    // tick is a multiple of 52.
    w.tick = (w.tick / 52 + 1) * 52;
    w.step();
    let after_count = w
        .groups
        .iter()
        .filter(|g| g.region == region && g.people_id == pa)
        .count();
    // The minority group joined the majority people.
    assert_eq!(
        after_count,
        before_count + 1,
        "the minority group joined"
    );
    assert!(
        w.events
            .events
            .iter()
            .any(|e| e.kind == EV_PEOPLE_JOIN && e.place == region as i64),
        "the join is remembered"
    );
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_treated_minority_hardens() {
    let mut w = World::new(13);
    run(&mut w, 200);
    // The same meeting of two peoples, but the minority hungers far
    // worse than the majority when the yearly beat comes.
    let a = 0;
    let b = (0..w.groups.len())
        .find(|&k| w.groups[k].people_id != w.groups[a].people_id)
        .expect("two peoples stand");
    let pa = w.groups[a].people_id;
    let pb = w.groups[b].people_id;
    let region = (0..REGIONS)
        .filter(|&r| w.land[r].capacity > 0)
        .max_by_key(|&r| w.land[r].capacity)
        .expect("land stands");
    let people_before: i64 = w.groups.iter().map(|g| g.band.people()).sum();
    let food_before: i64 = w.groups.iter().map(|g| g.band.store).sum();
    w.groups[a].region = region;
    w.groups[b].region = region;
    w.groups[a].band.adults = 120;
    w.groups[b].band.adults = 30;
    w.groups[a].band.store = 5000;
    w.groups[b].band.store = 5000;
    w.groups[a].band.hunger = 0;
    w.groups[b].band.hunger = 0;
    rebalance_after_forcing(&mut w, people_before, food_before);
    w.groups.sort();
    let before = w.dials[pb].values();
    // Run to the year's end, then starve the minority, so the beat
    // sees it treated badly while the majority stays well fed.
    while w.tick % 52 != 0 {
        w.step();
    }
    let food_before: i64 = w.groups.iter().map(|g| g.band.store).sum();
    for g in w.groups.iter_mut() {
        if g.region == region && g.people_id == pa {
            g.band.store = 5000;
            g.band.hunger = 0;
        } else if g.region == region && g.people_id == pb {
            g.band.store = 0;
            g.band.hunger = 400;
        }
    }
    // The stores the test sets at the beat are its own: count them.
    let food_now: i64 = w.groups.iter().map(|g| g.band.store).sum();
    w.ledger.gathered += food_now - food_before;
    w.step();
    let after = w.dials[pb].values();
    // Hardened: braver, less obedient, less trusting of strangers.
    assert!(after[7] > before[7], "the minority grew braver");
    assert!(after[3] < before[3], "the minority grew less obedient");
    assert!(after[5] < before[5], "the minority trusts strangers less");
    // And it did not blend: its counter stays at zero.
    let bg = w
        .groups
        .iter()
        .find(|g| g.region == region && g.people_id == pb)
        .expect("the minority group still stands");
    assert_eq!(bg.blend_years, 0, "the hardening minority did not blend");
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn a_split_world_survives_a_save_roundtrip() {
    let mut a = World::new(7);
    run(&mut a, 300);
    force_a_split(&mut a);
    assert_eq!(a.names.len(), 31, "the split happened");
    let path = std::env::temp_dir().join("s3_peoples_roundtrip.nt");
    save(&a, &path).expect("save");
    let mut b = load(&path).expect("load");
    // The peoples, the groups and their counters survive.
    assert_eq!(a.names.len(), b.names.len(), "the peoples survive");
    assert_eq!(
        a.home_contact.len(),
        b.home_contact.len(),
        "the contact bitmask survives"
    );
    assert_eq!(a.groups.len(), b.groups.len(), "the groups survive");
    for (g1, g2) in a.groups.iter().zip(b.groups.iter()) {
        assert_eq!(g1.people_id, g2.people_id, "the group's people");
        assert_eq!(g1.apart_years, g2.apart_years, "apart years");
        assert_eq!(g1.blend_years, g2.blend_years, "blend years");
    }
    assert_eq!(a.dials.len(), b.dials.len(), "the dials survive");
    // And the worlds continue identically.
    run(&mut a, 60);
    run(&mut b, 60);
    assert_eq!(a.hash(), b.hash(), "the loaded world continues identically");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_long_run_with_splits_stays_balanced() {
    // Fifty years: far groups split into new peoples, minorities blend
    // or harden, and the books stay balanced throughout.
    let mut w = World::new(17);
    run(&mut w, 2600);
    assert!(w.balanced(), "the books stay balanced");
    assert!(!w.groups.is_empty(), "people remain");
    // The peoples count never exceeds the width of the bitmasks.
    assert!(w.names.len() <= 64, "the peoples stay countable");
}