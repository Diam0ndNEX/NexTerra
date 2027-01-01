//! S2.8 event log tests: recording, causes, the squash rule, the save
//! format and a long run.

use nexterra_core::events::{
    EventLog, EV_DEATH_SPIKE, EV_FAMINE, EV_GROUP_DEATH, EV_MERGE, SMALL_EVENT,
};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

#[test]
fn record_assigns_ids_and_recent_finds_the_newest() {
    let mut log = EventLog::new();
    let a = log.record(10, 2, EV_FAMINE, 30, -1);
    let b = log.record(12, 2, EV_DEATH_SPIKE, 3, a);
    let c = log.record(20, 3, EV_MERGE, 5, -1);
    assert_eq!((a, b, c), (0, 1, 2));
    // The newest famine of region 2 within four years of year 12.
    assert_eq!(log.recent(EV_FAMINE, 2, 12, 4), a);
    // Outside the window: nothing.
    assert_eq!(log.recent(EV_FAMINE, 2, 20, 4), -1);
    // A different region: nothing.
    assert_eq!(log.recent(EV_FAMINE, 3, 12, 10), -1);
    // The death spike cites the famine.
    assert_eq!(log.events[1].cause, a);
}

#[test]
fn squash_keeps_cited_events_and_totals_the_rest() {
    let mut log = EventLog::new();
    // Three small old events in region 1 at year 10; the second one is
    // cited by a recent event.
    let e1 = log.record(10, 1, EV_MERGE, 10, -1);
    let e2 = log.record(10, 1, EV_MERGE, 20, -1);
    let e3 = log.record(10, 1, EV_MERGE, 30, -1);
    // One large old event: too big to squash.
    let big = log.record(10, 1, EV_MERGE, SMALL_EVENT, -1);
    // A recent event citing e2.
    log.record(250, 1, EV_GROUP_DEATH, 5, e2);
    // Squash at year 251: everything at or before year 51 that is small
    // and uncited goes.
    log.squash(251);
    // e1 and e3 are gone; e2, the big event and the recent event stay.
    assert!(!log.events.iter().any(|e| e.id == e1));
    assert!(!log.events.iter().any(|e| e.id == e3));
    assert!(log.events.iter().any(|e| e.id == e2));
    assert!(log.events.iter().any(|e| e.id == big));
    assert!(log.events.iter().any(|e| e.year == 250));
    // e1 and e3 became one total: year 10, kind MERGE, size 40, no place.
    let totals: Vec<_> = log.events.iter().filter(|e| e.place == -1).collect();
    assert_eq!(totals.len(), 1);
    assert_eq!(totals[0].year, 10);
    assert_eq!(totals[0].kind, EV_MERGE);
    assert_eq!(totals[0].size, 40);
    assert_eq!(totals[0].cause, -1);
    // The log stays sorted by year.
    for w in log.events.windows(2) {
        assert!(w[0].year <= w[1].year);
    }
}

#[test]
fn squash_boundary_is_inclusive() {
    let mut log = EventLog::new();
    // An event exactly at the cutoff year squashes; one year newer stays.
    let old = log.record(51, 1, EV_MERGE, 10, -1); // 251 - 200
    let newer = log.record(52, 1, EV_MERGE, 10, -1);
    log.squash(251);
    assert!(!log.events.iter().any(|e| e.id == old));
    assert!(log.events.iter().any(|e| e.id == newer));
}

