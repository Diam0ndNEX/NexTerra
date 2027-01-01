use std::process::Command;
fn run(args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nexterra")).args(args).output().unwrap();
    (o.status.success(), String::from_utf8(o.stdout).unwrap())
}
#[test]
fn run_prints_a_line_every_ten_years_and_a_fingerprint() {
    let (ok, out) = run(&["run", "--seed", "1", "--years", "50"]);
    assert!(ok);
    let l: Vec<&str> = out.lines().collect();
    assert_eq!(l.len(), 6, "{out}");
    assert!(l[0].starts_with("year 10 people ") && l[4].starts_with("year 50 people "));
    assert!(l[0].contains(" bands ") && l[0].contains(" food ") && l[0].contains(" wetness "));
    let f = l[5].strip_prefix("fingerprint ").unwrap();
    assert!(f.len() == 16 && f.chars().all(|c| c.is_ascii_hexdigit()));
}
#[test]
fn stopping_and_resuming_changes_nothing() {
    let p = std::env::temp_dir().join("nexterra_t8.txt");
    let p = p.to_str().unwrap();
    let whole = run(&["run", "--seed", "4", "--years", "40"]).1;
    assert!(run(&["run", "--seed", "4", "--years", "20", "--save", p]).0);
    let rest = run(&["resume", "--save", p, "--years", "20"]).1;
    assert_eq!(whole.lines().last(), rest.lines().last());
}
#[test]
fn wrong_arguments_fail_politely() {
    assert!(!run(&["run", "--seed", "abc"]).0);
    assert!(!run(&["dance"]).0);
    assert!(!run(&["resume", "--save", "/does/not/exist", "--years", "1"]).0);
}
#[test]
fn why_walks_the_cause_chain() {
    let p = std::env::temp_dir().join("nexterra_t8_why.txt");
    let p = p.to_str().unwrap();
    // Build a world in-process and record two events, the second
    // citing the first.
    let mut w = nexterra_core::world::World::new(1);
    for _ in 0..30 * 52 {
        w.step();
    }
    let first = w.events.record(30, 0, nexterra_core::events::EV_FAMINE, 12, -1);
    let second = w.events.record(30, 0, nexterra_core::events::EV_GROUP_DEATH, 5, first);
    nexterra_core::save::save(&w, std::path::Path::new(p)).unwrap();
    // why on the second event prints it, then its cause.
    let second_s = second.to_string();
    let (ok, out) = run(&["why", "--save", p, second_s.as_str()]);
    assert!(ok, "{out}");
    let l: Vec<&str> = out.lines().collect();
    assert_eq!(l.len(), 2, "{out}");
    assert!(
        l[0].starts_with(&format!("event {second} year 30 place 0 kind 1 size 5 cause {first}")),
        "{out}"
    );
    assert!(
        l[1].starts_with(&format!("event {first} year 30 place 0 kind 6 size 12 cause -1")),
        "{out}"
    );
    // why on an unknown id says it is gone.
    let (ok, out) = run(&["why", "--save", p, "9999"]);
    assert!(ok);
    assert_eq!(out.trim(), "event 9999 is gone (squashed away)");
    // why with no event number fails.
    assert!(!run(&["why"]).0);
    let _ = std::fs::remove_file(p);
}
