//! nexterra: run a world for a number of years, print every ten, fingerprint it.

mod serve;

use std::path::Path;
use std::process::exit;

use nexterra_core::events;
use nexterra_core::god::{kind_from_name, GodAction, GOD_N};
use nexterra_core::history;
use nexterra_core::land::REGIONS;
use nexterra_core::rng::draw;
use nexterra_core::save::{load, save};
use nexterra_core::stories;
use nexterra_core::world::World;

fn usage() -> &'static str {
    "usage: nexterra run --seed N --years N [--save FILE]
       nexterra resume --save FILE --years N
       nexterra why [--seed N --years N | --save FILE] EVENT_NUMBER
       nexterra serve --seed N [--port 8080] [--lan]
       nexterra survey --worlds N --years N
       nexterra god --seed N --years N --god WEEK:KIND[:REGION[:PEOPLE]] ...
       nexterra split --seed N --years N [--at YEAR] [--god WEEK:KIND[:REGION[:PEOPLE]] ...] [--pairs N]
       nexterra stories --seed N --years N
       nexterra jump --seed N --years N
       nexterra beliefs --seed N --years N [--people P]
       nexterra myths --seed N --years N [--people P]
       nexterra history --seed N --years N [--country C]"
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
    gods: Vec<GodAction>,
    pairs: u64,
    at: u64,
    people: Option<u64>,
    country: Option<u64>,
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
            if c == "run"
                || c == "resume"
                || c == "why"
                || c == "serve"
                || c == "survey"
                || c == "god"
                || c == "split"
                || c == "stories"
                || c == "jump"
                || c == "beliefs"
                || c == "myths"
                || c == "history"
                || c == "families" =>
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
    let mut gods: Vec<GodAction> = Vec::new();
    let mut pairs = 0u64;
    let mut at = 0u64;
    let mut people: Option<u64> = None;
    let mut country: Option<u64> = None;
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
            "--god" => {
                if command != "god" && command != "split" {
                    fail("only god and split take --god");
                }
                i += 1;
                let spec = args.get(i).cloned().unwrap_or_default();
                let parts: Vec<&str> = spec.split(':').collect();
                if parts.len() < 2 {
                    fail(&format!(
                        "--god wants WEEK:KIND[:REGION[:PEOPLE]], got \"{spec}\""
                    ));
                }
                let week = match parts[0].parse::<u64>() {
                    Ok(n) => n,
                    Err(_) => fail(&format!("--god week wants a number, got \"{}\"", parts[0])),
                };
                let kind = match kind_from_name(parts[1]) {
                    Some(k) => k,
                    None => fail(&format!(
                        "--god wants rain, drought, plague, genius, prophet or sign, got \"{}\"",
                        parts[1]
                    )),
                };
                let region = if parts.len() > 2 {
                    parts[2].parse::<i64>().unwrap_or(-1)
                } else {
                    -1
                };
                let people = if parts.len() > 3 {
                    parts[3].parse::<i64>().unwrap_or(-1)
                } else {
                    -1
                };
                gods.push(GodAction {
                    week,
                    kind,
                    region,
                    people,
                });
            }
            "--people" => {
                if command != "beliefs" && command != "myths" {
                    fail("only beliefs and myths take --people");
                }
                i += 1;
                people = Some(parse_number(
                    "--people",
                    args.get(i).map(|s| s.as_str()).unwrap_or(""),
                ));
            }
            "--country" => {
                if command != "history" {
                    fail("only history takes --country");
                }
                i += 1;
                country = Some(parse_number(
                    "--country",
                    args.get(i).map(|s| s.as_str()).unwrap_or(""),
                ));
            }
            "--pairs" => {
                if command != "split" {
                    fail("only split takes --pairs");
                }
                i += 1;
                pairs = parse_number("--pairs", args.get(i).map(|s| s.as_str()).unwrap_or(""));
            }
            "--at" => {
                if command != "split" {
                    fail("only split takes --at");
                }
                i += 1;
                at = parse_number("--at", args.get(i).map(|s| s.as_str()).unwrap_or(""));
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
    if command == "god" && gods.is_empty() {
        fail("god needs at least one --god WEEK:KIND[:REGION[:PEOPLE]]");
    }
    gods.sort_by_key(|a| a.week);
    Args {
        command,
        seed,
        years,
        save,
        event_id,
        port,
        lan,
        worlds,
        gods,
        pairs,
        at,
        people,
        country,
    }
}

