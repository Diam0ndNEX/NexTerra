//! Save and load: plain text, numbers separated by one space.
//! The land is rebuilt from the seed; only the living world is saved.

use std::fs;
use std::io;
use std::path::Path;

use crate::world::World;
use crate::land::REGIONS;

pub const HEADER: &str = "nexterra 1";

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "bad save file")
}

fn parse_i64(s: &str) -> io::Result<i64> {
    s.parse::<i64>().map_err(|_| invalid())
}

fn parse_u64(s: &str) -> io::Result<u64> {
    s.parse::<u64>().map_err(|_| invalid())
}

fn cols<'a>(line: Option<&'a str>, n: usize) -> io::Result<Vec<&'a str>> {
    let parts: Vec<&str> = line.ok_or_else(invalid)?.split(' ').collect();
    if parts.len() != n {
        return Err(invalid());
    }
    Ok(parts)
}

pub fn save(w: &World, path: &Path) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let l = &w.ledger;
    let mut out = String::with_capacity(16 * 1024);
    out.push_str(HEADER);
    out.push('\n');
    out.push_str(&format!("{} {} {}\n", w.seed, w.tick, w.wetness));
    out.push_str(&format!("{} {} {} {} {} {} {}\n",
        l.start_people, l.births, l.deaths, l.start_food, l.gathered, l.eaten, l.spoiled));
    for i in 0..REGIONS {
        let b = &w.bands[i];
        out.push_str(&format!("{} {} {} {} {} {}\n",
            w.wild[i], b.children, b.adults, b.old, b.store, b.hunger));
    }
    fs::write(&tmp, out)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load(path: &Path) -> io::Result<World> {
    let text = fs::read_to_string(path)?;
    let mut lines = text.lines();
    let header = lines.next().ok_or_else(invalid)?;
    if header != HEADER {
        return Err(invalid());
    }
    let head = cols(lines.next(), 3)?;
    let seed = parse_u64(head[0])?;
    let tick = parse_u64(head[1])?;
    let wetness = parse_i64(head[2])?;
    let led = cols(lines.next(), 7)?;
    let mut w = World::new(seed);
    w.tick = tick;
    w.wetness = wetness;
    w.ledger.start_people = parse_i64(led[0])?;
    w.ledger.births = parse_i64(led[1])?;
    w.ledger.deaths = parse_i64(led[2])?;
    w.ledger.start_food = parse_i64(led[3])?;
    w.ledger.gathered = parse_i64(led[4])?;
    w.ledger.eaten = parse_i64(led[5])?;
    w.ledger.spoiled = parse_i64(led[6])?;
    for i in 0..REGIONS {
        let c = cols(lines.next(), 6)?;
        w.wild[i] = parse_i64(c[0])?;
        w.bands[i].children = parse_i64(c[1])?;
        w.bands[i].adults = parse_i64(c[2])?;
        w.bands[i].old = parse_i64(c[3])?;
        w.bands[i].store = parse_i64(c[4])?;
        w.bands[i].hunger = parse_i64(c[5])?;
    }
    if lines.next().is_some() {
        return Err(invalid());
    }
    Ok(w)
}
