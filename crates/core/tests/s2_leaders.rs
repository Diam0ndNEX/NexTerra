//! S2.7 leaders tests: rise on support, the 13-week order cycle,
//! obedience by loyalty and fear, the fall rule, trait shifts from
//! strong events, and the save format.

use nexterra_core::actions::{Action, Choice, REASON_LEADER};
use nexterra_core::leaders::{
    obedience, shift_trait, NAMES, OBEDY_BAND, SUPPORT_RISE, TRAIT_CAUTIOUS,
    TRAIT_RUTHLESS, TRAIT_SHIFT,
};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

#[test]
fn obedience_bands_are_plain() {
    assert_eq!(obedience(700, 0), 1); // loyalty far above fear
    assert_eq!(obedience(0, 700), -1); // fear far above loyalty
    assert_eq!(obedience(500, 450), 0); // within the band: stall
    assert_eq!(obedience(OBEDY_BAND, 0), 1); // exactly the band edge obeys
    assert_eq!(obedience(OBEDY_BAND - 1, 0), 0);
    assert_eq!(obedience(0, OBEDY_BAND + 1), -1);
}

#[test]
fn a_leader_rises_when_support_passes_600() {
    let mut w = World::new(1);
    assert!(w.leaders[0].is_none());
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = SUPPORT_RISE + 1;
    }
    w.leadership_beat();
    let l = w.leaders[0].as_ref().expect("no leader rose");
    assert!(l.name_idx < NAMES.len());
    assert!((20..=50).contains(&l.age_years));
    assert_eq!(l.traits, [500; 4]);
    assert_eq!(l.dials.values(), w.dials[0].values());
    // The new leader gives the first order right away: move camp.
    assert_eq!(l.orders, 1);
    assert_eq!(l.last_order_year, (w.tick / 52) as i64);
    for g in w.groups.iter() {
        assert_eq!(g.choice.action, Action::Move);
        assert_eq!(g.choice.reason, REASON_LEADER);
    }
}

#[test]
fn no_rise_at_or_below_600_and_no_double_rise() {
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = SUPPORT_RISE; // 600 does not pass 600
    }
    w.leadership_beat();
    assert!(w.leaders[0].is_none());
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 500;
    }
    w.leadership_beat();
    assert!(w.leaders[0].is_none());
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 601;
    }
    w.leadership_beat();
    assert!(w.leaders[0].is_some());
    let prev_name = w.leaders[0].as_ref().unwrap().name_idx;
    // A second beat does not create a second leader.
    w.leadership_beat();
    assert_eq!(w.leaders[0].as_ref().unwrap().name_idx, prev_name);
}

#[test]
fn orders_cycle_move_share_punish() {
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 700; // obey everything
        g.feelings.fear = 0;
        g.feelings.hope = 500;
        g.feelings.anger = 0;
    }
    w.leadership_beat(); // rise + order 1: move camp
    for g in w.groups.iter() {
        assert_eq!(g.choice.action, Action::Move);
        assert_eq!(g.choice.reason, REASON_LEADER);
    }
    w.leadership_beat(); // order 2: share stores
    for g in w.groups.iter() {
        assert_eq!(g.choice.action, Action::Share);
        assert_eq!(g.choice.reason, REASON_LEADER);
    }
    w.leadership_beat(); // order 3: punish — hope down, anger up, no food
    for g in w.groups.iter() {
        assert_eq!(g.feelings.hope, 400);
        assert_eq!(g.feelings.anger, 50);
        // The choice still holds the share order from beat 2.
        assert_eq!(g.choice.action, Action::Share);
    }
}

#[test]
fn groups_obey_stall_or_refuse_by_loyalty_and_fear() {
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 700;
    }
    w.leadership_beat(); // rise + first order, all obey
    // Reset the choices so a refused or stalled group keeps the default.
    for g in w.groups.iter_mut() {
        g.choice = Choice::default();
    }
    let n = w.groups.len();
    w.groups[0].feelings.loyalty = 700;
    w.groups[0].feelings.fear = 0;
    w.groups[n / 2].feelings.loyalty = 50;
    w.groups[n / 2].feelings.fear = 0;
    w.groups[n - 1].feelings.loyalty = 0;
    w.groups[n - 1].feelings.fear = 700;
    w.leadership_beat(); // second order: share stores
    assert_eq!(w.groups[0].choice.action, Action::Share);
    assert_eq!(w.groups[0].choice.reason, REASON_LEADER);
    assert_eq!(w.groups[n / 2].choice, Choice::default()); // stalled
    assert_eq!(w.groups[n - 1].choice, Choice::default()); // refused
    // The refusal is recorded on the leader of the refusing group;
    // every people has its own leader now.
    let refuser = w.groups[n - 1].people_id;
    assert_eq!(w.leaders[refuser].as_ref().unwrap().refused, 1);
}

