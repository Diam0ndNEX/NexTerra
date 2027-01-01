//! S3.5: farming — the capacity of a region rises 5 to 20 times,
//! people are bound to the place, forest is cleared, soil wears out,
//! and the new work is the farmer.

use nexterra_core::group::Work;
use nexterra_core::knowledge;
use nexterra_core::land::Kind;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn run(w: &mut World, weeks: usize) {
    for _ in 0..weeks {
        w.step();
    }
}

/// Run seed 2 until planting is made and a farmer group stands, then a
/// few weeks more so the farm state is fresh and the soil has not worn
/// out. Returns the world, one farmer group's region, and its people.
fn farming_world(weeks: usize) -> (World, usize, usize) {
    let mut w = World::new(2);
    let mut found = false;
    for _ in 0..weeks {
        w.step();
        if w.made.iter().any(|m| m[knowledge::PLANTING])
            && w.groups.iter().any(|g| g.work == Work::Farmer && g.band.people() > 0)
        {
            found = true;
            break;
        }
    }
    assert!(found, "farming should start within {weeks} weeks");
    // A few weeks so the farm state is settled and the wear is small.
    run(&mut w, 6);
    let g = w
        .groups
        .iter()
        .find(|g| g.work == Work::Farmer && g.band.people() > 0)
        .expect("a farmer group should stand");
    let (ri, pi) = (g.region, g.people_id);
    (w, ri, pi)
}

#[test]
fn planting_makes_farmers_and_raises_capacity() {
    let (mut w, i, t) = farming_world(2000);
    // The farming people made planting, and its farmers work.
    assert!(w.made[t][knowledge::PLANTING]);
    w.farm_refresh();
    // The region is farmed, and the multiplier is within the stage's
    // range of five to twenty times.
    assert!(w.farmed[i], "the farmers' region is farmed");
    assert!(
        (5..=20).contains(&w.farm_mult[i]),
        "mult {} out of range",
        w.farm_mult[i]
    );
    // Farming raises the capacity at least four times: the wear of a
    // few weeks cuts the rise only a little.
    let base = w.land[i].capacity;
    assert!(
        w.capacity_eff(i) >= base * 4,
        "capacity_eff {} should be at least four times {base}",
        w.capacity_eff(i)
    );
    // And farmers work only farmable ground: the binding keeps them
    // on grass or cleared forest.
    for g in w
        .groups
        .iter()
        .filter(|g| g.work == Work::Farmer && g.band.people() > 0)
    {
        assert!(
            w.farmable(g.region),
            "a farmer group works non-farmable region {}",
            g.region
        );
    }
}

#[test]
fn upgrades_raise_the_capacity_to_twenty() {
    let (mut w, i, t) = farming_world(2000);
    // The three farming upgrades, made by the farming people.
    w.made[t][knowledge::IRRIGATION] = true;
    w.made[t][knowledge::GRAIN_STORE] = true;
    w.made[t][knowledge::PLOUGH] = true;
    w.farm_refresh();
    assert_eq!(
        w.farm_mult[i], 20,
        "three upgrades raise the farm to twenty times"
    );
    // And the capacity follows, cut only by the wear.
    let base = w.land[i].capacity;
    let wear_cut = w.wear[i];
    let expect = base * (1000 + 19 * (1000 - wear_cut)) / 1000;
    assert!(
        w.capacity_eff(i) >= expect - 1,
        "capacity_eff {} should be at least {expect}",
        w.capacity_eff(i)
    );
}

#[test]
fn soil_wears_under_farmers_and_recovers_fallow() {
    let (mut w, i, _t) = farming_world(2000);
    w.farm_refresh();
    // Farmed soil wears.
    assert!(w.wear[i] > 0, "farmed soil wears");
    // The wear cuts the capacity rise: a worn farm yields less than
    // its full multiplier.
    let base = w.land[i].capacity;
    assert!(
        w.capacity_eff(i) < base * w.farm_mult[i],
        "wear should cut the rise"
    );
    // Fallow: no farmer group works the region any more, and the soil
    // recovers.
    for g in w.groups.iter_mut() {
        if g.region == i {
            g.work = Work::Gatherer;
        }
    }
    w.farm_refresh();
    assert!(!w.farmed[i], "the region lies fallow");
    let wear_before = w.wear[i];
    for _ in 0..10 {
        w.farm_refresh();
    }
    assert!(w.wear[i] < wear_before, "fallow soil recovers");
}