/// S5.1: run a world with god actions and print its fingerprint.
fn do_god(a: &Args) {
    let mut w = World::new(a.seed);
    w.god_actions = a.gods.clone();
    for _ in 0..a.years {
        for _ in 0..52 {
            w.step();
        }
    }
    let god_events = w
        .events
        .events
        .iter()
        .filter(|e| (19..=24).contains(&e.kind))
        .count();
    println!("fingerprint {:016x}", w.hash());
    println!(
        "god actions applied: {} god events: {}",
        w.god_done, god_events
    );
}

/// S5.3: the story finder over a finished world.
fn kind_name(kind: i64) -> &'static str {
    match kind {
        1 => "group death",
        2 => "migration",
        3 => "merge",
        4 => "protest",
        5 => "move",
        6 => "famine",
        7 => "death spike",
        8 => "leader rise",
        9 => "leader fall",
        10 => "discovery",
        11 => "people split",
        12 => "people join",
        13 => "war",
        14 => "conquest",
        15 => "union",
        16 => "breakaway",
        17 => "report",
        18 => "plague",
        19 => "rain from the sky",
        20 => "drought from the sky",
        21 => "plague from the sky",
        22 => "genius from the sky",
        23 => "prophet from the sky",
        24 => "sign from the sky",
        25 => "religion",
        26 => "myth",
        27 => "legend war",
        _ => "event",
    }
}

fn do_beliefs(a: &Args) {
    let mut w = World::new(a.seed);
    for _ in 0..a.years {
        for _ in 0..52 {
            w.step();
        }
    }
    let only = a.people.map(|p| p as usize);
    // Events two or more peoples explain: the log shows why.
    let mut shared: Vec<i64> = Vec::new();
    for bank in w.beliefs.iter() {
        for it in &bank.items {
            if it.event_id < 0 || shared.contains(&it.event_id) {
                continue;
            }
            let mut n = 0;
            for b2 in w.beliefs.iter() {
                if b2.items.iter().any(|x| x.event_id == it.event_id) {
                    n += 1;
                }
            }
            if n >= 2 {
                shared.push(it.event_id);
            }
        }
    }
    for eid in shared {
        if let Some(e) = w.events.events.iter().find(|e| e.id == eid) {
            println!(
                "event {} ({}): year {}, place {}, size {}",
                e.id,
                kind_name(e.kind),
                e.year,
                e.place,
                e.size
            );
            for (t, bank) in w.beliefs.iter().enumerate() {
                if let Some(p) = only {
                    if p != t {
                        continue;
                    }
                }
                if let Some(b) = bank.items.iter().find(|x| x.event_id == eid) {
                    let d = &w.dials[t];
                    println!("  {}", b.sentence(&w.names, &w.names[t]));
                    println!(
                        "    because: obey {}, trust leader {}, courage {}, trust strangers {}, death memory {}",
                        d.obey.value,
                        d.trust_leader.value,
                        d.courage.value,
                        d.trust_strangers.value,
                        w.death_memory(t)
                    );
                }
            }
        }
    }
    // Each people's beliefs and religion.
    for (t, bank) in w.beliefs.iter().enumerate() {
        if let Some(p) = only {
            if p != t {
                continue;
            }
        }
        if !bank.items.is_empty() {
            println!("people {} believes:", w.names[t]);
            for b in &bank.items {
                println!("  {}", b.sentence(&w.names, &w.names[t]));
            }
        }
        if let Some(r) = &w.religions[t] {
            println!("people {} follows: {}", w.names[t], r.rules_line());
        }
    }
}

