//! S2.6 learning tests: episodes and their scheduled comparisons, the
//! peer comparison itself, the yearly aggregation under the top speed,
//! the saved move log, and a long run that keeps the books balanced.

use nexterra_core::actions::Action;
use nexterra_core::dials::DIAL_TOP_MAX;
use nexterra_core::learning::{
    dial_for, score, Episode, Learning, LEARN_STEP, MAX_PENDING, DIAL_PROTEST, DIAL_SAVE_FOOD,
};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

#[test]
fn dial_for_covers_the_big_choices() {
    assert_eq!(dial_for(Action::Save), Some(DIAL_SAVE_FOOD));
    assert_eq!(dial_for(Action::Move), Some(1));
    assert_eq!(dial_for(Action::Share), Some(6));
    assert_eq!(dial_for(Action::Protest), Some(DIAL_PROTEST));
    assert_eq!(dial_for(Action::Work), None);
    assert_eq!(dial_for(Action::Follow), None);
}

#[test]
fn a_big_choice_is_noted_and_two_comparisons_scheduled() {
    let mut l = Learning::new();
    l.note_choice(10, DIAL_PROTEST, 500, 1, 200, 4);
    assert_eq!(
        l.episode,
        Some(Episode {
            start_year: 10,
            dial: DIAL_PROTEST,
            start_store: 500,
            start_deaths: 1,
            start_hunger: 200,
        })
    );
    assert_eq!(l.pending.len(), 2);
    assert_eq!(l.pending[0].due_year, 11);
    assert_eq!(l.pending[1].due_year, 15);
    assert_eq!(l.pending[0].cause_year, 10);
    assert_eq!(l.pending[0].cause_kind, 4);
    // A second big choice keeps the first one's comparisons.
    l.note_choice(12, DIAL_SAVE_FOOD, 600, 0, 100, 1);
    assert_eq!(l.pending.len(), 4);
    assert_eq!(l.episode.unwrap().start_year, 12);
}

#[test]
fn the_pending_bank_is_bounded() {
    let mut l = Learning::new();
    for y in 0..20 {
        l.note_choice(y, DIAL_PROTEST, 100, 0, 0, 4);
    }
    assert_eq!(l.pending.len(), MAX_PENDING);
    // The oldest comparisons went first: 20 choices made 40 comparisons
    // (due y+1 and y+5); the bank keeps the newest 16, so the first
    // survivor is due year 13.
    assert!(l.pending[0].due_year >= 13);
}

#[test]
fn due_comparisons_are_taken_and_later_ones_kept() {
    let mut l = Learning::new();
    l.note_choice(10, DIAL_PROTEST, 0, 0, 0, 4); // due 11 and 15
    let due = l.take_due(11);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].due_year, 11);
    assert_eq!(l.pending.len(), 1);
    let due = l.take_due(15);
    assert_eq!(due.len(), 1);
    assert_eq!(l.pending.len(), 0);
    let due = l.take_due(100);
    assert_eq!(due.len(), 0);
}

#[test]
fn better_than_the_peers_moves_the_dial_up_and_worse_down() {
    let mut w = World::new(1);
    // One group looks rich, one looks poor; both have a comparison due
    // this year. The dial behind each choice moves with its result.
    w.groups[0].band.store = 100_000;
    w.groups[1].band.store = 10;
    w.groups[0].learning.note_choice(0, DIAL_PROTEST, 0, 0, 0, 4);
    w.groups[1].learning.note_choice(0, DIAL_SAVE_FOOD, 0, 0, 0, 1);
    w.tick = 52; // year 1: the one-year comparisons are due
    let before_p = w.dials[0].protest.value;
    let before_s = w.dials[0].save_food.value;
    w.learning_year();
    // The move wants LEARN_STEP, but the top speed caps one year's
    // movement at DIAL_TOP_MAX.
    assert_eq!(w.dials[0].protest.value, before_p + DIAL_TOP_MAX);
    assert_eq!(w.dials[0].save_food.value, before_s - DIAL_TOP_MAX);
    assert_eq!(w.moves.len(), 2);
    assert_eq!(w.moves[0].delta, LEARN_STEP);
    assert_eq!(w.moves[1].delta, -LEARN_STEP);
    // Both moves carry their cause.
    assert_eq!(w.moves[0].cause_year, 0);
    assert_eq!(w.moves[0].cause_kind, 4);
    assert_eq!(w.moves[1].cause_kind, 1);
    // The one-year comparisons are done; the five-year ones remain.
    for g in w.groups.iter() {
        for c in g.learning.pending.iter() {
            assert_eq!(c.due_year, 5);
        }
    }
}

