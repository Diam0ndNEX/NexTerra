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
