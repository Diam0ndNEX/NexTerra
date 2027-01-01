//! S2.4 actions: simple rules turn feelings and dials into work, save,
//! move, share, protest or follow, and every action records the strongest
//! reason behind it.

use nexterra_core::actions::{
    Action, Choice, REASON_ANGER, REASON_FOLLOW, REASON_MOVE_EARLY, REASON_SAVE_FOOD,
    REASON_SHARE_FOOD,
};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

#[test]
fn start_choice_is_work() {
    let w = World::new(1);
    for g in &w.groups {
        assert_eq!(g.choice, Choice::work());
    }
}

#[test]
fn protest_rule_records_anger() {
    let mut w = World::new(1);
    for _ in 0..4 {
        w.step();
    }
    // One group is angry enough and the people's protest dial allows it.
    w.groups[0].feelings.anger = 700;
    w.dials[0].protest.value = 600;
    w.decide_actions();
    assert_eq!(w.groups[0].choice.action, Action::Protest);
    assert_eq!(w.groups[0].choice.reason, REASON_ANGER);
    assert_eq!(w.groups[0].choice.reason_value, 700);
}

#[test]
fn save_rule_needs_a_low_hunger() {
    let mut w = World::new(1);
    w.dials[0].save_food.value = 800;
    // Hunger high: the save rule must not fire.
    w.groups[0].feelings.hunger = 600;
    w.decide_actions();
    assert_ne!(w.groups[0].choice.action, Action::Save);
    // Hunger low: it fires, and the dial is the reason.
    w.groups[0].feelings.hunger = 300;
    w.decide_actions();
    assert_eq!(w.groups[0].choice.action, Action::Save);
    assert_eq!(w.groups[0].choice.reason, REASON_SAVE_FOOD);
    assert_eq!(w.groups[0].choice.reason_value, 800);
}

#[test]
fn move_rule_records_the_dial() {
    let mut w = World::new(1);
    w.dials[0].move_early.value = 800;
    w.groups[0].feelings.hunger = 600;
    w.decide_actions();
    assert_eq!(w.groups[0].choice.action, Action::Move);
    assert_eq!(w.groups[0].choice.reason, REASON_MOVE_EARLY);
    assert_eq!(w.groups[0].choice.reason_value, 800);
}

#[test]
fn share_rule_needs_a_poorer_neighbour() {
    let mut w = World::new(1);
    w.dials[0].share_food.value = 800;
    // Both groups of a region are equally rich: no share.
    w.decide_actions();
    let first = 0;
    let second = (1..w.groups.len())
        .find(|&k| w.groups[k].region == w.groups[first].region)
        .unwrap();
    assert_eq!(w.groups[first].choice.action, Action::Work);
    // Make the neighbour poor: now the share rule fires.
    w.groups[second].band.store = 500;
    w.decide_actions();
    assert_eq!(w.groups[first].choice.action, Action::Share);
    assert_eq!(w.groups[first].choice.reason, REASON_SHARE_FOOD);
    assert_eq!(w.groups[first].choice.reason_value, 800);
}

#[test]
fn protest_halves_the_harvest() {
    // Two identical worlds; only the choice differs. The protesting group
    // gathers exactly half of what the working one gathers.
    let mut a = World::new(1);
    let mut b = World::new(1);
    for _ in 0..9 {
        a.step();
        b.step();
    }
    // A nearly empty store makes the group's want never bind.
    a.groups[0].band.store = 100;
    b.groups[0].band.store = 100;
    let g = &a.groups[0];
    let need = g.band.need();
    let want = (need * 9 - 100).max(0);
    let cap = g.work.harvest_cap(g.band.adults, nexterra_core::weather::season(a.tick));
    let wild0 = a.wild[g.region];
    assert!(wild0 >= 8 * cap, "setup: wild food must be abundant");
    assert!(want >= cap, "setup: the want must not bind");
    a.groups[0].choice = Choice::new(Action::Protest, REASON_ANGER, 700);
    let ga = a.ledger.gathered;
    a.step();
    let gb = b.ledger.gathered;
    b.step();
    let got_a = a.ledger.gathered - ga;
    let got_b = b.ledger.gathered - gb;
    // Every other group gathers the same in both worlds, so the difference
    // is exactly the halved cap of the protesting group.
    assert_eq!(got_b - got_a, cap - cap / 2);
}

#[test]
fn save_halves_the_eating() {
    let mut a = World::new(1);
    let mut b = World::new(1);
    for _ in 0..9 {
        a.step();
        b.step();
    }
    let need = a.groups[0].band.need();
    assert!(a.groups[0].band.store >= need, "setup: the store must cover a need");
    a.groups[0].choice = Choice::new(Action::Save, REASON_SAVE_FOOD, 800);
    let ea = a.ledger.eaten;
    a.step();
    let eb = b.ledger.eaten;
    b.step();
    let eaten_a = a.ledger.eaten - ea;
    let eaten_b = b.ledger.eaten - eb;
    assert_eq!(eaten_b - eaten_a, need - need / 2);
}

