//! Save and load: plain text, numbers separated by one space.
//! The land is rebuilt from the seed; only the living world is saved.
//! The header number goes up whenever the saved data changes.

use std::fs;
use std::io;
use std::path::Path;

use crate::actions::{Action, Choice};
use crate::dials::Dials;
use crate::feelings::Feelings;
use crate::group::{Group, Work};
use crate::land::REGIONS;
use crate::memory::{Memories, Memory, MAX_MEMORIES};
use crate::people::Band;
use crate::world::World;

pub const HEADER: &str = "nexterra 6";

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

fn parse_work(s: &str) -> io::Result<Work> {
    match s {
        "0" => Ok(Work::Hunter),
        "1" => Ok(Work::Gatherer),
        _ => Err(invalid()),
    }
}

pub fn save(w: &World, path: &Path) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let l = &w.ledger;
    let mut out = String::with_capacity(32 * 1024);
    out.push_str(HEADER);
    out.push('\n');
    out.push_str(&format!("{} {} {}\n", w.seed, w.tick, w.wetness));
    out.push_str(&format!(
        "{} {} {} {} {} {} {}\n",
        l.start_people, l.births, l.deaths, l.start_food, l.gathered, l.eaten, l.spoiled
    ));
    out.push_str(&format!("{}\n", w.groups.len()));
    for g in &w.groups {
        let b = &g.band;
        let f = &g.feelings;
        out.push_str(&format!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}\n",
            g.region,
            g.people_id,
            g.work.code(),
            b.children,
            b.adults,
            b.old,
            b.store,
            b.hunger,
            f.hunger,
            f.fear,
            f.anger,
            f.hope,
            f.loyalty,
            g.recent_deaths,
            g.choice.action.code(),
            g.choice.reason,
            g.choice.reason_value
        ));
    }
    for i in 0..REGIONS {
        out.push_str(&format!("{}\n", w.wild[i]));
    }
    // The dials of every people: one line per dial, value and speed used.
    out.push_str(&format!("{}\n", w.dials.len()));
    for d in &w.dials {
        for dial in [
            &d.save_food,
            &d.move_early,
            &d.protest,
            &d.obey,
            &d.trust_leader,
            &d.trust_strangers,
            &d.share_food,
            &d.courage,
        ] {
            out.push_str(&format!("{} {}\n", dial.value, dial.used));
        }
    }
    // The memories of every group: the count, then one line per memory.
    for g in &w.groups {
        out.push_str(&format!("{}\n", g.memories.items.len()));
        for m in &g.memories.items {
            out.push_str(&format!("{} {} {} {}\n", m.kind, m.year, m.strength, m.who));
        }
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
    let n_groups = cols(lines.next(), 1)?[0].parse::<usize>().map_err(|_| invalid())?;
    let mut groups = Vec::with_capacity(n_groups);
    for _ in 0..n_groups {
        let c = cols(lines.next(), 17)?;
        let action = Action::from_code(parse_i64(c[14])?).ok_or_else(invalid)?;
        let reason = parse_i64(c[15])?;
        let reason_value = parse_i64(c[16])?;
        if reason < 0 || reason > 5 || reason_value < 0 || reason_value > 1000 {
            return Err(invalid());
        }
        groups.push(Group {
            region: c[0].parse::<usize>().map_err(|_| invalid())?,
            people_id: c[1].parse::<usize>().map_err(|_| invalid())?,
            work: parse_work(c[2])?,
            band: Band {
                children: parse_i64(c[3])?,
                adults: parse_i64(c[4])?,
                old: parse_i64(c[5])?,
                store: parse_i64(c[6])?,
                hunger: parse_i64(c[7])?,
            },
            feelings: Feelings {
                hunger: parse_i64(c[8])?,
                fear: parse_i64(c[9])?,
                anger: parse_i64(c[10])?,
                hope: parse_i64(c[11])?,
                loyalty: parse_i64(c[12])?,
            },
            recent_deaths: parse_i64(c[13])?,
            choice: Choice::new(action, reason, reason_value),
            memories: Memories::new(),
        });
    }
    w.groups = groups;
    for i in 0..REGIONS {
        w.wild[i] = parse_i64(cols(lines.next(), 1)?[0])?;
    }
    let n_peoples = cols(lines.next(), 1)?[0].parse::<usize>().map_err(|_| invalid())?;
    if n_peoples == 0 {
        return Err(invalid());
    }
    let mut dials: Vec<Dials> = Vec::with_capacity(n_peoples);
    for _ in 0..n_peoples {
        let mut d = Dials::new(500);
        for dial in [
            &mut d.save_food,
            &mut d.move_early,
            &mut d.protest,
            &mut d.obey,
            &mut d.trust_leader,
            &mut d.trust_strangers,
            &mut d.share_food,
            &mut d.courage,
        ] {
            let c = cols(lines.next(), 2)?;
            dial.value = parse_i64(c[0])?;
            dial.used = parse_i64(c[1])?;
            if dial.value < 0 || dial.value > 1000 || dial.used < 0 {
                return Err(invalid());
            }
        }
        dials.push(d);
    }
    w.dials = dials;
    // The memories of every group: one line with the count, then one line
    // per memory. Groups are saved in order, so the counts line up with
    // w.groups.
    for g in w.groups.iter_mut() {
        let count = cols(lines.next(), 1)?[0]
            .parse::<usize>()
            .map_err(|_| invalid())?;
        if count > MAX_MEMORIES {
            return Err(invalid());
        }
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            let c = cols(lines.next(), 4)?;
            let m = Memory {
                kind: parse_i64(c[0])?,
                year: parse_i64(c[1])?,
                strength: parse_i64(c[2])?,
                who: parse_i64(c[3])?,
            };
            if m.kind < 1
                || m.kind > 4
                || m.year < 0
                || m.strength < 1
                || m.strength > 1000
                || m.who < 0
            {
                return Err(invalid());
            }
            items.push(m);
        }
        // Memories are stored strongest first; the fade rule relies on it.
        for pair in items.windows(2) {
            if pair[0].strength < pair[1].strength {
                return Err(invalid());
            }
        }
        g.memories = Memories { items };
    }
    if lines.next().is_some() {
        return Err(invalid());
    }
    Ok(w)
}