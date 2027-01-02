// S5: the god, split, stories and jump commands.
use std::process::Command;
fn run(args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nexterra"))
        .args(args)
        .output()
        .unwrap();
    (o.status.success(), String::from_utf8(o.stdout).unwrap())
}

#[test]
fn the_god_command_reports_its_action() {
    let (ok, out) = run(&["god", "--seed", "1", "--years", "50", "--god", "10:rain"]);
    assert!(ok, "{out}");
    assert!(out.contains("god actions applied: 1"), "{out}");
    assert!(out.contains("fingerprint "), "{out}");
}

#[test]
fn the_god_command_needs_an_action() {
    let (ok, _) = run(&["god", "--seed", "1", "--years", "10"]);
    assert!(!ok);
}

#[test]
fn the_god_command_rejects_a_bad_kind() {
    let (ok, _) = run(&["god", "--seed", "1", "--years", "10", "--god", "10:hail"]);
    assert!(!ok);
}

#[test]
fn the_stories_command_tells_stories() {
    let (ok, out) = run(&["stories", "--seed", "1", "--years", "300"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("top stories") || out.contains("no stories"),
        "{out}"
    );
}

#[test]
fn the_jump_command_stops_on_something_important() {
    let (ok, out) = run(&["jump", "--seed", "1", "--years", "300"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("jumped") || out.contains("nothing important"),
        "{out}"
    );
}

#[test]
fn the_split_command_compares_two_histories() {
    let (ok, out) = run(&[
        "split",
        "--seed",
        "1",
        "--years",
        "100",
        "--at",
        "50",
        "--god",
        "2700:plague",
    ]);
    assert!(ok, "{out}");
    assert!(out.contains("control") && out.contains("action"), "{out}");
}