#[test]
fn share_moves_food_to_the_poorest() {
    let mut a = World::new(1);
    let mut b = World::new(1);
    for _ in 0..9 {
        a.step();
        b.step();
    }
    // Two groups of one region: make the first rich and the second poor.
    let first = 0;
    let second = (1..a.groups.len())
        .find(|&k| a.groups[k].region == a.groups[first].region)
        .unwrap();
    for w in [&mut a, &mut b] {
        w.groups[first].band.store = 5000;
        w.groups[second].band.store = 1000;
    }
    a.groups[first].choice = Choice::new(Action::Share, REASON_SHARE_FOOD, 800);
    a.step();
    b.step();
    assert!(
        a.groups[second].band.store > b.groups[second].band.store,
        "the poor group gained"
    );
    assert!(
        b.groups[first].band.store > a.groups[first].band.store,
        "the sharer lost"
    );
    let sum_a = a.groups[first].band.store + a.groups[second].band.store;
    let sum_b = b.groups[first].band.store + b.groups[second].band.store;
    assert_eq!(sum_a, sum_b, "sharing only moves food");
}

#[test]
fn move_action_moves_groups_that_stay_put_otherwise() {
    let mut a = World::new(1);
    let mut b = World::new(1);
    for _ in 0..9 {
        a.step();
        b.step();
    }
    // Every group wants to move early.
    for g in a.groups.iter_mut() {
        g.feelings.hunger = 600;
    }
    for d in a.dials.iter_mut() {
        d.move_early.value = 800;
    }
    a.decide_actions();
    for g in &a.groups {
        assert_eq!(g.choice.action, Action::Move);
    }
    // Step to the next migration pass, which runs at tick % 4 == 3.
    while a.tick % 4 != 3 {
        a.step();
        b.step();
    }
    a.step();
    b.step();
    let region_people = |w: &World| -> Vec<i64> {
        let mut v = vec![0i64; nexterra_core::land::REGIONS];
        for g in &w.groups {
            v[g.region] += g.band.people();
        }
        v
    };
    assert_ne!(
        region_people(&a),
        region_people(&b),
        "the movers changed the map"
    );
}

#[test]
fn weak_groups_follow_the_biggest() {
    let mut w = World::new(1);
    for _ in 0..9 {
        w.step();
    }
    // The first group is angry enough to protest; the second feels nothing.
    w.groups[0].feelings.anger = 700;
    w.dials[0].protest.value = 600;
    // Keep the second group weak under the S2.7 loyalty dynamics: the
    // new loyalty target drifts loyalty up during the stepping above,
    // and a group with any feeling at 400 or more no longer follows.
    let f1 = &mut w.groups[1].feelings;
    f1.hunger = 100;
    f1.fear = 100;
    f1.anger = 100;
    f1.hope = 100;
    f1.loyalty = 100;
    w.decide_actions();
    assert_eq!(w.groups[0].choice.action, Action::Protest);
    assert_eq!(w.groups[0].choice.reason, REASON_ANGER);
    // The weak group follows the only group that chose something else.
    assert_eq!(w.groups[1].choice.action, Action::Protest);
    assert_eq!(w.groups[1].choice.reason, REASON_FOLLOW);
    assert_eq!(w.groups[1].choice.reason_value, w.groups[0].region as i64);
}

#[test]
fn save_load_and_hash_track_choices() {
    let p = std::env::temp_dir().join("nexterra_s2_actions.txt");
    let mut w = World::new(1);
    for _ in 0..9 {
        w.step();
    }
    w.groups[0].feelings.anger = 700;
    w.dials[0].protest.value = 600;
    w.decide_actions();
    assert_eq!(w.groups[0].choice.action, Action::Protest);
    let before = w.hash();
    save(&w, &p).unwrap();
    let w2 = load(&p).unwrap();
    assert_eq!(w2, w);
    assert_eq!(w2.hash(), before);
    // A loaded world continues exactly.
    let mut a = w;
    for _ in 0..100 {
        a.step();
    }
    let mut b = w2;
    for _ in 0..100 {
        b.step();
    }
    assert_eq!(a, b);
    // Changing a choice changes the fingerprint.
    let mut d = World::new(1);
    let h0 = d.hash();
    d.groups[0].choice = Choice::new(Action::Protest, REASON_ANGER, 700);
    assert_ne!(d.hash(), h0);
}

#[test]
fn books_stay_balanced_while_actions_run() {
    let mut w = World::new(1);
    // Push the dials up so every rule can fire as feelings move.
    for d in w.dials.iter_mut() {
        d.save_food.value = 800;
        d.move_early.value = 800;
        d.share_food.value = 800;
        d.protest.value = 600;
    }
    let mut saw_action = false;
    for _ in 0..52 * 10 {
        w.step();
        assert!(w.balanced(), "books wrong at tick {}", w.tick);
        if w.groups.iter().any(|g| g.choice.action != Action::Work) {
            saw_action = true;
        }
    }
    assert!(saw_action, "no group ever chose an action other than work");
}