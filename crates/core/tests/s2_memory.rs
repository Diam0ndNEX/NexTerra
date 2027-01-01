//! S2.5 memory tests: the eight-strongest bank, the yearly fade, the
//! events that create memories, and the save format that carries them.

use nexterra_core::actions::Action;
use nexterra_core::memory::{
    Memory, Memories, FADE_PER_YEAR, MAX_MEMORIES, MEM_DEATHS, MEM_MOVE, MEM_PROTEST,
    MEM_STARVATION,
};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn mem(kind: i64, year: i64, strength: i64) -> Memory {
    Memory { kind, year, strength, who: 0 }
}

fn bank(strengths: &[i64]) -> Memories {
    let mut m = Memories::new();
    for (i, s) in strengths.iter().enumerate() {
        m.remember(mem(MEM_STARVATION, i as i64, *s));
    }
    m
}

fn anger_high(w: &mut World) {
    for g in w.groups.iter_mut() {
        g.feelings.anger = 800;
    }
}

fn anger_low(w: &mut World) {
    for g in w.groups.iter_mut() {
        g.feelings.anger = 100;
    }
}

#[test]
fn the_bank_holds_eight_strongest() {
    // Ten memories of growing strength: the two weakest are forgotten.
    let m = bank(&[100, 200, 300, 400, 500, 600, 700, 800, 900, 950]);
    assert_eq!(m.items.len(), MAX_MEMORIES);
    // Strongest first, and the weak newcomers pushed the oldest weak
    // memories out.
    let strengths: Vec<i64> = m.items.iter().map(|x| x.strength).collect();
    assert_eq!(strengths, vec![950, 900, 800, 700, 600, 500, 400, 300]);
}

#[test]
fn a_weaker_new_memory_is_dropped() {
    let mut m = bank(&[900, 800, 700, 600, 500, 400, 300, 200]);
    m.remember(mem(MEM_DEATHS, 3, 150));
    assert_eq!(m.items.len(), MAX_MEMORIES);
    assert!(m.items.iter().all(|x| x.kind != MEM_DEATHS));
    assert_eq!(m.items[0].strength, 900);
}

#[test]
fn a_stronger_new_memory_replaces_the_weakest() {
    let mut m = bank(&[900, 800, 700, 600, 500, 400, 300, 200]);
    m.remember(mem(MEM_MOVE, 5, 250));
    assert_eq!(m.items.len(), MAX_MEMORIES);
    // The 200 is gone; the move memory took its place, strongest first.
    assert!(!m.items.iter().any(|x| x.strength == 200));
    assert!(m.items.iter().any(|x| x.kind == MEM_MOVE && x.strength == 250));
    let strengths: Vec<i64> = m.items.iter().map(|x| x.strength).collect();
    assert!(strengths.windows(2).all(|w| w[0] >= w[1]));
}

#[test]
fn zero_and_out_of_range_strengths_are_not_remembered() {
    let mut m = Memories::new();
    m.remember(mem(MEM_STARVATION, 0, 0));
    m.remember(mem(MEM_STARVATION, 0, 1001));
    m.remember(mem(MEM_STARVATION, 0, -5));
    assert_eq!(m.items.len(), 0);
}

#[test]
fn strength_fades_every_year_and_faded_memories_leave() {
    let mut m = bank(&[300, 200, 100]);
    m.fade_year();
    let strengths: Vec<i64> = m.items.iter().map(|x| x.strength).collect();
    assert_eq!(strengths, vec![250, 150, 50]);
    m.fade_year();
    // 50 - 50 = 0: the weakest memory is forgotten, the order stays.
    let strengths: Vec<i64> = m.items.iter().map(|x| x.strength).collect();
    assert_eq!(strengths, vec![200, 100]);
    m.fade_year();
    assert_eq!(m.items.len(), 2); // [150, 50] still alive
    m.fade_year();
    assert_eq!(m.items.len(), 1); // the 50 faded away
    m.fade_year();
    assert_eq!(m.items.len(), 1); // [50] still alive
    m.fade_year();
    assert_eq!(m.items.len(), 0); // the last memory faded away
    // Fading an empty bank is fine.
    m.fade_year();
    assert_eq!(m.items.len(), 0);
    assert!(FADE_PER_YEAR > 0);
}

