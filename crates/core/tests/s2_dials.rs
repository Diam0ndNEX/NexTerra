//! S2.3 dials: eight habit knobs per people, 0 to 1000, each with a minimum,
//! a maximum and a top speed of at most 10 points a year.

use nexterra_core::dials::{Dial, Dials, DIAL_TOP_MAX};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

#[test]
fn dials_start_neutral_with_spec_limits() {
    let d = Dials::new(500);
    for v in d.values() {
        assert_eq!(v, 500);
    }
    for used in d.used() {
        assert_eq!(used, 0);
    }
    assert_eq!(d.protest.min, 0);
    assert_eq!(d.protest.max, 1000);
    assert_eq!(d.protest.top, DIAL_TOP_MAX);
    assert_eq!(DIAL_TOP_MAX, 10, "the spec's ceiling");
}

#[test]
fn push_clamps_to_the_range() {
    // top 2000 so the speed budget never binds: this tests the range only.
    let mut d = Dial { value: 500, min: 0, max: 1000, top: 2000, used: 0 };
    assert_eq!(d.push(600), 500);
    assert_eq!(d.value, 1000);
    assert_eq!(d.push(-2000), -1000);
    assert_eq!(d.value, 0);
}

#[test]
fn push_respects_the_top_speed() {
    let mut d = Dial::new(500, 10);
    assert_eq!(d.push(6), 6);
    assert_eq!(d.push(6), 4, "only the speed left this year");
    assert_eq!(d.push(5), 0, "the year's speed is spent");
    assert_eq!(d.value, 510);
    assert_eq!(d.used, 10);
}

#[test]
fn pushing_down_also_spends_the_speed() {
    let mut d = Dial::new(500, 10);
    assert_eq!(d.push(-15), -10);
    assert_eq!(d.value, 490);
    assert_eq!(d.push(-5), 0);
    assert_eq!(d.used, 10);
}

#[test]
fn a_new_year_restores_the_speed() {
    let mut d = Dial::new(500, 10);
    d.push(10);
    d.new_year();
    assert_eq!(d.used, 0);
    assert_eq!(d.push(10), 10);
    let mut ds = Dials::new(500);
    ds.protest.push(3);
    ds.courage.push(-4);
    ds.new_year();
    for used in ds.used() {
        assert_eq!(used, 0);
    }
}

#[test]
fn world_starts_with_thirty_neutral_peoples() {
    let w = World::new(1);
    assert_eq!(w.dials.len(), 30, "thirty peoples at the start");
    for d in w.dials.iter() {
        for v in d.values() {
            assert_eq!(v, 500);
        }
    }
}

#[test]
fn moving_a_dial_changes_the_fingerprint() {
    let mut w = World::new(1);
    for _ in 0..52 {
        w.step();
    }
    let before = w.hash();
    assert_eq!(w.dials[0].protest.push(50), 10, "the top speed holds");
    assert_eq!(w.dials[0].protest.value, 510);
    assert_ne!(w.hash(), before, "dials are part of the history");
}

#[test]
fn save_and_load_keep_the_dials() {
    let p = std::env::temp_dir().join("nexterra_s2_dials.txt");
    let mut w = World::new(1);
    for _ in 0..52 * 3 {
        w.step();
    }
    w.dials[0].share_food.push(4);
    w.dials[0].courage.push(-3);
    save(&w, &p).unwrap();
    let w2 = load(&p).unwrap();
    assert_eq!(w2.dials.len(), 30);
    assert_eq!(w2.dials[0].values(), w.dials[0].values());
    assert_eq!(w2.dials[0].share_food.used, 4);
    assert_eq!(w2.dials[0].courage.used, 3);
    assert_eq!(w2.hash(), w.hash());
    // A world that loaded continues exactly, dials and all.
    let mut a = w;
    for _ in 0..200 {
        a.step();
    }
    let mut b = w2;
    for _ in 0..200 {
        b.step();
    }
    assert_eq!(a, b);
}

#[test]
fn broken_dial_lines_give_an_error() {
    let p = std::env::temp_dir().join("nexterra_s2_dials_bad.txt");
    let mut w = World::new(1);
    for _ in 0..52 {
        w.step();
    }
    save(&w, &p).unwrap();
    // Cut the dial block short: its first line is missing. The dials
    // section is governed by the people count, so a missing dial line
    // shifts every section after it and the load must fail. (Cutting
    // the file's last line no longer works: the event log ends the
    // file and loses a line without becoming malformed.)
    let text = std::fs::read_to_string(&p).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    let n_groups: usize = lines[6].parse().unwrap();
    // header, seed, ledger, three goods-ledger lines, groups, wild,
    // deposits, stocks, peoples count and dials count come first.
    let mut i = 7 + n_groups + 3 * nexterra_core::land::REGIONS;
    i += 2;
    lines.remove(i);
    std::fs::write(&p, lines.join("\n") + "\n").unwrap();
    assert!(load(&p).is_err(), "a missing dial line is malformed");
    // A dial value outside 0..1000 is malformed too.
    save(&w, &p).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    let bad = text.replace("500 0\n", "1001 0\n");
    std::fs::write(&p, &bad).unwrap();
    assert!(load(&p).is_err(), "a dial above 1000 is malformed");
}