#[test]
fn a_starving_world_records_famines_and_spikes_that_cite_them() {
    let mut w = World::new(1);
    w.step(); // the year block runs; wetness is now fixed
    w.wetness = 0;
    for i in 0..w.wild.len() {
        w.wild[i] = 0;
    }
    for g in w.groups.iter_mut() {
        // The food that leaves the stores counts as spoiled, so the
        // books stay balanced.
        w.ledger.spoiled += g.band.store;
        g.band.store = 0;
        g.band.hunger = 699;
    }
    for _ in 0..100 {
        w.step();
    }
    // A famine event stands for the crossing.
    let famines: Vec<_> = w
        .events
        .events
        .iter()
        .filter(|e| e.kind == EV_FAMINE)
        .cloned()
        .collect();
    assert!(!famines.is_empty(), "no famine in 100 starving weeks");
    // Every cause that stands is sound: a death spike cites a famine of
    // its region within four years, a group death cites a famine or a
    // death spike within ten years.
    for e in w.events.events.iter() {
        if e.cause < 0 {
            continue;
        }
        let cause = w.events.events.iter().find(|c| c.id == e.cause).unwrap();
        match e.kind {
            EV_DEATH_SPIKE => {
                assert_eq!(cause.kind, EV_FAMINE);
                assert_eq!(cause.place, e.place);
                assert!(cause.year >= e.year - 4);
            }
            EV_GROUP_DEATH => {
                assert!(cause.kind == EV_FAMINE || cause.kind == EV_DEATH_SPIKE);
                assert_eq!(cause.place, e.place);
                assert!(cause.year >= e.year - 10);
            }
            _ => {}
        }
    }
    assert!(w.balanced());
}

#[test]
fn save_load_carries_the_event_log() {
    let p = std::env::temp_dir().join("nexterra_s2_events.txt");
    let mut a = World::new(2);
    for _ in 0..30 * 52 {
        a.step();
    }
    // Force two events, the second citing the first, so the section is
    // never empty and the cause chain is real.
    let id = a.events.record(30, 0, EV_FAMINE, 12, -1);
    a.events.record(30, 0, EV_GROUP_DEATH, 5, id);
    // The records went straight into the log, so the cause caches are
    // rebuilt from it, exactly as a loaded file rebuilds them.
    a.rebuild_event_caches();
    save(&a, &p).unwrap();
    let mut b = load(&p).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.hash(), b.hash());
    for _ in 0..10 {
        a.step();
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
    let _ = std::fs::remove_file(&p);
}

#[test]
fn bad_event_lines_are_rejected() {
    let p = std::env::temp_dir().join("nexterra_s2_events_bad.txt");
    let mut w = World::new(1);
    for _ in 0..10 * 52 {
        w.step();
    }
    w.events.record(10, 0, EV_FAMINE, 12, -1);
    save(&w, &p).unwrap();
    // Corrupt the last event line: kind 99 is not a kind.
    let text = std::fs::read_to_string(&p).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let n = lines.len();
    let parts: Vec<&str> = lines[n - 1].split(' ').collect();
    lines[n - 1] = format!(
        "{} {} {} 99 {} {}",
        parts[0], parts[1], parts[2], parts[4], parts[5]
    );
    std::fs::write(&p, lines.join("\n") + "\n").unwrap();
    assert!(load(&p).is_err());
    let _ = std::fs::remove_file(&p);
}

#[test]
fn the_event_log_joins_the_hash() {
    let mut a = World::new(1);
    let mut b = World::new(1);
    for _ in 0..52 {
        a.step();
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
    b.events.record(1, 0, EV_MERGE, 3, -1);
    assert_ne!(a.hash(), b.hash());
}

#[test]
fn a_long_run_keeps_the_log_sound() {
    let mut w = World::new(1);
    for _ in 0..300 * 52 {
        w.step();
        assert!(w.balanced());
    }
    // Ids stay unique.
    let mut seen: Vec<i64> = w.events.events.iter().map(|e| e.id).collect();
    seen.sort();
    for i in 1..seen.len() {
        assert!(seen[i] > seen[i - 1], "duplicate id");
    }
    // The log stays sorted by year, and every cause stands before its
    // event.
    let mut prev_year = i64::MIN;
    for e in w.events.events.iter() {
        assert!(e.year >= prev_year);
        assert!(e.cause == -1 || (e.cause >= 0 && e.cause < e.id));
        prev_year = e.year;
    }
}