//! nexterra: run a world for a number of years, print every ten, fingerprint it.

mod serve;

use std::path::Path;
use std::process::exit;

use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn usage() -> &'static str {
    "usage: nexterra run --seed N --years N [--save FILE]
       nexterra resume --save FILE --years N
       nexterra why [--seed N --years N | --save FILE] EVENT_NUMBER
       nexterra serve --seed N [--port 8080] [--lan]
       nexterra survey --worlds N --years N"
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
    event_id: Option<i64>,
    port: u16,
    lan: bool,
    worlds: u64,
}

fn parse_number(flag: &str, s: &str) -> u64 {
    match s.parse::<u64>() {
        Ok(n) => n,
        Err(_) => fail(&format!("{flag} wants a number, got \"{s}\"")),
    }
}

fn parse(args: &[String]) -> Args {
    let command = match args.first() {
        Some(c)
            if c == "run" || c == "resume" || c == "why" || c == "serve" || c == "survey" =>
        {
            c.clone()
        }
        _ => fail(&format!("unknown command {:?}", args.first())),
    };
    let mut seed = 1u64;
    let mut years = 100u64;
    let mut save: Option<String> = None;
    let mut event_id: Option<i64> = None;
    let mut port = 8080u16;
    let mut lan = false;
    let mut worlds = 100u64;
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
            "--port" => {
                if command != "serve" {
                    fail("only serve takes --port");
                }
                i += 1;
                let n = parse_number("--port", args.get(i).map(|s| s.as_str()).unwrap_or(""));
                port = match u16::try_from(n) {
                    Ok(p) => p,
                    Err(_) => fail("--port wants a number up to 65535"),
                };
            }
            "--lan" => {
                if command != "serve" {
                    fail("only serve takes --lan");
                }
                lan = true;
            }
            "--worlds" => {
                if command != "survey" {
                    fail("only survey takes --worlds");
                }
                i += 1;
                worlds = parse_number("--worlds", args.get(i).map(|s| s.as_str()).unwrap_or(""));
            }
            other => {
                // why takes one trailing event number.
                if command == "why" && event_id.is_none() {
                    event_id = Some(match other.parse::<i64>() {
                        Ok(n) => n,
                        Err(_) => fail(&format!("why wants an event number, got \"{other}\"")),
                    });
                } else {
                    fail(&format!("unknown option \"{other}\""));
                }
            }
        }
        i += 1;
    }
    if command == "resume" && save.is_none() {
        fail("resume needs --save FILE");
    }
    if command == "why" {
        match event_id {
            None => fail("why needs an event number"),
            Some(id) if id < 0 => fail("the event number cannot be negative"),
            _ => {}
        }
    }
    Args { command, seed, years, save, event_id, port, lan, worlds }
}

fn report(w: &World) {
    let bands = w.homes().len();
    println!("year {} people {} bands {} food {} wetness {}",
        w.year(), w.people(), bands, w.food(), w.wetness);
}

fn do_save(w: &World, path: &str) {
    if let Err(e) = save(w, Path::new(path)) {
        fail(&format!("cannot write \"{path}\": {e}"));
    }
}

/// Print one event, then walk its cause chain backwards. The world is
/// already built, so this only reads the log.
fn do_why(w: &World, event_id: i64) {
    let mut cur = event_id;
    loop {
        match w.events.events.iter().find(|e| e.id == cur) {
            Some(e) => {
                println!(
                    "event {} year {} place {} kind {} size {} cause {}",
                    e.id, e.year, e.place, e.kind, e.size, e.cause
                );
                if e.cause < 0 {
                    break;
                }
                cur = e.cause;
            }
            None => {
                println!("event {} is gone (squashed away)", cur);
                break;
            }
        }
    }
}

/// S3.11: survey. Run worlds on several cores, one world per core,
/// and print a table of population, countries, the largest country,
/// wars and collapses.
fn do_survey(worlds: u64, years: u64) {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .max(1);
    let next = Arc::new(AtomicU64::new(1));
    let (tx, rx) = std::sync::mpsc::channel();
    let mut handles = Vec::new();
    for _ in 0..cores.min(worlds as usize) {
        let next = next.clone();
        let tx = tx.clone();
        let h = std::thread::spawn(move || {
            loop {
                let seed = next.fetch_add(1, Ordering::SeqCst);
                if seed > worlds {
                    break;
                }
                let mut w = World::new(seed);
                for _ in 0..years {
                    for _ in 0..52 {
                        w.step();
                    }
                }
                let (population, countries, largest, wars, collapses) = w.survey_stats();
                if tx.send((seed, population, countries, largest, wars, collapses)).is_err() {
                    break;
                }
            }
        });
        handles.push(h);
    }
    drop(tx);
    let mut done = 0u64;
    let mut half_land = 0u64;
    let mut rows: Vec<(u64, i64, usize, i64, usize, usize)> = Vec::new();
    for (seed, population, countries, largest, wars, collapses) in rx.iter() {
        let pct = largest * 100 / REGIONS_LAND;
        if largest * 2 <= REGIONS_LAND as i64 {
            half_land += 1;
        }
        rows.push((seed, population, countries, largest, wars, collapses));
        done += 1;
        println!(
            "seed {}: population {} countries {} largest {} ({}% of the land) wars {} collapses {}",
            seed, population, countries, largest, pct, wars, collapses
        );
        if done % 10 == 0 {
            println!("... {done} of {worlds} worlds done");
        }
    }
    for h in handles {
        let _ = h.join();
    }
    println!(
        "worlds where the largest country holds at most half the land: {half_land} of {done}"
    );
}

const REGIONS_LAND: i64 = 500;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = parse(&args);
    if a.command == "survey" {
        do_survey(a.worlds, a.years);
        return;
    }
    if a.command == "serve" {
        serve::run(a.seed, a.port, a.lan);
        return;
    }
    if a.command == "why" {
        // why reads the log of a world: either a saved one, or a fresh
        // run, which is deterministic and gives the same log.
        let w = if let Some(path) = &a.save {
            match load(Path::new(path)) {
                Ok(w) => w,
                Err(e) => fail(&format!("cannot read \"{path}\": {e}")),
            }
        } else {
            let mut w = World::new(a.seed);
            for _ in 0..a.years {
                for _ in 0..52 {
                    w.step();
                }
            }
            w
        };
        do_why(&w, a.event_id.unwrap());
        return;
    }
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