/// S7.3: the families of a world: run it while watching every group,
/// then show the families, the people, and whether every death
/// matches the event log.
fn do_families(a: &Args) {
    let mut w = World::new(a.seed);
    // Watch every group every year, so families form as the world runs.
    for _year in 1..=a.years {
        for _ in 0..52 {
            w.step();
        }
        let now = w.year() as i64;
        for g in w.groups.iter() {
            let (ch, ad, ol) = (g.band.children, g.band.adults, g.band.old);
            w.people.see(w.seed, g.people_id, g.region, now, ch, ad, ol);
        }
    }
    println!(
        "families of seed {} after {} years: {} families, {} people",
        a.seed,
        a.years,
        w.people.families.len(),
        w.people.persons.len()
    );
    for f in w.people.families.iter() {
        let names: Vec<String> = f
            .members
            .iter()
            .map(|&m| w.people.persons[m].name.clone())
            .collect();
        let lost = f
            .members
            .iter()
            .filter(|&&m| !w.people.persons[m].alive)
            .count();
        println!(
            "family {} of people {} in region {}: {} ({} lost)",
            f.id,
            f.people_id,
            f.region,
            names.join(", "),
            lost
        );
    }
    let mut dead = 0usize;
    let mut matched = 0usize;
    let mut mismatched = 0usize;
    for p in w.people.persons.iter() {
        if p.alive {
            continue;
        }
        dead += 1;
        // The family's story must match the event log.
        let ok = w
            .events
            .events
            .iter()
            .any(|e| e.id == p.death_event && e.year == p.death_year && e.place as usize == p.region);
        if ok {
            matched += 1;
        } else {
            mismatched += 1;
        }
    }
    println!("{} deaths, {} match the log, {} do not", dead, matched, mismatched);
    if mismatched > 0 {
        std::process::exit(1);
    }
}

fn do_myths(a: &Args) {
    let mut w = World::new(a.seed);
    for _ in 0..a.years {
        for _ in 0..52 {
            w.step();
        }
    }
    let only = a.people.map(|p| p as usize);
    for (t, bank) in w.myths.iter().enumerate() {
        if let Some(p) = only {
            if p != t {
                continue;
            }
        }
        if bank.items.is_empty() {
            continue;
        }
        println!("people {} tells {} legends:", w.names[t], bank.items.len());
        for m in &bank.items {
            println!(
                "  {} (strength {}, magnitude {})",
                m.sentence(&w.names, &w.names[t]),
                m.strength,
                m.magnitude
            );
        }
    }
}

fn do_history(a: &Args) {
    let mut w = World::new(a.seed);
    for _ in 0..a.years {
        for _ in 0..52 {
            w.step();
        }
    }
    let country = match a.country {
        Some(c) => c as usize,
        None => {
            // The country holding the most regions.
            let mut best = 0usize;
            let mut best_n = 0i64;
            for ci in 0..w.countries.len() {
                let n = w.country_of.iter().filter(|&&x| x == ci as i64).count() as i64;
                if n > best_n {
                    best_n = n;
                    best = ci;
                }
            }
            best
        }
    };
    if country >= w.countries.len() {
        fail(&format!(
            "country {} does not exist (0..{})",
            country,
            w.countries.len().saturating_sub(1)
        ));
    }
    let mut out = String::new();
    history::print_book(&w, country, &mut out);
    print!("{}", out);
}

fn do_stories(a: &Args) {
    let mut w = World::new(a.seed);
    for _ in 0..a.years {
        for _ in 0..52 {
            w.step();
        }
    }
    let found = stories::find_stories(&w);
    if found.is_empty() {
        println!("no stories found in {} years of seed {}", a.years, a.seed);
        return;
    }
    println!("top stories of seed {} ({} found):", a.seed, found.len());
    for (i, s) in found.iter().take(10).enumerate() {
        println!(
            "{}. {} year {} place {} size {} score {}",
            i + 1,
            stories::story_name(s.kind),
            s.year,
            s.place,
            s.size,
            s.score
        );
        println!("   {}", s.sentences[0]);
        println!("   {}", s.sentences[1]);
    }
}

/// S5.6: jump ahead until something important happens.
fn do_jump(a: &Args) {
    let mut w = World::new(a.seed);
    let n0 = w.events.events.len();
    let start_year = w.year();
    loop {
        w.step();
        if w.events.events.len() > n0 {
            for e in &w.events.events[n0..] {
                if events::important(e.kind) {
                    println!(
                        "jumped {} years to year {}: event {} kind {} at place {} size {}",
                        w.year() - start_year,
                        w.year(),
                        e.id,
                        e.kind,
                        e.place,
                        e.size
                    );
                    println!("fingerprint {:016x}", w.hash());
                    return;
                }
            }
        }
        if w.year() as u64 >= start_year + a.years {
            println!("nothing important in {} years", a.years);
            println!("fingerprint {:016x}", w.hash());
            return;
        }
    }
}

/// The population of every region, for the split comparison.
fn region_pop(w: &World) -> Vec<i64> {
    let mut pop = vec![0i64; REGIONS];
    for g in &w.groups {
        pop[g.region] += g.band.adults + g.band.children + g.band.old;
    }
    pop
}