#[test]
fn the_yearly_moves_hold_the_top_speed() {
    let mut w = World::new(2);
    // Group 0 learns on the protest dial, the rest on the save dial.
    // Comparisons are within a people: only people 0's two groups
    // differ from their peers (100k against 10), so only they move;
    // the other peoples are internally tied and teach nothing.
    w.groups[0].band.store = 100_000;
    w.groups[0].learning.note_choice(0, DIAL_PROTEST, 0, 0, 0, 4);
    for g in w.groups[1..].iter_mut() {
        g.band.store = 10;
        g.learning.note_choice(0, DIAL_SAVE_FOOD, 0, 0, 0, 1);
    }
    w.tick = 52;
    w.learning_year();
    // One group wanted +20 on protest; the top speed allows 10.
    assert_eq!(w.dials[0].protest.value, 500 + DIAL_TOP_MAX);
    assert_eq!(w.dials[0].protest.used, DIAL_TOP_MAX);
    // The rest wanted -80 on save; the top speed allows -10.
    assert_eq!(w.dials[0].save_food.value, 500 - DIAL_TOP_MAX);
    assert_eq!(w.dials[0].save_food.used, DIAL_TOP_MAX);
    assert_eq!(w.moves.len(), 2);
}

#[test]
fn a_tie_teaches_nothing() {
    let mut w = World::new(1);
    // All groups hold the same store: nobody is better or worse.
    let store = w.groups[0].band.store;
    for g in w.groups.iter_mut() {
        g.band.store = store;
        g.learning.note_choice(0, DIAL_PROTEST, 0, 0, 0, 4);
    }
    w.tick = 52;
    let before = w.dials[0].protest.value;
    w.learning_year();
    assert_eq!(w.dials[0].protest.value, before);
    assert!(w.moves.is_empty());
}

#[test]
fn score_counts_food_hunger_and_deaths() {
    // Starting weights: hunger points cost 20 food, deaths 2000.
    assert_eq!(score(1000, 0, 0), 1000);
    assert_eq!(score(1000, 100, 0), 1000 - 2000);
    assert_eq!(score(1000, 0, 1), 1000 - 2000);
}

#[test]
fn a_long_run_keeps_learning_and_the_books_honest() {
    let mut w = World::new(1);
    // A few angry weeks guarantee big choices early on.
    for g in w.groups.iter_mut() {
        g.feelings.anger = 900;
    }
    for _ in 0..100 * 52 {
        w.step();
        assert!(w.balanced());
    }
    // A real world with big choices produces learning moves, each with
    // a cause from a real year.
    assert!(!w.moves.is_empty(), "no learning moves in 100 years");
    for m in w.moves.iter() {
        assert!(m.cause_year >= 0 && m.cause_year <= m.year);
        assert!(m.cause_kind >= 0 && m.cause_kind <= 5);
        assert!(m.dial <= 7);
    }
}

#[test]
fn save_load_and_hash_carry_learning() {
    let p = std::env::temp_dir().join("nexterra_s2_learning.txt");
    let mut a = World::new(4);
    for g in a.groups.iter_mut() {
        g.feelings.anger = 900;
    }
    for _ in 0..60 * 52 {
        a.step();
    }
    save(&a, &p).unwrap();
    let mut b = load(&p).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.hash(), b.hash());
    // A loaded world keeps stepping with its learning intact.
    for _ in 0..52 {
        a.step();
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
    assert!(a.balanced());
    let _ = std::fs::remove_file(&p);
}

#[test]
fn bad_learning_lines_are_rejected() {
    let p = std::env::temp_dir().join("nexterra_s2_learning_bad.txt");
    let mut w = World::new(1);
    for g in w.groups.iter_mut() {
        g.feelings.anger = 900;
    }
    for _ in 0..10 * 52 {
        w.step();
    }
    // Make sure there is a pending comparison to corrupt.
    w.groups[0]
        .learning
        .note_choice(5, DIAL_PROTEST, 100, 0, 50, 4);
    save(&w, &p).unwrap();
    let mut lines: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    // Walk the file structure to the pending section: header, seed,
    // ledger, three goods-ledger lines, group count, groups, wild,
    // deposits, stocks, peoples, dials, leaders, memories.
    let n_groups: usize = lines[6].parse().unwrap();
    let mut i = 7 + n_groups;
    i += 3 * nexterra_core::land::REGIONS;
    let n_peoples: usize = lines[i].parse().unwrap();
    i += 1 + n_peoples * 8;
    // The leaders section: one line per people, plus eight dial lines
    // when a leader stands.
    for _ in 0..n_peoples {
        let has = lines[i]
            .split(' ')
            .next()
            .unwrap()
            .parse::<i64>()
            .unwrap();
        i += 1;
        if has == 1 {
            i += 8;
        }
    }
    for _ in 0..n_groups {
        let c: usize = lines[i].parse().unwrap();
        i += 1 + c;
    }
    // Now at the pending section: corrupt the first pending line by
    // putting the dial out of range.
    let mut found = false;
    for _ in 0..n_groups {
        let c: usize = lines[i].parse().unwrap();
        i += 1;
        if !found && c > 0 {
            let parts: Vec<&str> = lines[i].split(' ').collect();
            lines[i] = format!("{} 99 {} {}", parts[0], parts[2], parts[3]);
            found = true;
        }
        i += c;
    }
    assert!(found, "no pending line found");
    std::fs::write(&p, lines.join("\n") + "\n").unwrap();
    assert!(load(&p).is_err());
    let _ = std::fs::remove_file(&p);
}