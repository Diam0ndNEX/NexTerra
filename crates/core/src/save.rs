//! Save and load: plain text, numbers separated by one space.
//! The land is rebuilt from the seed; only the living world is saved.
//! The header number goes up whenever the saved data changes.

use std::fs;
use std::io;
use std::path::Path;

use crate::actions::{Action, Choice};
use crate::beliefs;
use crate::dials::Dials;
use crate::events::{Event, EventLog, EV_REPORT, EV_UNION, EV_WAR};
use crate::feelings::Feelings;
use crate::god;
use crate::goods;
use crate::group::{Group, Work};
use crate::knowledge;
use crate::land::REGIONS;
use crate::leaders::{Leader, NAMES};
use crate::learning::{Episode, Learning, LearningMove, PendingCheck, MAX_PENDING};
use crate::memory::{Memories, Memory, MAX_MEMORIES};
use crate::myths;
use crate::persons;
use crate::people::Band;
use crate::world::World;

pub const HEADER: &str = "nexterra 18";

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
        "2" => Ok(Work::Farmer),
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
    // The goods ledgers: one line per array, six goods each.
    out.push_str(&goods::line(&l.good_start));
    out.push_str(&goods::line(&l.good_produced));
    out.push_str(&goods::line(&l.good_consumed));
    out.push_str(&format!("{}\n", w.groups.len()));
    for g in &w.groups {
        let b = &g.band;
        let f = &g.feelings;
        let ep = g.learning.episode;
        out.push_str(&format!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}
",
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
            g.choice.reason_value,
            if ep.is_some() { 1 } else { 0 },
            ep.map(|e| e.start_year).unwrap_or(0),
            ep.map(|e| e.dial as i64).unwrap_or(0),
            ep.map(|e| e.start_store).unwrap_or(0),
            ep.map(|e| e.start_deaths).unwrap_or(0),
            ep.map(|e| e.start_hunger).unwrap_or(0),
            g.apart_years,
            g.blend_years,
            b.infected as i64,
        ));
    }
    for i in 0..REGIONS {
        out.push_str(&format!("{}\n", w.wild[i]));
    }
    // The fixed deposits and the regional stocks: one line per region,
    // six goods each, in the order of goods::GOODS.
    for i in 0..REGIONS {
        out.push_str(&goods::line(&w.deposits[i]));
    }
    for i in 0..REGIONS {
        out.push_str(&goods::line(&w.stocks[i]));
    }
    // S3.5: soil wear and cleared forests, one line per region:
    // wear (0 to 1000) and the cleared flag. Kept right after the
    // stocks so the event log still ends the file.
    for i in 0..REGIONS {
        out.push_str(&format!(
            "{} {}\n",
            w.wear[i],
            if w.cleared[i] { 1 } else { 0 }
        ));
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
    // The leaders of every people: one line each — whether one stands,
    // then name index, age, the four traits, region, orders, the year of
    // the last order and the refusals of the last order — and then the
    // leader's eight dials when one stands.
    for l in &w.leaders {
        match l {
            None => out.push_str("0 0 0 0 0 0 0 0 0 0 0\n"),
            Some(l) => {
                out.push_str(&format!(
                    "{} {} {} {} {} {} {} {} {} {} {}\n",
                    1,
                    l.name_idx,
                    l.age_years,
                    l.traits[0],
                    l.traits[1],
                    l.traits[2],
                    l.traits[3],
                    l.region,
                    l.orders,
                    l.last_order_year,
                    l.refused,
                ));
                for dial in [
                    &l.dials.save_food,
                    &l.dials.move_early,
                    &l.dials.protest,
                    &l.dials.obey,
                    &l.dials.trust_leader,
                    &l.dials.trust_strangers,
                    &l.dials.share_food,
                    &l.dials.courage,
                ] {
                    out.push_str(&format!("{} {}\n", dial.value, dial.used));
                }
            }
        }
    }
    // The memories of every group: the count, then one line per memory.
    for g in &w.groups {
        out.push_str(&format!("{}\n", g.memories.items.len()));
        for m in &g.memories.items {
            out.push_str(&format!("{} {} {} {}\n", m.kind, m.year, m.strength, m.who));
        }
    }
    // The learning comparisons still due: one line per group with the
    // count, then one line per comparison.
    for g in &w.groups {
        out.push_str(&format!("{}\n", g.learning.pending.len()));
        for c in &g.learning.pending {
            out.push_str(&format!(
                "{} {} {} {}\n",
                c.due_year, c.dial, c.cause_year, c.cause_kind
            ));
        }
    }
    // Every dial move learning produced, with its cause.
    out.push_str(&format!("{}\n", w.moves.len()));
    for m in &w.moves {
        out.push_str(&format!(
            "{} {} {} {} {} {}\n",
            m.year, m.people, m.dial, m.delta, m.cause_year, m.cause_kind
        ));
    }
    // The name of every people, in the order of w.dials.
    out.push_str(&format!("{}\n", w.names.len()));
    for n in &w.names {
        out.push_str(n);
        out.push('\n');
    }
    // Knowledge: one line per people with every skill, then one line
    // per people with every made flag.
    for s in &w.skills {
        out.push_str(&knowledge::line(s));
    }
    for m in &w.made {
        out.push_str(&knowledge::made_line(m));
    }
    // The event log: the next permanent id, then one line per event with
    // its cause. A year total has place -1.
    // S3.7: war cooldowns and debts, one line per people.
    out.push_str(&format!("{}\n", w.war_cooldown.len()));
    for v in &w.war_cooldown {
        out.push_str(&format!("{}\n", v));
    }
    out.push_str(&format!("{}\n", w.war_debt.len()));
    for v in &w.war_debt {
        out.push_str(&format!("{}\n", v));
    }
    // S3.8: the countries and which country holds each region.
    out.push_str(&format!("{}\n", w.countries.len()));
    for c in &w.countries {
        out.push_str(&format!("{} {} {}\n", c.capital, c.leader_people, c.founded));
    }
    out.push_str(&format!("{}\n", w.country_of.len()));
    for v in &w.country_of {
        out.push_str(&format!("{}\n", v));
    }
    // S3.10: plague resistance, one line per people.
    out.push_str(&format!("{}\n", w.plague_resistant.len()));
    for v in &w.plague_resistant {
        out.push_str(&format!("{}\n", *v as i64));
    }
    // S5.1: the god actions, then how many have been applied. The
    // count line comes first so a load knows how many to read.
    out.push_str(&format!("god {} {}\n", w.god_actions.len(), w.god_done));
    for a in &w.god_actions {
        out.push_str(&format!(
            "god {} {} {} {}\n",
            a.week, a.kind, a.region, a.people
        ));
    }
    // S6: beliefs, religions and legends.
    let n_beliefs: usize = w.beliefs.iter().map(|b| b.items.len()).sum();
    out.push_str(&format!("beliefs {}\n", n_beliefs));
    for (t, bank) in w.beliefs.iter().enumerate() {
        for b in &bank.items {
            out.push_str(&format!(
                "belief {} {} {} {} {} {} {}\n",
                t, b.kind, b.actor, b.want, b.year, b.strength, b.event_id
            ));
        }
    }
    let n_rel: usize = w.religions.iter().filter(|r| r.is_some()).count();
    out.push_str(&format!("religions {}\n", n_rel));
    for (t, r) in w.religions.iter().enumerate() {
        if let Some(r) = r {
            out.push_str(&format!(
                "religion {} {} {} {} {} {} {}
",
                t, r.belief, r.faith, r.taboo, r.feast, r.holy_place, r.founded_year
            ));
        }
    }
    let n_myths: usize = w.myths.iter().map(|b| b.items.len()).sum();
    out.push_str(&format!("myths {}\n", n_myths));
    for (t, bank) in w.myths.iter().enumerate() {
        for m in &bank.items {
            out.push_str(&format!(
                "myth {} {} {} {} {} {} {} {} {}\n",
                t,
                m.kind,
                m.origin_year,
                m.recorded_year,
                m.magnitude,
                m.villain,
                m.place,
                m.true_place,
                m.strength
            ));
        }
    }
    match w.legend_war {
        None => out.push_str("legend_war -1 -1\n"),
        Some((a, v)) => out.push_str(&format!("legend_war {} {}\n", a, v)),
    }
    // S7.3: the people seen so far, their families and their deaths.
    out.push_str(&format!("families {}\n", w.people.families.len()));
    for f in &w.people.families {
        let members: Vec<String> = f.members.iter().map(|m| m.to_string()).collect();
        out.push_str(&format!(
            "family {} {} {} {} {}\n",
            f.id,
            f.people_id,
            f.region,
            f.members.len(),
            members.join(" ")
        ));
    }
    out.push_str(&format!("persons {}\n", w.people.persons.len()));
    for pr in &w.people.persons {
        out.push_str(&format!(
            "person {} {} {} {} {} {} {} {} {} {} {}\n",
            pr.id,
            pr.name,
            pr.people_id,
            pr.region,
            pr.family,
            pr.birth_year,
            pr.role,
            pr.alive as i64,
            pr.first_seen,
            pr.death_year,
            pr.death_event
        ));
    }
    out.push_str(&format!("{}\n", w.events.next_id));
    for e in &w.events.events {
        out.push_str(&format!(
            "{} {} {} {} {} {}\n",
            e.id, e.year, e.place, e.kind, e.size, e.cause
        ));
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
    // The goods ledgers, one line per array.
    let gstart = cols(lines.next(), goods::N)?;
    for g in 0..goods::N {
        w.ledger.good_start[g] = parse_i64(gstart[g])?;
    }
    let gprod = cols(lines.next(), goods::N)?;
    for g in 0..goods::N {
        w.ledger.good_produced[g] = parse_i64(gprod[g])?;
    }
    let gcons = cols(lines.next(), goods::N)?;
    for g in 0..goods::N {
        w.ledger.good_consumed[g] = parse_i64(gcons[g])?;
    }
    let n_groups = cols(lines.next(), 1)?[0]
        .parse::<usize>()
        .map_err(|_| invalid())?;
    let mut groups = Vec::with_capacity(n_groups);
    for _ in 0..n_groups {
        let c = cols(lines.next(), 26)?;
        let action = Action::from_code(parse_i64(c[14])?).ok_or_else(invalid)?;
        let reason = parse_i64(c[15])?;
        let reason_value = parse_i64(c[16])?;
        if reason < 0 || reason > 6 || reason_value < 0 || reason_value > 1000 {
            return Err(invalid());
        }
        let ep_has = parse_i64(c[17])?;
        if ep_has < 0 || ep_has > 1 {
            return Err(invalid());
        }
        let episode = if ep_has == 1 {
            let e = Episode {
                start_year: parse_i64(c[18])?,
                dial: c[19].parse::<usize>().map_err(|_| invalid())?,
                start_store: parse_i64(c[20])?,
                start_deaths: parse_i64(c[21])?,
                start_hunger: parse_i64(c[22])?,
            };
            if e.start_year < 0
                || e.dial > 7
                || e.start_store < 0
                || e.start_deaths < 0
                || e.start_hunger < 0
                || e.start_hunger > 1000
            {
                return Err(invalid());
            }
            Some(e)
        } else {
            None
        };
        let apart_years = parse_i64(c[23])?;
        let blend_years = parse_i64(c[24])?;
        if apart_years < 0 || apart_years > 1000 || blend_years < 0 || blend_years > 1000 {
            return Err(invalid());
        }
        if c[25] != "0" && c[25] != "1" {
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
                infected: c[25] == "1",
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
            learning: Learning {
                episode,
                pending: Vec::new(),
            },
            apart_years,
            blend_years,
        });
    }
    w.groups = groups;
    for i in 0..REGIONS {
        w.wild[i] = parse_i64(cols(lines.next(), 1)?[0])?;
    }
    // The fixed deposits and the regional stocks, one line per region.
    let mut deposits: Vec<[i64; goods::N]> = Vec::with_capacity(REGIONS);
    for _ in 0..REGIONS {
        let c = cols(lines.next(), goods::N)?;
        let mut d = [0i64; goods::N];
        for g in 0..goods::N {
            d[g] = parse_i64(c[g])?;
        }
        deposits.push(d);
    }
    let mut stocks: Vec<[i64; goods::N]> = Vec::with_capacity(REGIONS);
    for _ in 0..REGIONS {
        let c = cols(lines.next(), goods::N)?;
        let mut s = [0i64; goods::N];
        for g in 0..goods::N {
            s[g] = parse_i64(c[g])?;
        }
        stocks.push(s);
    }
    w.deposits = deposits;
    w.stocks = stocks;
    // S3.5: soil wear and cleared forests, one line per region. Read
    // right after the stocks, matching the save layout, so the event
    // log (which ends the file and is read until the end) stays intact.
    let mut wear: Vec<i64> = Vec::with_capacity(REGIONS);
    let mut cleared: Vec<bool> = Vec::with_capacity(REGIONS);
    for _ in 0..REGIONS {
        let c = cols(lines.next(), 2)?;
        let wv = parse_i64(c[0])?;
        if wv < 0 || wv > 1000 || (c[1] != "0" && c[1] != "1") {
            return Err(invalid());
        }
        wear.push(wv);
        cleared.push(c[1] == "1");
    }
    w.wear = wear;
    w.cleared = cleared;
    let n_peoples = cols(lines.next(), 1)?[0]
        .parse::<usize>()
        .map_err(|_| invalid())?;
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
    // The leaders of every people, in the order of w.dials.
    let mut leaders: Vec<Option<Leader>> = Vec::with_capacity(n_peoples);
    for _ in 0..n_peoples {
        let c = cols(lines.next(), 11)?;
        let has = parse_i64(c[0])?;
        if has < 0 || has > 1 {
            return Err(invalid());
        }
        if has == 0 {
            leaders.push(None);
            continue;
        }
        let name_idx = c[1].parse::<usize>().map_err(|_| invalid())?;
        let age_years = parse_i64(c[2])?;
        let t0 = parse_i64(c[3])?;
        let t1 = parse_i64(c[4])?;
        let t2 = parse_i64(c[5])?;
        let t3 = parse_i64(c[6])?;
        let region = c[7].parse::<usize>().map_err(|_| invalid())?;
        let orders = parse_u64(c[8])?;
        let last_order_year = parse_i64(c[9])?;
        let refused = parse_i64(c[10])?;
        if name_idx >= NAMES.len()
            || age_years < 0
            || t0 < 0
            || t0 > 1000
            || t1 < 0
            || t1 > 1000
            || t2 < 0
            || t2 > 1000
            || t3 < 0
            || t3 > 1000
            || region >= REGIONS
            || last_order_year < -1
            || refused < 0
        {
            return Err(invalid());
        }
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
        leaders.push(Some(Leader {
            name_idx,
            age_years,
            traits: [t0, t1, t2, t3],
            dials: d,
            region,
            orders,
            last_order_year,
            refused,
        }));
    }
    w.leaders = leaders;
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
            // Kinds run to MEM_PLAGUE (6): war and plague memories
            // stand beside the four original ones.
            if m.kind < 1
                || m.kind > 6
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
    // The learning comparisons still due, in the order of w.groups.
    for g in w.groups.iter_mut() {
        let count = cols(lines.next(), 1)?[0]
            .parse::<usize>()
            .map_err(|_| invalid())?;
        if count > MAX_PENDING {
            return Err(invalid());
        }
        let mut pending = Vec::with_capacity(count);
        for _ in 0..count {
            let c = cols(lines.next(), 4)?;
            let check = PendingCheck {
                due_year: parse_i64(c[0])?,
                dial: c[1].parse::<usize>().map_err(|_| invalid())?,
                cause_year: parse_i64(c[2])?,
                cause_kind: parse_i64(c[3])?,
            };
            if check.due_year < 0
                || check.dial > 7
                || check.cause_year < 0
                || check.cause_kind < 0
                || check.cause_kind > 5
            {
                return Err(invalid());
            }
            pending.push(check);
        }
        g.learning.pending = pending;
    }
    // Every dial move learning produced, with its cause.
    let n_moves = cols(lines.next(), 1)?[0]
        .parse::<usize>()
        .map_err(|_| invalid())?;
    let mut moves = Vec::with_capacity(n_moves);
    for _ in 0..n_moves {
        let c = cols(lines.next(), 6)?;
        let m = LearningMove {
            year: parse_i64(c[0])?,
            people: c[1].parse::<usize>().map_err(|_| invalid())?,
            dial: c[2].parse::<usize>().map_err(|_| invalid())?,
            delta: parse_i64(c[3])?,
            cause_year: parse_i64(c[4])?,
            cause_kind: parse_i64(c[5])?,
        };
        if m.year < 0
            || m.people >= n_peoples
            || m.dial > 7
            || m.cause_year < 0
            || m.cause_kind < 0
            || m.cause_kind > 5
        {
            return Err(invalid());
        }
        moves.push(m);
    }
    w.moves = moves;
    // The name of every people, in the order of w.dials.
    let n_names = cols(lines.next(), 1)?[0]
        .parse::<usize>()
        .map_err(|_| invalid())?;
    if n_names != n_peoples {
        return Err(invalid());
    }
    let mut names: Vec<String> = Vec::with_capacity(n_names);
    for _ in 0..n_names {
        names.push(lines.next().ok_or_else(invalid)?.to_string());
    }
    w.names = names;
    // Knowledge: one line per people with every skill, then one line
    // per people with every made flag. Boats follow the made flag, and
    // the route matrix is rebuilt when anyone has boats.
    let mut skills: Vec<[i16; knowledge::N]> = Vec::with_capacity(n_peoples);
    for _ in 0..n_peoples {
        let c = cols(lines.next(), knowledge::N)?;
        let mut s = [0i16; knowledge::N];
        for d in 0..knowledge::N {
            s[d] = c[d].parse().map_err(|_| invalid())?;
            if s[d] < 0 || s[d] > 1000 {
                return Err(invalid());
            }
        }
        skills.push(s);
    }
    let mut made: Vec<[bool; knowledge::N]> = Vec::with_capacity(n_peoples);
    for _ in 0..n_peoples {
        let c = cols(lines.next(), knowledge::N)?;
        let mut m = [false; knowledge::N];
        for d in 0..knowledge::N {
            if c[d] != "0" && c[d] != "1" {
                return Err(invalid());
            }
            m[d] = c[d] == "1";
        }
        made.push(m);
    }
    w.skills = skills;
    w.made = made;
    // A world that split stands for more peoples than the seed made;
    // the boats follow the made flags for every one of them.
    while w.boats.len() < n_peoples {
        w.boats.push(false);
    }
    for t in 0..n_peoples {
        w.boats[t] = w.made[t][knowledge::BOATS];
    }
    // S3.7: war cooldowns and debts.
    let war_n = parse_i64(cols(lines.next(), 1)?[0])?;
    if war_n < 0 || war_n as usize > 4096 {
        return Err(invalid());
    }
    let mut war_cooldown: Vec<i64> = Vec::new();
    for _ in 0..war_n {
        war_cooldown.push(parse_i64(cols(lines.next(), 1)?[0])?);
    }
    let debt_n = parse_i64(cols(lines.next(), 1)?[0])?;
    if debt_n < 0 || debt_n as usize > 4096 {
        return Err(invalid());
    }
    let mut war_debt: Vec<i64> = Vec::new();
    for _ in 0..debt_n {
        war_debt.push(parse_i64(cols(lines.next(), 1)?[0])?);
    }
    while war_cooldown.len() < n_peoples {
        war_cooldown.push(0);
    }
    while war_debt.len() < n_peoples {
        war_debt.push(0);
    }
    w.war_cooldown = war_cooldown;
    w.war_debt = war_debt;
    // S3.8: countries and the regions they hold.
    let country_n = parse_i64(cols(lines.next(), 1)?[0])?;
    if country_n < 0 || country_n as usize > REGIONS {
        return Err(invalid());
    }
    let mut countries: Vec<crate::world::Country> = Vec::new();
    for _ in 0..country_n {
        let c = cols(lines.next(), 3)?;
        let capital = c[0].parse::<usize>().map_err(|_| invalid())?;
        let leader_people = c[1].parse::<usize>().map_err(|_| invalid())?;
        let founded = parse_i64(c[2])?;
        if capital >= REGIONS || leader_people >= n_peoples || founded < -1 {
            return Err(invalid());
        }
        countries.push(crate::world::Country {
            capital,
            leader_people,
            founded,
        });
    }
    let coff_n = parse_i64(cols(lines.next(), 1)?[0])?;
    if coff_n != REGIONS as i64 {
        return Err(invalid());
    }
    let mut country_of: Vec<i64> = Vec::new();
    for _ in 0..coff_n {
        let v = parse_i64(cols(lines.next(), 1)?[0])?;
        if v < -1 || (v >= 0 && v as usize >= countries.len()) {
            return Err(invalid());
        }
        country_of.push(v);
    }
    w.countries = countries;
    w.country_of = country_of;
    // S3.10: plague resistance.
    let plague_n = parse_i64(cols(lines.next(), 1)?[0])?;
    if plague_n < 0 || plague_n as usize > 4096 {
        return Err(invalid());
    }
    let mut plague_resistant: Vec<bool> = Vec::new();
    for _ in 0..plague_n {
        let v = parse_i64(cols(lines.next(), 1)?[0])?;
        if v != 0 && v != 1 {
            return Err(invalid());
        }
        plague_resistant.push(v == 1);
    }
    while plague_resistant.len() < n_peoples {
        plague_resistant.push(false);
    }
    w.plague_resistant = plague_resistant;
    // S5.1: the god actions and how many have been applied. The count
    // line comes first, matching the save layout.
    let gc = cols(lines.next(), 3)?;
    if gc[0] != "god" {
        return Err(invalid());
    }
    let n_god = gc[1].parse::<usize>().map_err(|_| invalid())?;
    let god_done = gc[2].parse::<usize>().map_err(|_| invalid())?;
    if god_done > n_god {
        return Err(invalid());
    }
    let mut god_actions: Vec<god::GodAction> = Vec::with_capacity(n_god);
    for _ in 0..n_god {
        let c = cols(lines.next(), 5)?;
        if c[0] != "god" {
            return Err(invalid());
        }
        let week = c[1].parse::<u64>().map_err(|_| invalid())?;
        let kind = c[2].parse::<i64>().map_err(|_| invalid())?;
        let region = c[3].parse::<i64>().map_err(|_| invalid())?;
        let people = c[4].parse::<i64>().map_err(|_| invalid())?;
        if kind < 1 || kind > god::GOD_N || region < -1 || region >= REGIONS as i64 || people < -1 {
            return Err(invalid());
        }
        god_actions.push(god::GodAction {
            week,
            kind,
            region,
            people,
        });
    }
    w.god_actions = god_actions;
    w.god_done = god_done;
    // S6: beliefs, religions and legends.
    let n_p = w.names.len();
    let bc = cols(lines.next(), 2)?;
    if bc[0] != "beliefs" {
        return Err(invalid());
    }
    let n_bel = bc[1].parse::<usize>().map_err(|_| invalid())?;
    let mut beliefs: Vec<beliefs::BeliefBank> =
        (0..n_p).map(|_| beliefs::BeliefBank::new()).collect();
    for _ in 0..n_bel {
        let c = cols(lines.next(), 8)?;
        if c[0] != "belief" {
            return Err(invalid());
        }
        let t = c[1].parse::<usize>().map_err(|_| invalid())?;
        let kind = c[2].parse::<i64>().map_err(|_| invalid())?;
        let actor = c[3].parse::<i64>().map_err(|_| invalid())?;
        let want = c[4].parse::<i64>().map_err(|_| invalid())?;
        let year = c[5].parse::<i64>().map_err(|_| invalid())?;
        let strength = c[6].parse::<i64>().map_err(|_| invalid())?;
        let event_id = c[7].parse::<i64>().map_err(|_| invalid())?;
        if t >= n_p
            || kind < 1
            || kind > beliefs::BEL_N
            || actor < -2
            || want < 0
            || want > 3
            || strength < 1
            || strength > 1000
        {
            return Err(invalid());
        }
        beliefs[t].items.push(beliefs::Belief::new(
            kind, actor, want, event_id, year, strength,
        ));
    }
    for b in beliefs.iter_mut() {
        b.items.sort_by(|a, c| c.strength.cmp(&a.strength));
    }
    w.beliefs = beliefs;
    let rc = cols(lines.next(), 2)?;
    if rc[0] != "religions" {
        return Err(invalid());
    }
    let n_rel = rc[1].parse::<usize>().map_err(|_| invalid())?;
    let mut religions: Vec<Option<beliefs::Religion>> = vec![None; n_p];
    for _ in 0..n_rel {
        let c = cols(lines.next(), 8)?;
        if c[0] != "religion" {
            return Err(invalid());
        }
        let t = c[1].parse::<usize>().map_err(|_| invalid())?;
        let belief = c[2].parse::<i64>().map_err(|_| invalid())?;
        let faith = c[3].parse::<i64>().map_err(|_| invalid())?;
        let taboo = c[4].parse::<i64>().map_err(|_| invalid())?;
        let feast = c[5].parse::<i64>().map_err(|_| invalid())?;
        let holy = c[6].parse::<usize>().map_err(|_| invalid())?;
        let founded = c[7].parse::<i64>().map_err(|_| invalid())?;
        if t >= n_p
            || belief < 1
            || belief > beliefs::BEL_N
            || faith < 1
            || faith > 1000
            || taboo < 1
            || taboo > 3
            || feast < 0
            || feast > 51
            || holy >= REGIONS
        {
            return Err(invalid());
        }
        let name = format!("{} faith", w.names[t]);
        religions[t] = Some(beliefs::Religion {
            belief,
            name,
            faith,
            taboo,
            feast,
            holy_place: holy,
            founded_year: founded,
        });
    }
    w.religions = religions;
    let mc = cols(lines.next(), 2)?;
    if mc[0] != "myths" {
        return Err(invalid());
    }
    let n_my = mc[1].parse::<usize>().map_err(|_| invalid())?;
    let mut myths: Vec<myths::MythBank> = (0..n_p).map(|_| myths::MythBank::new()).collect();
    for _ in 0..n_my {
        let c = cols(lines.next(), 10)?;
        if c[0] != "myth" {
            return Err(invalid());
        }
        let t = c[1].parse::<usize>().map_err(|_| invalid())?;
        let kind = c[2].parse::<i64>().map_err(|_| invalid())?;
        let origin_year = c[3].parse::<i64>().map_err(|_| invalid())?;
        let recorded_year = c[4].parse::<i64>().map_err(|_| invalid())?;
        let magnitude = c[5].parse::<i64>().map_err(|_| invalid())?;
        let villain = c[6].parse::<i64>().map_err(|_| invalid())?;
        let place = c[7].parse::<usize>().map_err(|_| invalid())?;
        let true_place = c[8].parse::<usize>().map_err(|_| invalid())?;
        let strength = c[9].parse::<i64>().map_err(|_| invalid())?;
        if t >= n_p
            || kind < 1
            || kind > 6
            || magnitude < 1
            || magnitude > 1000
            || villain < -1
            || place >= REGIONS
            || true_place >= REGIONS
            || strength < 1
            || strength > 1000
        {
            return Err(invalid());
        }
        myths[t].items.push(myths::Myth {
            kind,
            origin_year,
            recorded_year,
            magnitude,
            villain,
            place,
            true_place,
            strength,
        });
    }
    for m in myths.iter_mut() {
        m.items.sort_by(|a, b| b.strength.cmp(&a.strength));
    }
    w.myths = myths;
    let lc = cols(lines.next(), 3)?;
    if lc[0] != "legend_war" {
        return Err(invalid());
    }
    let la = lc[1].parse::<i64>().map_err(|_| invalid())?;
    let lv = lc[2].parse::<i64>().map_err(|_| invalid())?;
    w.legend_war = if la < 0 {
        None
    } else {
        if la as usize >= n_p || lv as usize >= n_p {
            return Err(invalid());
        }
        Some((la as usize, lv as usize))
    };
    // S7.3: the people seen so far.
    let fc = cols(lines.next(), 2)?;
    if fc[0] != "families" {
        return Err(invalid());
    }
    let n_fam = fc[1].parse::<usize>().map_err(|_| invalid())?;
    let mut families: Vec<persons::Family> = Vec::new();
    for _ in 0..n_fam {
        let fl: Vec<&str> = lines.next().ok_or_else(invalid)?.split(' ').collect();
        if fl.len() < 5 || fl[0] != "family" {
            return Err(invalid());
        }
        let fid = fl[1].parse::<usize>().map_err(|_| invalid())?;
        let fpp = fl[2].parse::<usize>().map_err(|_| invalid())?;
        let fr = fl[3].parse::<usize>().map_err(|_| invalid())?;
        let nm = fl[4].parse::<usize>().map_err(|_| invalid())?;
        if fl.len() != 5 + nm || fpp >= n_p || fr >= REGIONS {
            return Err(invalid());
        }
        let mut members: Vec<usize> = Vec::new();
        for m in &fl[5..5 + nm] {
            members.push(m.parse::<usize>().map_err(|_| invalid())?);
        }
        families.push(persons::Family {
            id: fid,
            people_id: fpp,
            region: fr,
            members,
        });
    }
    let pc = cols(lines.next(), 2)?;
    if pc[0] != "persons" {
        return Err(invalid());
    }
    let n_per = pc[1].parse::<usize>().map_err(|_| invalid())?;
    let mut persons: Vec<persons::Person> = Vec::new();
    for _ in 0..n_per {
        let c = cols(lines.next(), 12)?;
        if c[0] != "person" {
            return Err(invalid());
        }
        let id = c[1].parse::<usize>().map_err(|_| invalid())?;
        let name = c[2].to_string();
        let pp = c[3].parse::<usize>().map_err(|_| invalid())?;
        let r = c[4].parse::<usize>().map_err(|_| invalid())?;
        let fam = c[5].parse::<usize>().map_err(|_| invalid())?;
        let birth = parse_i64(c[6])?;
        let role = parse_i64(c[7])?;
        let alive = c[8].parse::<i64>().map_err(|_| invalid())?;
        let seen = parse_i64(c[9])?;
        let dy = parse_i64(c[10])?;
        let de = c[11].parse::<i64>().map_err(|_| invalid())?;
        if id >= n_per || pp >= n_p || r >= REGIONS || fam >= n_fam || role < 0 || role > 2 {
            return Err(invalid());
        }
        if alive != 0 && alive != 1 {
            return Err(invalid());
        }
        persons.push(persons::Person {
            id,
            name,
            people_id: pp,
            region: r,
            family: fam,
            birth_year: birth,
            role,
            alive: alive == 1,
            first_seen: seen,
            death_year: dy,
            death_event: de,
        });
    }
    for f in families.iter() {
        for &m in f.members.iter() {
            if m >= n_per {
                return Err(invalid());
            }
        }
    }
    w.people = persons::PeopleBank { persons, families };
    // The event log: the next permanent id, then one line per event.
    let next_id = parse_i64(cols(lines.next(), 1)?[0])?;
    if next_id < 0 {
        return Err(invalid());
    }
    let mut events: Vec<Event> = Vec::new();
    let mut prev_year = i64::MIN;
    let mut max_id = -1i64;
    loop {
        let line = match lines.next() {
            Some(l) => l,
            None => break,
        };
        let c = cols(Some(line), 6)?;
        let e = Event {
            id: parse_i64(c[0])?,
            year: parse_i64(c[1])?,
            place: parse_i64(c[2])?,
            kind: parse_i64(c[3])?,
            size: parse_i64(c[4])?,
            cause: parse_i64(c[5])?,
        };
        if e.id < 0
            || e.year < 0
            || e.place < -1
            || (e.place != -1 && e.place >= REGIONS as i64)
            || e.kind < 1
            || e.kind > 27
            || e.size < 0
            || e.cause < -1
            // A war names its attacker, a report names its governor,
            // a union names the bigger country: those causes are people
            // and country indices, not event ids, so the id bound does
            // not apply to them.
            || (e.cause >= 0
                && e.cause >= e.id
                && e.kind != EV_WAR
                && e.kind != EV_REPORT
                && e.kind != EV_UNION)
        {
            return Err(invalid());
        }
        // A governor's report may carry an old year: it was late. The
        // rest of the log never goes backwards.
        if e.kind != EV_REPORT {
            if e.year < prev_year {
                return Err(invalid());
            }
            prev_year = e.year;
        }
        // Ids are permanent, not ordered in the file: a squashed total
        // carries a fresh high id into an old year.
        if e.id > max_id {
            max_id = e.id;
        }
        prev_year = e.year;
        events.push(e);
    }
    if !events.is_empty() && next_id <= max_id {
        return Err(invalid());
    }
    w.events = EventLog { events, next_id };
    // The derived farm state and the route matrix follow from the
    // loaded groups, made flags, land and cleared forests, so a loaded
    // world is immediately as consistent as a stepped one.
    w.farm_derive();
    w.rebuild_routes();
    w.rebuild_event_caches();
    // The contact bitmask follows the peoples: a people that split
    // after the seed world was made stands without static home
    // contact, exactly as it does in the world that split it.
    while w.home_contact.len() < w.names.len() {
        w.home_contact.push(0);
    }
    if lines.next().is_some() {
        return Err(invalid());
    }
    Ok(w)
}
