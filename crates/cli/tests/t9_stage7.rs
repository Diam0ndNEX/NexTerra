// S7.3 at the command line: the families command, and the done-when
// check that every death matches the event log.
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_nexterra")
}

fn run(args: &[&str]) -> String {
    let out = Command::new(bin())
        .args(args)
        .output()
        .expect("run nexterra");
    assert!(
        out.status.success(),
        "nexterra {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn families_command_runs_and_matches_the_log() {
    let out = run(&["families", "--seed", "3", "--years", "150"]);
    assert!(
        out.contains("families of seed 3"),
        "families output odd: {}",
        out
    );
    // The done-when line: every death must match the event log.
    assert!(
        out.contains("match the log"),
        "no log-match line: {}",
        out
    );
    assert!(
        !out.contains("1 do not") && !out.contains("2 do not") && !out.contains("3 do not"),
        "deaths that do not match the log: {}",
        out
    );
}

#[test]
fn families_command_is_deterministic() {
    let a = run(&["families", "--seed", "3", "--years", "100"]);
    let b = run(&["families", "--seed", "3", "--years", "100"]);
    assert_eq!(a, b, "the same seed must give the same families");
}

#[test]
fn families_of_different_seeds_differ() {
    let a = run(&["families", "--seed", "3", "--years", "100"]);
    let b = run(&["families", "--seed", "4", "--years", "100"]);
    assert_ne!(a, b, "different seeds must give different families");
}