/// S5.2: two copies from the same week, on two cores, with and without
/// the god actions. Returns both fingerprints and both worlds.
fn run_pair(seed: u64, years: u64, at: u64, gods: &[GodAction]) -> (u64, u64, World, World) {
    let mut base = World::new(seed);
    for _ in 0..at {
        for _ in 0..52 {
            base.step();
        }
    }
    let mut a = base.clone();
    let mut b = base.clone();
    b.god_actions = gods.to_vec();
    std::thread::scope(|s| {
        let ta = s.spawn(move || {
            for _ in 0..(years - at) {
                for _ in 0..52 {
                    a.step();
                }
            }
            a
        });
        let tb = s.spawn(move || {
            for _ in 0..(years - at) {
                for _ in 0..52 {
                    b.step();
                }
            }
            b
        });
        let (a, b) = (ta.join().unwrap(), tb.join().unwrap());
        (a.hash(), b.hash(), a, b)
    })
}

/// S5.2: split time, compare, and tell the effect from luck.
fn do_split(a: &Args) {
    let at = if a.at == 0 { a.years / 2 } else { a.at };
    if at == 0 || at >= a.years {
        fail("--at wants a year between 1 and the total years");
    }
    let (ha, hb, wa, wb) = run_pair(a.seed, a.years, at, &a.gods);
    println!(
        "split seed {} at year {}: control {:016x} action {:016x} {}",
        a.seed,
        at,
        ha,
        hb,
        if ha == hb {
            "(identical)"
        } else {
            "(different)"
        }
    );
    if ha != hb {
        let pa = region_pop(&wa);
        let pb = region_pop(&wb);
        let mut diffs: Vec<(usize, i64, i64)> = Vec::new();
        for i in 0..REGIONS {
            if pa[i] != pb[i] {
                diffs.push((i, pa[i], pb[i]));
            }
        }
        diffs.sort_by_key(|d| -(d.1 - d.2).abs());
        println!("regions that differ (top {}):", diffs.len().min(10));
        for (i, x, y) in diffs.iter().take(10) {
            println!("  region {}: {} -> {} ({})", i, x, y, y - x);
        }
        let ea = wa.events.events.len();
        let eb = wb.events.events.len();
        println!("events: control {}, action {}", ea, eb);
    }
    // Ten more pairs in the background tell the effect from luck: the
    // control copy is deterministic, so any difference is the action.
    if a.pairs > 0 {
        for p in 0..a.pairs {
            let kind = 1 + (draw(a.seed, 70, p, 0) % GOD_N as u64) as i64;
            let week = at * 52 + 1 + draw(a.seed, 70, p, 1) % ((a.years - at) * 52);
            let action = GodAction {
                week,
                kind,
                region: -1,
                people: -1,
            };
            let (h1, h2, w1, w2) = run_pair(a.seed, a.years, at, &[action]);
            let pop_a = region_pop(&w1);
            let pop_b = region_pop(&w2);
            let delta: i64 = pop_a
                .iter()
                .zip(pop_b.iter())
                .map(|(x, y)| (y - x).abs())
                .sum();
            println!(
                "pair {}: {} at week {} -> {} ({} population points apart, events {} vs {})",
                p + 1,
                nexterra_core::god::name_from_kind(kind),
                week,
                if h1 == h2 { "identical" } else { "different" },
                delta,
                w1.events.events.len(),
                w2.events.events.len()
            );
        }
    }
}

fn report(w: &World) {
    let bands = w.homes().len();
    println!(
        "year {} people {} bands {} food {} wetness {}",
        w.year(),
        w.people(),
        bands,
        w.food(),
        w.wetness
    );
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
        let h = std::thread::spawn(move || loop {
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
            if tx
                .send((seed, population, countries, largest, wars, collapses))
                .is_err()
            {
                break;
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
    println!("worlds where the largest country holds at most half the land: {half_land} of {done}");
}

const REGIONS_LAND: i64 = 500;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = parse(&args);
    if a.command == "survey" {
        do_survey(a.worlds, a.years);
        return;
    }
    if a.command == "stories" {
        do_stories(&a);
        return;
    }
    if a.command == "jump" {
        do_jump(&a);
        return;
    }
    if a.command == "god" {
        do_god(&a);
        return;
    }
    if a.command == "split" {
        do_split(&a);
        return;
    }
    if a.command == "beliefs" {
        do_beliefs(&a);
        return;
    }
    if a.command == "myths" {
        do_myths(&a);
        return;
    }
    if a.command == "history" {
        do_history(&a);
        return;
    }
    if a.command == "families" {
        do_families(&a);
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
