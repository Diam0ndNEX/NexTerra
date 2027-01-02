// S6.4/S6.1/S6.3 at the command line: beliefs, myths and history.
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
fn beliefs_command_shows_explanations() {
    let out = run(&["beliefs", "--seed", "3", "--years", "200"]);
    // The command must run and say something about beliefs or religions.
    assert!(
        out.contains("believes") || out.contains("follows") || out.contains("event"),
        "beliefs output empty: {}",
        out
    );
}

#[test]
fn myths_command_runs() {
    let out = run(&["myths", "--seed", "3", "--years", "200"]);
    assert!(
        out.contains("legends") || out.is_empty(),
        "myths output odd: {}",
        out
    );
}

#[test]
fn history_command_writes_a_book() {
    let out = run(&["history", "--seed", "3", "--years", "200"]);
    assert!(
        out.contains("history book") || out.contains("nothing written down"),
        "history output odd: {}",
        out
    );
}

#[test]
fn history_bad_country_fails() {
    let out = Command::new(bin())
        .args(["history", "--seed", "3", "--years", "50", "--country", "99"])
        .output()
        .expect("run nexterra");
    assert!(!out.status.success(), "country 99 must not exist");
}