#[test]
fn farmers_clear_neighbouring_forest() {
    let (mut w, _i, _t) = farming_world(2000);
    // Find a farmer group that borders an uncleared forest. Farming
    // spreads, so more weeks may be needed before one stands.
    let mut plan = None;
    for _extra in 0..10 {
        for gi in 0..w.groups.len() {
            let g = &w.groups[gi];
            if g.work != Work::Farmer || g.band.people() == 0 {
                continue;
            }
            for &j in &w.land[g.region].neighbors {
                if w.land[j].kind == Kind::Forest && !w.cleared[j] {
                    plan = Some((gi, j));
                    break;
                }
            }
            if plan.is_some() {
                break;
            }
        }
        if plan.is_some() {
            break;
        }
        run(&mut w, 50);
    }
    let (gi, j) = plan.expect("a farmer group should border forest");
    // Run to the next year boundary: the clearing happens there.
    while w.tick % 52 != 0 {
        w.step();
    }
    w.step();
    assert!(w.cleared[j], "farmers clear the neighbouring forest");
    // A cleared forest counts as grass: it is farmable now.
    assert!(w.farmable(j), "cleared forest is farmable");
    let _ = gi;
}

#[test]
fn hungry_farmers_spread_to_farmable_ground() {
    let (mut w, _i, _t) = farming_world(2000);
    // Find a farmer group whose region borders farmable ground.
    let gi = w
        .groups
        .iter()
        .position(|g| {
            g.work == Work::Farmer
                && g.band.people() > 0
                && w.land[g.region]
                    .neighbors
                    .iter()
                    .any(|&j| w.farmable(j))
        })
        .expect("a farmer group should border farmable ground");
    // How many farmer groups stand in the neighbours before, and how
    // many people they hold.
    let neighbours: Vec<usize> = w.land[w.groups[gi].region].neighbors.to_vec();
    let farm_before: Vec<(usize, i64)> = w
        .groups
        .iter()
        .filter(|g| g.work == Work::Farmer && g.band.people() > 0 && neighbours.contains(&g.region))
        .map(|g| (g.region, g.band.people()))
        .collect();
    let count_before = farm_before.len();
    let people_before: i64 = farm_before.iter().map(|&(_, p)| p).sum();
    // Make the group hungry, and run to the next migration pass.
    w.groups[gi].band.hunger = 900;
    while w.tick % 4 != 3 {
        w.step();
    }
    w.step();
    // The spread: either a neighbour gained a farmer group, or the
    // farmer people in the neighbours grew. The movers left the hungry
    // region and stand on farmable ground.
    let farm_after: Vec<(usize, i64)> = w
        .groups
        .iter()
        .filter(|g| g.work == Work::Farmer && g.band.people() > 0 && neighbours.contains(&g.region))
        .map(|g| (g.region, g.band.people()))
        .collect();
    let count_after = farm_after.len();
    let people_after: i64 = farm_after.iter().map(|&(_, p)| p).sum();
    assert!(
        count_after > count_before || people_after > people_before,
        "the hungry farmer group should spread to farmable ground"
    );
    // And every farmer group still stands on farmable ground.
    for g in w
        .groups
        .iter()
        .filter(|g| g.work == Work::Farmer && g.band.people() > 0)
    {
        assert!(w.farmable(g.region), "a spread farmer left farmable ground");
    }
}

#[test]
fn farming_survives_a_save_roundtrip() {
    let (mut a, _i, _t) = farming_world(2000);
    run(&mut a, 50);
    let path = std::env::temp_dir().join("s3_farming_roundtrip.nt");
    save(&a, &path).expect("save");
    let mut b = load(&path).expect("load");
    // The wear and the cleared forests survive.
    assert_eq!(a.wear, b.wear, "wear survives the roundtrip");
    assert_eq!(a.cleared, b.cleared, "cleared forests survive");
    // And the world continues identically.
    run(&mut a, 50);
    run(&mut b, 50);
    assert_eq!(a.hash(), b.hash(), "the loaded world continues identically");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn farming_worlds_stay_balanced() {
    let mut w = World::new(2);
    run(&mut w, 1000);
    assert!(w.balanced(), "the books stay balanced");
    // Farming has started by now, and the farmers eat and harvest
    // through the same ledger as everyone else.
    assert!(
        w.groups.iter().any(|g| g.work == Work::Farmer),
        "farming should have started within 1000 weeks"
    );
}