#[test]
fn a_majority_refusal_fells_the_leader() {
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 700;
    }
    w.leadership_beat(); // rise + order 1, all obey
    // Most groups refuse the next order.
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 0;
        g.feelings.fear = 700;
    }
    w.leadership_beat(); // order 2: most refuse; refusals recorded
    assert!(w.leaders[0].is_some());
    w.leadership_beat(); // the fall check uses the last order: fall
    assert!(w.leaders[0].is_none());
}

#[test]
fn a_strong_event_shifts_a_trait() {
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 700;
        g.band.store = 0; // everyone starves
        g.band.hunger = 699;
    }
    w.leadership_beat(); // rise
    // The first step runs the year block (which re-draws wetness), so
    // force the crossing conditions after it: no wild food can regrow
    // (wetness 0), every store is empty, and hunger sits just under
    // 700, so the next eating week puts it over.
    w.step();
    w.wetness = 0;
    for i in 0..w.wild.len() {
        w.wild[i] = 0;
    }
    for g in w.groups.iter_mut() {
        g.band.store = 0;
        g.band.hunger = 699;
    }
    let before = w.leaders[0].as_ref().unwrap().traits[TRAIT_CAUTIOUS];
    let mut shifted = false;
    for _ in 0..30 {
        w.step();
        if w.leaders[0].as_ref().unwrap().traits[TRAIT_CAUTIOUS] > before {
            shifted = true;
            break;
        }
    }
    assert!(shifted, "no starvation week in 30 weeks");
    let after = w.leaders[0].as_ref().unwrap().traits[TRAIT_CAUTIOUS];
    assert_eq!(after, (before + TRAIT_SHIFT).min(1000));
}

#[test]
fn shift_trait_caps_at_1000() {
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 700;
    }
    w.leadership_beat();
    let l = w.leaders[0].as_mut().unwrap();
    l.traits[TRAIT_RUTHLESS] = 900;
    shift_trait(l, TRAIT_RUTHLESS);
    assert_eq!(l.traits[TRAIT_RUTHLESS], 1000);
    shift_trait(l, TRAIT_RUTHLESS);
    assert_eq!(l.traits[TRAIT_RUTHLESS], 1000);
}

#[test]
fn save_load_and_hash_carry_leaders() {
    let p = std::env::temp_dir().join("nexterra_s2_leaders.txt");
    let mut a = World::new(3);
    for g in a.groups.iter_mut() {
        g.feelings.loyalty = 700;
    }
    a.leadership_beat(); // a leader stands at save time
    assert!(a.leaders[0].is_some());
    save(&a, &p).unwrap();
    let mut b = load(&p).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.hash(), b.hash());
    // A loaded world keeps stepping with its leader intact.
    for _ in 0..52 {
        a.step();
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
    assert!(a.balanced());
    let _ = std::fs::remove_file(&p);
}

#[test]
fn bad_leader_lines_are_rejected() {
    let p = std::env::temp_dir().join("nexterra_s2_leaders_bad.txt");
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.loyalty = 700;
    }
    w.leadership_beat();
    save(&w, &p).unwrap();
    let mut lines: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    // Walk to the leaders section: header, seed, ledger, three
    // goods-ledger lines, group count, groups, wild, deposits,
    // stocks, peoples, dials.
    let n_groups: usize = lines[6].parse().unwrap();
    let mut i = 7 + n_groups + 4 * nexterra_core::land::REGIONS;
    let n_peoples: usize = lines[i].parse().unwrap();
    i += 1 + n_peoples * 8;
    // The leader line of the first people: corrupt trait 0.
    let parts: Vec<&str> = lines[i].split(' ').collect();
    assert_eq!(parts[0], "1");
    lines[i] = format!(
        "1 {} {} 2000 {} {} {} {} {} {} {}",
        parts[1], parts[2], parts[4], parts[5], parts[6], parts[7], parts[8], parts[9], parts[10]
    );
    std::fs::write(&p, lines.join("\n") + "\n").unwrap();
    assert!(load(&p).is_err());
    let _ = std::fs::remove_file(&p);
}

#[test]
fn a_long_run_with_leaders_stays_balanced() {
    let mut w = World::new(1);
    let mut rises = 0;
    let mut had = false;
    for _ in 0..300 * 52 {
        w.step();
        assert!(w.balanced());
        let now = w.leaders[0].is_some();
        if now && !had {
            rises += 1;
        }
        had = now;
    }
    assert!(rises >= 1, "no leader rose in 300 years");
}