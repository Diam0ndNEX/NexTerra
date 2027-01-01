//! nexterra: run a world for a number of years, print every ten, fingerprint it.

use std::path::Path;
use std::process::exit;

use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn usage() -> &'static str {
    "usage: nexterra run --seed N --years N [--save FILE]
       nexterra resume --save FILE --years N"
}

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    eprintln!("{}", usage());
    exit(2)
}

struct Args {
    command: String,
    seed: u64,
    years: u64,
    save: Option<String>,
}

fn parse_number(flag: &str, s: &str) -> u64 {
    match s.parse::<u64>() {
        Ok(n) => n,
        Err(_) => fail(&format!("{flag} wants a number, got \"{s}\"")),
    }
}

fn parse(args: &[String]) -> Args {
    let command = match args.first() {
        Some(c) if c == "run" || c == "resume" => c.clone(),
        _ => fail(&format!("unknown command {:?}", args.first())),
    };
    let mut seed = 1u64;
    let mut years = 100u64;
    let mut save: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                if command == "resume" {
                    fail("resume takes no --seed");
                }
                i += 1;
                seed = parse_number("--seed", args.get(i).map(|s| s.as_str()).unwrap_or(""));
            }
            "--years" => {
                i += 1;
                years = parse_number("--years", args.get(i).map(|s| s.as_str()).unwrap_or(""));
            }
            "--save" => {
                i += 1;
                save = Some(args.get(i).cloned().unwrap_or_default());
            }
            other => fail(&format!("unknown option \"{other}\"")),
        }
        i += 1;
    }
    if command == "resume" && save.is_none() {
        fail("resume needs --save FILE");
    }
    Args { command, seed, years, save }
}

fn report(w: &World) {
    let bands = w.bands.iter().filter(|b| b.people() > 0).count();
    println!("year {} people {} bands {} food {} wetness {}",
        w.year(), w.people(), bands, w.food(), w.wetness);
}

fn do_save(w: &World, path: &str) {
    if let Err(e) = save(w, Path::new(path)) {
        fail(&format!("cannot write \"{path}\": {e}"));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = parse(&args);
    let mut w = if a.command == "run" {
        World::new(a.seed)
    } else {
        let path = a.save.as_ref().unwrap();
        match load(Path::new(path)) {
            Ok(w) => w,
            Err(e) => fail(&format!("cannot read \"{path}\": {e}")),
        }
    };
    for _ in 0..a.years {
        for _ in 0..52 {
            w.step();
        }
        if w.year() % 10 == 0 {
            report(&w);
        }
        if w.year() % 100 == 0 {
            if let Some(path) = &a.save {
                do_save(&w, path);
            }
        }
    }
    if let Some(path) = &a.save {
        do_save(&w, path);
    }
    println!("fingerprint {:016x}", w.hash());
}