#[test]
fn a_long_run_remembers_and_keeps_the_rules() {
    let mut w = World::new(1);
    for _ in 0..100 * 52 {
        w.step();
    }
    let year = (w.tick / 52) as i64;
    let mut total = 0;
    for g in w.groups.iter() {
        let items = &g.memories.items;
        assert!(items.len() <= MAX_MEMORIES);
        assert!(items.windows(2).all(|p| p[0].strength >= p[1].strength));
        for m in items {
            assert!(m.kind >= 1 && m.kind <= 4);
            assert!(m.year >= 0 && m.year <= year);
            assert!(m.strength >= 1 && m.strength <= 1000);
            total += 1;
        }
    }
    // 100 years of a real world produce memories: famines and deaths
    // happen, and every one of them is counted.
    assert!(total > 0, "no memories after 100 years");
    assert!(w.balanced());
}

#[test]
fn a_protest_episode_is_remembered_once() {
    let mut w = World::new(1);
    // One angry wave decides, decides again while still angry, calms
    // down, and gets angry again.
    anger_high(&mut w);
    w.decide_actions();
    let protests = w
        .groups
        .iter()
        .filter(|g| g.choice.action == Action::Protest)
        .count();
    assert!(protests >= 1);
    w.decide_actions(); // still protesting: no second memory
    w.decide_actions();
    anger_low(&mut w);
    w.decide_actions();
    anger_high(&mut w);
    w.decide_actions(); // a new episode: remembered again
    let mut protest_memories = 0;
    for g in w.groups.iter() {
        for m in g.memories.items.iter() {
            if m.kind == MEM_PROTEST {
                protest_memories += 1;
            }
        }
    }
    // Each group remembers at most the two episodes here, never one per
    // week.
    assert!(protest_memories >= 2);
    assert!(protest_memories <= 2 * w.groups.len());
    for g in w.groups.iter() {
        let n = g.memories.items.iter().filter(|m| m.kind == MEM_PROTEST).count();
        assert!(n <= 2);
    }
}

#[test]
fn a_move_episode_is_remembered_once() {
    let mut w = World::new(2);
    for g in w.groups.iter_mut() {
        g.feelings.hunger = 600;
    }
    w.dials[0].move_early.value = 1000;
    w.decide_actions();
    let moves = w
        .groups
        .iter()
        .filter(|g| g.choice.action == Action::Move)
        .count();
    assert!(moves >= 1);
    w.decide_actions();
    w.decide_actions();
    let mut move_memories = 0;
    for g in w.groups.iter() {
        for m in g.memories.items.iter() {
            if m.kind == MEM_MOVE {
                move_memories += 1;
            }
        }
    }
    assert!(move_memories >= 1);
    assert!(move_memories <= w.groups.len());
}

#[test]
fn save_load_and_hash_carry_memories() {
    let p = std::env::temp_dir().join("nexterra_s2_memory.txt");
    let mut a = World::new(3);
    for _ in 0..60 * 52 {
        a.step();
    }
    save(&a, &p).unwrap();
    let mut b = load(&p).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.hash(), b.hash());
    // The hash notices a memory change.
    let mut c = World::new(3);
    let h0 = c.hash();
    c.groups[0].memories.remember(mem(MEM_STARVATION, 1, 400));
    assert_ne!(c.hash(), h0);
    // A loaded world keeps stepping with its memories intact.
    for _ in 0..52 {
        a.step();
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
    assert!(a.balanced());
    let _ = std::fs::remove_file(&p);
}

#[test]
fn bad_memory_lines_are_rejected() {
    let p = std::env::temp_dir().join("nexterra_s2_memory_bad.txt");
    let mut w = World::new(1);
    for _ in 0..60 * 52 {
        w.step();
    }
    save(&w, &p).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    // Corrupt the first memory line: strength out of range. Memory lines
    // are the only four-column lines in the file.
    let mut broken = String::new();
    let mut replaced = false;
    for line in text.lines() {
        let parts: Vec<&str> = line.split(' ').collect();
        if !replaced && parts.len() == 4 {
            broken.push_str("1 0 9999 0\n");
            replaced = true;
        } else {
            broken.push_str(line);
            broken.push('\n');
        }
    }
    assert!(replaced, "no memory line found to corrupt");
    std::fs::write(&p, &broken).unwrap();
    assert!(load(&p).is_err());
    let _ = std::fs::remove_file(&p);
}

#[test]
fn memories_never_break_the_books() {
    for seed in 1..=4 {
        let mut w = World::new(seed);
        for _ in 0..200 * 52 {
            w.step();
            assert!(w.balanced(), "seed {} unbalanced", seed);
        }
    }
}