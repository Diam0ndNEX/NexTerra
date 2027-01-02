// S5.1: god actions change history, and seed plus actions give one.
use nexterra_core::events::{EV_GOD_DROUGHT, EV_GOD_RAIN};
use nexterra_core::god::{GodAction, GOD_DROUGHT, GOD_RAIN};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn years(w: &mut World, n: u64) {
    for _ in 0..n {
        for _ in 0..52 {
            w.step();
        }
    }
}

#[test]
fn two_copies_without_actions_stay_identical() {
    // The S5.2 done-when: without an action, both copies are the same.
    let mut a = World::new(1);
    let mut b = World::new(1);
    years(&mut a, 120);
    years(&mut b, 120);
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.events.events.len(), b.events.events.len());
}

#[test]
fn an_action_changes_the_history() {
    let mut plain = World::new(1);
    years(&mut plain, 120);
    let mut acted = World::new(1);
    acted.god_actions = vec![GodAction {
        week: 1000,
        kind: GOD_DROUGHT,
        region: -1,
        people: -1,
    }];
    years(&mut acted, 120);
    assert_ne!(plain.hash(), acted.hash());
    assert!(acted
        .events
        .events
        .iter()
        .any(|e| e.kind == EV_GOD_DROUGHT));
}

#[test]
fn the_same_seed_and_actions_give_one_history() {
    let run = || {
        let mut w = World::new(2);
        w.god_actions = vec![
            GodAction { week: 500, kind: GOD_RAIN, region: -1, people: -1 },
            GodAction { week: 2000, kind: GOD_DROUGHT, region: -1, people: -1 },
        ];
        years(&mut w, 150);
        w.hash()
    };
    assert_eq!(run(), run());
}

#[test]
fn rain_wets_the_world() {
    let mut w = World::new(3);
    years(&mut w, 20);
    w.apply_god(&GodAction { week: w.tick, kind: GOD_RAIN, region: -1, people: -1 });
    assert!(w.wetness >= 800);
    assert!(w
        .events
        .events
        .iter()
        .any(|e| e.kind == EV_GOD_RAIN));
}

#[test]
fn actions_survive_a_save_and_replay() {
    // Run with actions, save, load, and finish: the fingerprint must
    // match a world that ran straight through.
    let actions = || vec![
        GodAction { week: 800, kind: GOD_RAIN, region: -1, people: -1 },
        GodAction { week: 3000, kind: GOD_DROUGHT, region: -1, people: -1 },
    ];
    let mut straight = World::new(4);
    straight.god_actions = actions();
    years(&mut straight, 120);
    let want = straight.hash();

    let mut part = World::new(4);
    part.god_actions = actions();
    years(&mut part, 60);
    let dir = std::env::temp_dir().join("nexterra_s5_god.txt");
    save(&part, &dir).unwrap();
    let mut back = load(&dir).unwrap();
    years(&mut back, 60);
    assert_eq!(back.hash(), want);
    let _ = std::fs::remove_file(&dir);
}

#[test]
fn god_actions_apply_in_week_order() {
    let mut w = World::new(5);
    w.god_actions = vec![
        GodAction { week: 2000, kind: GOD_DROUGHT, region: -1, people: -1 },
        GodAction { week: 1000, kind: GOD_RAIN, region: -1, people: -1 },
    ];
    w.god_actions.sort_by_key(|a| a.week);
    years(&mut w, 60);
    assert_eq!(w.god_done, 2);
}