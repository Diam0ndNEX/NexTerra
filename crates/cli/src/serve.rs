//! S2.9: the plain browser viewer. `nexterra serve` runs the world in
//! its own thread and serves one page with the standard library only.
//! The page asks for the land once, then fetches a small copy of the
//! changing numbers up to ten times a second.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use nexterra_core::land::{generate, Kind, REGIONS, WIDTH};
use nexterra_core::world::World;

/// The page, built into the program.
const VIEWER_HTML: &str = include_str!("../../../viewer/index.html");

/// What the pause and speed buttons set. The world thread reads it,
/// the HTTP thread writes it.
#[derive(Clone, Debug)]
pub struct Control {
    pub paused: bool,
    pub speed: i64,
    /// S4.10: the year of the newest autosave, for the page to show.
    pub autosaved_year: i64,
    /// S5.1: god actions the page queued; the world thread drains them.
    pub god: Vec<nexterra_core::god::GodAction>,
    /// S5.6: jump request (years ahead), cleared when served.
    pub jump_request: Option<u64>,
    pub jump_result: Option<String>,
    /// S5.5: follow request ("people:P", "place:R", "country:C",
    /// "grudge:R"), cleared when served.
    pub follow_request: Option<String>,
    pub follow_result: Option<String>,
    /// S5.4: bump to ask the world thread for new stories.
    pub stories_request: u64,
    pub stories_result: Vec<StorySnap>,
    /// S5.4: a stories computation is running on a worker thread.
    pub stories_busy: bool,
    /// S5.2: split request (years ahead plus god actions).
    pub split_request: Option<SplitReq>,
    pub split_result: Option<SplitSnap>,
    /// S7.3: a person request (region, people_id), cleared when served.
    pub person_request: Option<(usize, usize)>,
    pub person_result: Option<PersonSnap>,
}

/// S5.2: a split-time request: run N more years with and without the
/// given god actions, then compare.
#[derive(Clone, Debug)]
pub struct SplitReq {
    pub years: u64,
    pub gods: Vec<nexterra_core::god::GodAction>,
}

/// S7.1: one city as the page sees it: real numbers, real age.
#[derive(Clone, Debug)]
pub struct CitySnap {
    pub region: usize,
    pub population: i64,
    pub houses: usize,
    pub age: i64,
    pub temple: bool,
    pub market: bool,
    pub walls: bool,
    pub ruins: i64,
    pub name: String,
    pub crowds: Vec<CrowdSnap>,
}

/// S7.2: what one group in a city is doing right now.
#[derive(Clone, Debug)]
pub struct CrowdSnap {
    pub people_id: usize,
    pub work: i64,
    pub action: String,
}

/// S7.3: one member of a seen family, as the page sees it.
#[derive(Clone, Debug)]
pub struct FamilyMemberSnap {
    pub name: String,
    pub birth_year: i64,
    pub role: i64,
    pub alive: bool,
}

/// S7.3: one person as the page sees it: name, family, memories, and
/// the scars and tragedies the event log says they lived through.
#[derive(Clone, Debug)]
pub struct PersonSnap {
    pub id: usize,
    pub name: String,
    pub people_id: usize,
    pub region: usize,
    pub family_id: usize,
    pub birth_year: i64,
    pub role: i64,
    pub alive: bool,
    pub death_year: i64,
    pub death_event: i64,
    pub scars: i64,
    pub tragedies: i64,
    pub family: Vec<FamilyMemberSnap>,
    pub memories: Vec<String>,
}

/// One story, as the page sees it: two sentences and where it happened.
#[derive(Clone, Debug)]
pub struct StorySnap {
    pub kind: i64,
    pub year: i64,
    pub place: i64,
    pub size: i64,
    pub score: i64,
    pub s1: String,
    pub s2: String,
}

/// S5.2: the result of a split comparison.
#[derive(Clone, Debug)]
pub struct SplitSnap {
    pub identical: bool,
    pub control_hash: u64,
    pub action_hash: u64,
    pub events_control: usize,
    pub events_action: usize,
    /// Regions that differ: [region, control population, action population].
    pub diffs: Vec<[i64; 3]>,
}

/// One group, as the page sees it.
#[derive(Clone, Debug)]
pub struct GroupSnap {
    pub region: usize,
    pub people_id: usize,
    pub work: i64,
    pub people: i64,
    pub store: i64,
    pub hunger: i64,
    pub feelings: [i64; 5],
    pub choice_action: i64,
    pub choice_reason: i64,
    pub choice_reason_value: i64,
    /// S4.6/S4.10: this group is sick with the plague this year.
    pub infected: bool,
}

/// One leader, as the page sees it.
#[derive(Clone, Debug)]
pub struct LeaderSnap {
    pub stands: bool,
    pub name_idx: i64,
    pub age_years: i64,
    pub traits: [i64; 4],
}

/// One recent event, as the page sees it.
#[derive(Clone, Debug)]
pub struct EventSnap {
    pub id: i64,
    pub year: i64,
    pub place: i64,
    pub kind: i64,
    pub size: i64,
}

/// A small copy of the changing numbers. The world thread publishes it
/// once a week; the page reads it through the server.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub year: i64,
    pub tick: u64,
    pub people: i64,
    pub food: i64,
    pub wetness: i64,
    pub groups: Vec<GroupSnap>,
    pub dials: Vec<[i64; 8]>,
    pub dial_used: Vec<[i64; 8]>,
    pub leaders: Vec<LeaderSnap>,
    pub events: Vec<EventSnap>,
    pub ledger: [i64; 7],
    /// S4.3: which country owns each region (-1 = no country).
    pub country_of: Vec<i64>,
    /// S4.5/S4.8: each country as [capital, leader people].
    pub countries: Vec<[i64; 2]>,
    /// S4.9: wild food left in each region.
    pub wild: Vec<i64>,
    /// S4.9: cleared forest and farmland per region.
    pub cleared: Vec<bool>,
    pub farmed: Vec<bool>,
    pub wear: Vec<i64>,
    /// S4.5: the people names, for country and leader labels.
    pub names: Vec<String>,
    /// S3.10: peoples that survived a plague year.
    pub resistant: Vec<bool>,
    /// S4.10: the year of the newest autosave (0 = never).
    pub autosaved_year: i64,
    /// S5.1: how many god actions have been applied.
    pub god_count: usize,
    /// S5.4: the newest stories, for the page to show.
    pub stories: Vec<StorySnap>,
    /// S5.6: the result of the newest jump, if any.
    pub jump_result: Option<String>,
    /// S5.5: the result of the newest follow, if any.
    pub follow_result: Option<String>,
    /// S5.2: the result of the newest split comparison, if any.
    pub split_result: Option<SplitSnap>,
    /// S6.6: how many peoples hold beliefs; the god's power follows.
    pub believers: usize,
    /// S6.5: the places each people's legends name, for the eyes map.
    pub myth_places: Vec<Vec<usize>>,
    /// S7.1: the cities, grown from their real numbers and age.
    pub cities: Vec<CitySnap>,
    /// S7.3: the person the page asked to see, if any.
    pub person: Option<PersonSnap>,
}

/// The newest events the page keeps: twenty.
pub const RECENT_EVENTS: usize = 20;

/// Take a snapshot. A pure read: the fingerprint never sees it.
/// S7.1: the cities of a world: a capital, or a region where 300 or
/// more people live. Houses, age, temple, market, walls and ruins all
/// come from the world's real numbers.
fn city_snaps(w: &World) -> Vec<CitySnap> {
    use nexterra_core::events::{
        EV_CONQUEST, EV_DEATH_SPIKE, EV_FAMINE, EV_PLAGUE, EV_WAR,
    };
    let year = w.year() as i64;
    let mut out = Vec::new();
    // Regions that saw a death this year, for the funeral crowds.
    let mut died_this_year: Vec<usize> = Vec::new();
    for e in w.events.events.iter() {
        if e.year != year || e.place < 0 {
            continue;
        }
        if matches!(e.kind, EV_WAR | EV_CONQUEST | EV_FAMINE | EV_PLAGUE | EV_DEATH_SPIKE)
            || e.kind == nexterra_core::events::EV_LEGEND_WAR
        {
            let r = e.place as usize;
            if !died_this_year.contains(&r) {
                died_this_year.push(r);
            }
        }
    }
    for r in 0..REGIONS {
        let pop: i64 = w.groups.iter().filter(|g| g.region == r).map(|g| g.band.people()).sum();
        let country = w.countries.iter().find(|c| c.capital == r);
        if country.is_none() && pop < 300 {
            continue;
        }
        let founded = country.map(|c| c.founded).unwrap_or(year);
        let age = (year - founded).max(0);
        let houses = (pop / 6).clamp(1, 400) as usize;
        let temple = w
            .religions
            .iter()
            .any(|rel| rel.as_ref().map(|x| x.holy_place == r).unwrap_or(false));
        let market = (0..REGIONS).any(|o| o != r && w.routes[r * REGIONS + o] > 0);
        let mut walls = false;
        let mut ruins = 0i64;
        for e in w.events.events.iter() {
            if e.place as usize != r {
                continue;
            }
            match e.kind {
                EV_WAR | EV_CONQUEST | nexterra_core::events::EV_LEGEND_WAR => walls = true,
                EV_PLAGUE | EV_DEATH_SPIKE if e.size >= 100 => ruins += 1,
                _ => {}
            }
        }
        // The city is named after its largest group.
        let mut biggest = 0i64;
        let mut big_people = 0usize;
        for g in w.groups.iter() {
            if g.region == r && g.band.people() > biggest {
                biggest = g.band.people();
                big_people = g.people_id;
            }
        }
        let name = if biggest > 0 && big_people < w.names.len() {
            format!("{} hold", w.names[big_people])
        } else {
            format!("region {}", r)
        };
        // S7.2: the crowds, from each group's real feelings and news.
        let mut crowds = Vec::new();
        for g in w.groups.iter() {
            if g.region != r {
                continue;
            }
            let action = if died_this_year.contains(&r) {
                "funeral"
            } else if g.feelings.anger > 600 && g.feelings.fear > 500 {
                "riot"
            } else if g.feelings.hope > 600 && g.feelings.loyalty > 500 {
                "parade"
            } else {
                "market"
            };
            crowds.push(CrowdSnap {
                people_id: g.people_id,
                work: g.work.code(),
                action: action.to_string(),
            });
        }
        out.push(CitySnap {
            region: r,
            population: pop,
            houses,
            age,
            temple,
            market,
            walls,
            ruins: ruins.min(9),
            name,
            crowds,
        });
    }
    out
}

/// S7.3: the sentence a group remembers, in plain words.
fn memory_sentence(m: &nexterra_core::memory::Memory, names: &[String]) -> String {
    use nexterra_core::memory::{
        MEM_DEATHS, MEM_MOVE, MEM_PLAGUE, MEM_PROTEST, MEM_STARVATION, MEM_WAR,
    };
    let who = if m.who > 0 && (m.who as usize) < names.len() {
        names[m.who as usize - 1].clone()
    } else {
        "someone".to_string()
    };
    match m.kind {
        MEM_STARVATION => format!("the hunger year of {} (year {})", who, m.year),
        MEM_DEATHS => format!("the many deaths of {} (year {})", who, m.year),
        MEM_PROTEST => format!("the protest against {} (year {})", who, m.year),
        MEM_MOVE => format!("the move to new lands (year {})", m.year),
        MEM_WAR => format!("the war with {} (year {})", who, m.year),
        MEM_PLAGUE => format!("the plague year of {} (year {})", who, m.year),
        _ => format!("something happened in year {}", m.year),
    }
}

/// S7.3: make (or hand back) the person of a clicked group, with the
/// scars and tragedies the event log says they lived through.
fn make_person_view(w: &mut World, region: usize, people_id: usize) -> PersonSnap {
    use nexterra_core::events::{
        EV_CONQUEST, EV_DEATH_SPIKE, EV_FAMINE, EV_PLAGUE, EV_WAR,
    };
    let year = w.year() as i64;
    let mut children = 0i64;
    let mut adults = 0i64;
    let mut old = 0i64;
    let mut memories: Vec<String> = Vec::new();
    for g in w.groups.iter() {
        if g.region == region && g.people_id == people_id {
            children += g.band.children;
            adults += g.band.adults;
            old += g.band.old;
            for m in g.memories.items.iter().take(3) {
                memories.push(memory_sentence(m, &w.names));
            }
        }
    }
    let pid = w.people.see(w.seed, people_id, region, year, children, adults, old);
    if pid == usize::MAX {
        return PersonSnap {
            id: usize::MAX,
            name: "nobody here".to_string(),
            people_id,
            region,
            family_id: usize::MAX,
            birth_year: 0,
            role: 1,
            alive: false,
            death_year: -1,
            death_event: -1,
            scars: 0,
            tragedies: 0,
            family: Vec::new(),
            memories: Vec::new(),
        };
    }
    let p = w.people.persons[pid].clone();
    // Scars and tragedies: what this person lived through, from the log.
    let mut scars = 0i64;
    let mut tragedies = 0i64;
    for e in w.events.events.iter() {
        if e.place as usize != region || e.year < p.birth_year {
            continue;
        }
        match e.kind {
            EV_WAR | EV_CONQUEST | nexterra_core::events::EV_LEGEND_WAR => scars += 1,
            EV_FAMINE | EV_PLAGUE | EV_DEATH_SPIKE => tragedies += 1,
            _ => {}
        }
    }
    let fam = w.people.families[p.family].clone();
    let family: Vec<FamilyMemberSnap> = fam
        .members
        .iter()
        .map(|&m| {
            let q = &w.people.persons[m];
            FamilyMemberSnap {
                name: q.name.clone(),
                birth_year: q.birth_year,
                role: q.role,
                alive: q.alive,
            }
        })
        .collect();
    PersonSnap {
        id: pid,
        name: p.name,
        people_id,
        region,
        family_id: p.family,
        birth_year: p.birth_year,
        role: p.role,
        alive: p.alive,
        death_year: p.death_year,
        death_event: p.death_event,
        scars,
        tragedies,
        family,
        memories,
    }
}

pub fn snapshot(w: &World) -> Snapshot {
    let mut groups = Vec::with_capacity(w.groups.len());
    for g in &w.groups {
        groups.push(GroupSnap {
            region: g.region,
            people_id: g.people_id,
            work: g.work.code(),
            people: g.band.people(),
            store: g.band.store,
            hunger: g.band.hunger,
            feelings: [
                g.feelings.hunger,
                g.feelings.fear,
                g.feelings.anger,
                g.feelings.hope,
                g.feelings.loyalty,
            ],
            choice_action: g.choice.action.code(),
            choice_reason: g.choice.reason,
            choice_reason_value: g.choice.reason_value,
            infected: g.band.infected,
        });
    }
    let mut dials = Vec::with_capacity(w.dials.len());
    let mut dial_used = Vec::with_capacity(w.dials.len());
    for d in &w.dials {
        dials.push(d.values());
        dial_used.push([
            d.save_food.used,
            d.move_early.used,
            d.protest.used,
            d.obey.used,
            d.trust_leader.used,
            d.trust_strangers.used,
            d.share_food.used,
            d.courage.used,
        ]);
    }
    let mut leaders = Vec::with_capacity(w.leaders.len());
    for l in &w.leaders {
        match l {
            None => leaders.push(LeaderSnap {
                stands: false,
                name_idx: -1,
                age_years: 0,
                traits: [0; 4],
            }),
            Some(l) => leaders.push(LeaderSnap {
                stands: true,
                name_idx: l.name_idx as i64,
                age_years: l.age_years as i64,
                traits: l.traits,
            }),
        }
    }
    let mut events: Vec<EventSnap> = w
        .events
        .events
        .iter()
        .rev()
        .take(RECENT_EVENTS)
        .map(|e| EventSnap {
            id: e.id,
            year: e.year,
            place: e.place,
            kind: e.kind,
            size: e.size,
        })
        .collect();
    events.reverse();
    Snapshot {
        year: w.year() as i64,
        tick: w.tick,
        people: w.people(),
        food: w.food(),
        wetness: w.wetness,
        groups,
        dials,
        dial_used,
        leaders,
        events,
        ledger: [
            w.ledger.start_people,
            w.ledger.births,
            w.ledger.deaths,
            w.ledger.start_food,
            w.ledger.gathered,
            w.ledger.eaten,
            w.ledger.spoiled,
        ],
        country_of: w.country_of.clone(),
        countries: w
            .countries
            .iter()
            .map(|c| [c.capital as i64, c.leader_people as i64])
            .collect(),
        wild: w.wild.clone(),
        cleared: w.cleared.clone(),
        farmed: w.farmed.clone(),
        wear: w.wear.clone(),
        names: w.names.clone(),
        resistant: w.plague_resistant.clone(),
        autosaved_year: 0,
        god_count: w.god_done,
        stories: Vec::new(),
        jump_result: None,
        follow_result: None,
        split_result: None,
        cities: city_snaps(w),
        person: None,
        believers: w.beliefs.iter().filter(|b| b.total() >= 200).count(),
        myth_places: w
            .myths
            .iter()
            .map(|bank| bank.items.iter().map(|m| m.place).collect())
            .collect(),
    }
}

fn kind_code(k: Kind) -> i64 {
    match k {
        Kind::Water => 0,
        Kind::Desert => 1,
        Kind::Grass => 2,
        Kind::Forest => 3,
        Kind::Mountain => 4,
    }
}

/// The land never changes for a seed: ask for it once.
pub fn json_land(seed: u64) -> String {
    let land = generate(seed);
    let mut out = String::from("{\"width\":");
    out.push_str(&WIDTH.to_string());
    out.push_str(",\"height\":");
    out.push_str(&(REGIONS / WIDTH).to_string());
    out.push_str(",\"regions\":[");
    for (i, r) in land.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"i\":{},\"kind\":{},\"capacity\":{},\"neighbors\":[",
            i,
            kind_code(r.kind),
            r.capacity
        ));
        for (j, &n) in r.neighbors.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&n.to_string());
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

/// The changing numbers, as plain JSON.
pub fn json_state(s: &Snapshot) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{{\"year\":{},\"tick\":{},\"people\":{},\"food\":{},\"wetness\":{},",
        s.year, s.tick, s.people, s.food, s.wetness
    ));
    out.push_str("\"groups\":[");
    for (i, g) in s.groups.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"region\":{},\"people_id\":{},\"work\":{},\"people\":{},\"store\":{},\"hunger\":{},\"feelings\":[",
            g.region, g.people_id, g.work, g.people, g.store, g.hunger
        ));
        for (j, f) in g.feelings.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&f.to_string());
        }
        out.push_str(&format!(
            "],\"choice\":{{\"action\":{},\"reason\":{},\"reason_value\":{},\"infected\":{}}}}}",
            g.choice_action, g.choice_reason, g.choice_reason_value, g.infected as i64
        ));
    }
    out.push_str("],\"dials\":[");
    for (i, d) in s.dials.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('[');
        for (j, v) in d.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&v.to_string());
        }
        out.push(']');
    }
    out.push_str("],\"dial_used\":[");
    for (i, d) in s.dial_used.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('[');
        for (j, v) in d.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&v.to_string());
        }
        out.push(']');
    }
    out.push_str("],\"leaders\":[");
    for (i, l) in s.leaders.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"stands\":{},\"name_idx\":{},\"age_years\":{},\"traits\":[",
            l.stands, l.name_idx, l.age_years
        ));
        for (j, t) in l.traits.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&t.to_string());
        }
        out.push_str("]}");
    }
    out.push_str("],\"events\":[");
    for (i, e) in s.events.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"id\":{},\"year\":{},\"place\":{},\"kind\":{},\"size\":{}}}",
            e.id, e.year, e.place, e.kind, e.size
        ));
    }
    out.push_str("],\"ledger\":[");
    for (i, v) in s.ledger.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    // S4.x: the atlas layers.
    out.push_str("],\"country_of\":[");
    for (i, v) in s.country_of.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    out.push_str("],\"countries\":[");
    for (i, c) in s.countries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("[{},{}]", c[0], c[1]));
    }
    out.push_str("],\"wild\":[");
    for (i, v) in s.wild.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    out.push_str("],\"cleared\":[");
    for (i, v) in s.cleared.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(if *v { "1" } else { "0" });
    }
    out.push_str("],\"farmed\":[");
    for (i, v) in s.farmed.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(if *v { "1" } else { "0" });
    }
    out.push_str("],\"wear\":[");
    for (i, v) in s.wear.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    out.push_str("],\"names\":[");
    for (i, v) in s.names.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("\"{}\"", v));
    }
    out.push_str("],\"resistant\":[");
    for (i, v) in s.resistant.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(if *v { "1" } else { "0" });
    }
    out.push_str(&format!("],\"autosaved_year\":{}", s.autosaved_year));
    // S6.6: the number of believing peoples; S6.5: legend places.
    out.push_str(&format!(",\"believers\":{}", s.believers));
    out.push_str(&format!(",\"myth_places\":["));
    for (i, places) in s.myth_places.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('[');
        for (j, p) in places.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&p.to_string());
        }
        out.push(']');
    }
    out.push(']');
    // S7.1: the cities, for the zoom view.
    out.push_str(&format!(",\"cities\":["));
    for (i, c) in s.cities.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"region\":{},\"population\":{},\"houses\":{},\"age\":{},\"temple\":{},\"market\":{},\"walls\":{},\"ruins\":{},\"name\":\"{}\",\"crowds\":[",
            c.region,
            c.population,
            c.houses,
            c.age,
            c.temple as i64,
            c.market as i64,
            c.walls as i64,
            c.ruins,
            jesc(&c.name)
        ));
        for (j, cr) in c.crowds.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"people_id\":{},\"work\":{},\"action\":\"{}\"}}",
                cr.people_id,
                cr.work,
                jesc(&cr.action)
            ));
        }
        out.push_str("]}");
    }
    out.push(']');
    // S7.3: the person the page asked to see.
    out.push_str(&format!(",\"person\":"));
    match &s.person {
        None => out.push_str("null"),
        Some(p) => {
            out.push_str(&format!(
                "{{\"id\":{},\"name\":\"{}\",\"people_id\":{},\"region\":{},\"family_id\":{},\"birth_year\":{},\"role\":{},\"alive\":{},\"death_year\":{},\"death_event\":{},\"scars\":{},\"tragedies\":{},\"family\":[",
                p.id,
                jesc(&p.name),
                p.people_id,
                p.region,
                p.family_id,
                p.birth_year,
                p.role,
                p.alive as i64,
                p.death_year,
                p.death_event,
                p.scars,
                p.tragedies
            ));
            for (i, m) in p.family.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!(
                    "{{\"name\":\"{}\",\"birth_year\":{},\"role\":{},\"alive\":{}}}",
                    jesc(&m.name),
                    m.birth_year,
                    m.role,
                    m.alive as i64
                ));
            }
            out.push_str("],\"memories\":[");
            for (i, mem) in p.memories.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!("\"{}\"", jesc(mem)));
            }
            out.push_str("]}");
        }
    }
    out.push_str(&format!(",\"god_count\":{}", s.god_count));
    out.push_str(&format!(
        ",\"jump_result\":{}",
        match &s.jump_result {
            Some(t) => format!("\"{}\"", jesc(t)),
            None => "null".to_string(),
        }
    ));
    out.push_str(&format!(
        ",\"follow_result\":{}",
        match &s.follow_result {
            Some(t) => format!("\"{}\"", jesc(t)),
            None => "null".to_string(),
        }
    ));
    out.push_str(&format!(
        ",\"split_result\":{}",
        match &s.split_result {
            None => "null".to_string(),
            Some(r) => format!(
                "{{\"identical\":{},\"control_hash\":\"{:016x}\",\"action_hash\":\"{:016x}\",\"events_control\":{},\"events_action\":{},\"diffs\":[{}]}}",
                r.identical,
                r.control_hash,
                r.action_hash,
                r.events_control,
                r.events_action,
                r.diffs
                    .iter()
                    .map(|d| format!("[{}, {}, {}]", d[0], d[1], d[2]))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    ));
    out.push_str(&format!(
        ",\"stories\":[{}]",
        s.stories
            .iter()
            .map(|st| format!(
                "{{\"kind\":{},\"year\":{},\"place\":{},\"size\":{},\"score\":{},\"s1\":\"{}\",\"s2\":\"{}\"}}",
                st.kind,
                st.year,
                st.place,
                st.size,
                st.score,
                jesc(&st.s1),
                jesc(&st.s2)
            ))
            .collect::<Vec<_>>()
            .join(",")
    ));
    out.push_str("}");
    out
}

/// Escape a string for JSON.
fn jesc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The value of "key" in a small JSON body: a number, a quoted string,
/// or a nested object. None when absent.
fn json_field(body: &str, key: &str) -> Option<String> {
    let i = body.find(&format!("\"{}\"", key))? + key.len() + 3;
    let rest = body[i..].trim_start();
    if let Some(r) = rest.strip_prefix('{') {
        let mut depth = 1;
        let mut end = 0;
        for (j, ch) in r.char_indices() {
            if ch == '{' {
                depth += 1;
            }
            if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    end = j;
                    break;
                }
            }
        }
        return Some(r[..end].to_string());
    }
    if let Some(r) = rest.strip_prefix('"') {
        let end = r.find('"')?;
        return Some(r[..end].to_string());
    }
    let end = rest
        .find(|c: char| c == ',' || c == '}')
        .unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}

/// S5: handle one round of page requests: queue god actions, jump
/// ahead, follow a thread, refresh stories, run a split comparison.
fn serve_requests(w: &mut World, wctrl: &Arc<Mutex<Control>>, last_stories: &mut u64) {
    // God actions: queue them, sorted, so god_step applies in order.
    let mut new_gods: Vec<nexterra_core::god::GodAction> = Vec::new();
    {
        let mut c = wctrl.lock().unwrap();
        if !c.god.is_empty() {
            new_gods = c.god.clone();
            c.god.clear();
        }
    }
    if !new_gods.is_empty() {
        new_gods.sort_by_key(|a| a.week);
        for a in new_gods {
            let pos = w.god_actions.partition_point(|x| x.week <= a.week);
            w.god_actions.insert(pos, a.clone());
            if pos < w.god_done && a.week <= w.tick {
                // Too late for the queue: it already happened.
                w.apply_god(&a);
            }
        }
    }
    // S7.3: a person request: make the person, keep the result.
    let person = { wctrl.lock().unwrap().person_request.take() };
    if let Some((region, people_id)) = person {
        let view = make_person_view(w, region, people_id);
        wctrl.lock().unwrap().person_result = Some(view);
    }
    // S5.6: jump ahead until something important happens.
    let jump = { wctrl.lock().unwrap().jump_request.take() };
    if let Some(years) = jump {
        let n0 = w.events.events.len();
        let start_year = w.year();
        let mut found = format!("nothing important in {} years", years);
        let mut jumped = false;
        while !jumped && (w.year() as u64) < start_year + years {
            w.step();
            if w.events.events.len() > n0 {
                for e in &w.events.events[n0..] {
                    if nexterra_core::events::important(e.kind) {
                        found = format!(
                            "jumped {} years to year {}: event {} kind {} at place {} size {}",
                            w.year() - start_year,
                            w.year(),
                            e.id,
                            e.kind,
                            e.place,
                            e.size
                        );
                        jumped = true;
                        break;
                    }
                }
            }
        }
        wctrl.lock().unwrap().jump_result = Some(found);
    }
    // S5.5: follow a family, people, city or grudge.
    let follow = { wctrl.lock().unwrap().follow_request.take() };
    if let Some(req) = follow {
        let msg = follow_message(w, &req);
        wctrl.lock().unwrap().follow_result = Some(msg);
    }
    // S5.4: stories are recomputed only when the page asks, and on a
    // worker thread: find_stories is O(E^2) and would otherwise stop
    // the world while it runs.
    let want = wctrl.lock().unwrap().stories_request;
    let busy = wctrl.lock().unwrap().stories_busy;
    if want != *last_stories && !busy {
        *last_stories = want;
        wctrl.lock().unwrap().stories_busy = true;
        let wc = wctrl.clone();
        let wclone = w.clone();
        std::thread::spawn(move || {
            let found = nexterra_core::stories::find_stories(&wclone);
            let mut snaps = Vec::new();
            for st in found.iter().take(10) {
                snaps.push(StorySnap {
                    kind: st.kind,
                    year: st.year,
                    place: st.place,
                    size: st.size,
                    score: st.score,
                    s1: st.sentences[0].clone(),
                    s2: st.sentences[1].clone(),
                });
            }
            let mut c = wc.lock().unwrap();
            c.stories_result = snaps;
            c.stories_busy = false;
        });
    }
    // S5.2: split time: two copies from this week, on two cores.
    let split = { wctrl.lock().unwrap().split_request.take() };
    if let Some(req) = split {
        let mut a = w.clone();
        let mut b = w.clone();
        b.god_actions = req.gods.clone();
        let weeks = req.years.saturating_mul(52);
        let (ha, a, hb, b) = std::thread::scope(|s| {
            let ta = s.spawn(move || {
                for _ in 0..weeks {
                    a.step();
                }
                a
            });
            let tb = s.spawn(move || {
                for _ in 0..weeks {
                    b.step();
                }
                b
            });
            let a = ta.join().unwrap();
            let b = tb.join().unwrap();
            (a.hash(), a, b.hash(), b)
        });
        let pa = region_pop(&a);
        let pb = region_pop(&b);
        let mut diffs: Vec<[i64; 3]> = Vec::new();
        for i in 0..pa.len() {
            if pa[i] != pb[i] {
                diffs.push([i as i64, pa[i], pb[i]]);
            }
        }
        diffs.sort_by_key(|d| -((d[1] - d[2]).abs()));
        diffs.truncate(10);
        let res = SplitSnap {
            identical: ha == hb,
            control_hash: ha,
            action_hash: hb,
            events_control: a.events.events.len(),
            events_action: b.events.events.len(),
            diffs,
        };
        wctrl.lock().unwrap().split_result = Some(res);
    }
}

/// S5.5: a message about what happened to the thing you follow.
fn follow_message(w: &World, req: &str) -> String {
    let (what, place, want_war) = match req.split_once(':') {
        Some(("people", p)) => {
            let pid = p.parse::<i64>().unwrap_or(-1);
            let mut region = -1i64;
            for g in &w.groups {
                if g.people_id as i64 == pid {
                    region = g.region as i64;
                    break;
                }
            }
            ("your people", region, false)
        }
        Some(("place", p)) => ("your place", p.parse().unwrap_or(-1), false),
        Some(("country", cc)) => {
            let cid = cc.parse::<i64>().unwrap_or(-1);
            let cap = usize::try_from(cid)
                .ok()
                .and_then(|i| w.countries.get(i).map(|c| c.capital as i64))
                .unwrap_or(-1);
            ("your country", cap, false)
        }
        Some(("grudge", p)) => ("your grudge", p.parse().unwrap_or(-1), true),
        _ => ("that", -1, false),
    };
    if place < 0 {
        return format!("Nothing about {} to report yet.", what);
    }
    let mut recent: Vec<String> = Vec::new();
    for e in w.events.events.iter().rev() {
        if e.place != place {
            continue;
        }
        if want_war
            && e.kind != nexterra_core::events::EV_WAR
            && e.kind != nexterra_core::events::EV_DEATH_SPIKE
        {
            continue;
        }
        recent.push(format!("year {}: kind {} size {}", e.year, e.kind, e.size));
        if recent.len() == 3 {
            break;
        }
    }
    if recent.is_empty() {
        return format!("Nothing has happened at {} recently.", what);
    }
    format!("Following {}: {}", what, recent.join("; "))
}

/// The population of every region, for the split comparison.
fn region_pop(w: &World) -> Vec<i64> {
    let mut pop = vec![0i64; nexterra_core::land::REGIONS];
    for g in &w.groups {
        pop[g.region] += g.band.adults + g.band.children + g.band.old;
    }
    pop
}

/// One request, answered. Pure enough to test: the listener stays thin.
pub fn handle(
    method: &str,
    path: &str,
    body: &str,
    land: &str,
    snap: &Snapshot,
    control: &mut Control,
) -> (u16, &'static str, String) {
    let clean = path.split('?').next().unwrap_or("/");
    match (method, clean) {
        ("GET", "/") | ("GET", "/index.html") => (200, "text/html", VIEWER_HTML.to_string()),
        ("GET", "/land") => (200, "application/json", land.to_string()),
        ("GET", "/state") => (200, "application/json", json_state(snap)),
        ("POST", "/control") => {
            let mut paused = None;
            let mut speed = None;
            if let Some(i) = body.find("\"paused\"") {
                let rest = body[i + 8..].trim_start();
                let rest = rest.strip_prefix(':').unwrap_or(rest).trim_start();
                paused = Some(rest.starts_with("true"));
            }
            if let Some(i) = body.find("\"speed\"") {
                let rest = body[i + 7..].trim_start();
                let rest = rest.strip_prefix(':').unwrap_or(rest).trim_start();
                let num: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '-')
                    .collect();
                speed = num.parse().ok();
            }
            if let Some(p) = paused {
                control.paused = p;
            }
            if let Some(sp) = speed {
                if sp >= 1 && sp <= 8 {
                    control.speed = sp;
                }
            }
            // S5: god actions, jump, follow, stories and split requests.
            if let Some(g) = json_field(body, "god") {
                let week = json_field(&g, "week").and_then(|v| v.parse::<u64>().ok());
                let kind =
                    json_field(&g, "kind").and_then(|k| nexterra_core::god::kind_from_name(&k));
                let region = json_field(&g, "region")
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(-1);
                let people = json_field(&g, "people")
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(-1);
                if let (Some(week), Some(kind)) = (week, kind) {
                    control.god.push(nexterra_core::god::GodAction {
                        week,
                        kind,
                        region,
                        people,
                    });
                }
            }
            if let Some(j) = json_field(body, "jump").and_then(|v| v.parse::<u64>().ok()) {
                control.jump_request = Some(j);
                control.jump_result = None;
            }
            if let Some(f) = json_field(body, "follow") {
                control.follow_request = Some(f);
                control.follow_result = None;
            }
            if let Some(sr) = json_field(body, "stories").and_then(|v| v.parse::<u64>().ok()) {
                control.stories_request = sr;
            }
            // S7.3: a person request: the region and the people clicked.
            if let Some(pp) = json_field(body, "person") {
                let region =
                    json_field(&pp, "region").and_then(|v| v.parse::<i64>().ok()).unwrap_or(-1);
                let people =
                    json_field(&pp, "people").and_then(|v| v.parse::<i64>().ok()).unwrap_or(-1);
                if region >= 0 && people >= 0 {
                    control.person_request = Some((region as usize, people as usize));
                    control.person_result = None;
                }
            }
            if let Some(sp) = json_field(body, "split") {
                let years = json_field(&sp, "years")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(50);
                let mut gods = Vec::new();
                if let Some(g) = json_field(&sp, "god") {
                    let week = json_field(&g, "week").and_then(|v| v.parse::<u64>().ok());
                    let kind =
                        json_field(&g, "kind").and_then(|k| nexterra_core::god::kind_from_name(&k));
                    let region = json_field(&g, "region")
                        .and_then(|v| v.parse::<i64>().ok())
                        .unwrap_or(-1);
                    let people = json_field(&g, "people")
                        .and_then(|v| v.parse::<i64>().ok())
                        .unwrap_or(-1);
                    if let (Some(week), Some(kind)) = (week, kind) {
                        gods.push(nexterra_core::god::GodAction {
                            week,
                            kind,
                            region,
                            people,
                        });
                    }
                }
                control.split_request = Some(SplitReq { years, gods });
                control.split_result = None;
            }
            (200, "application/json", "{\"ok\":true}".to_string())
        }
        _ => (404, "text/plain", "not found".to_string()),
    }
}

fn respond(s: &mut TcpStream, status: u16, ctype: &str, body: &str) {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.0 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason,
        ctype,
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body.as_bytes());
}

fn find_seq(buf: &[u8], seq: &[u8]) -> Option<usize> {
    buf.windows(seq.len()).position(|w| w == seq)
}

fn serve_conn(
    mut s: TcpStream,
    land: &str,
    snap: &Arc<Mutex<Snapshot>>,
    ctrl: &Arc<Mutex<Control>>,
) {
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        match s.read(&mut tmp) {
            Ok(0) => break None,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_seq(&buf, b"\r\n\r\n") {
                    break Some(pos + 4);
                }
                if buf.len() > 262144 {
                    break None;
                }
            }
            Err(_) => break None,
        }
    };
    let header_end = match header_end {
        Some(e) => e,
        None => {
            let _ = s.flush();
            return;
        }
    };
    let text = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = text.split("\r\n");
    let request = lines.next().unwrap_or("");
    let mut parts = request.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    for l in lines {
        if l.len() > 16 && l[..14].eq_ignore_ascii_case("content-length") {
            content_length = l[15..].trim().parse().unwrap_or(0);
        }
    }
    // The body, if any: part may already sit in the buffer.
    let mut body = String::new();
    if buf.len() > header_end {
        body.push_str(&String::from_utf8_lossy(&buf[header_end..]));
    }
    while body.len() < content_length {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                body.push_str(&String::from_utf8_lossy(&tmp[..n]));
            }
            Err(_) => break,
        }
    }
    let snap_read = snap.lock().unwrap().clone();
    let mut control = ctrl.lock().unwrap();
    let (status, ctype, out) = handle(&method, &path, &body, land, &snap_read, &mut control);
    drop(control);
    respond(&mut s, status, ctype, &out);
}

/// Run the world and the server. Blocks until the process is killed.
pub fn run(seed: u64, port: u16, lan: bool) {
    let control = Arc::new(Mutex::new(Control {
        paused: false,
        speed: 1,
        autosaved_year: 0,
        god: Vec::new(),
        jump_request: None,
        jump_result: None,
        follow_request: None,
        follow_result: None,
        stories_request: 0,
        stories_result: Vec::new(),
        stories_busy: false,
        split_request: None,
        split_result: None,
        person_request: None,
        person_result: None,
    }));
    let start = World::new(seed);
    let snap: Arc<Mutex<Snapshot>> = Arc::new(Mutex::new(snapshot(&start)));
    let land = json_land(seed);

    // The world thread: steps the world and publishes a snapshot weekly.
    let wctrl = control.clone();
    let wsnap = snap.clone();
    let mut last_auto = std::time::Instant::now();
    let mut last_stories = 0u64;
    thread::spawn(move || {
        let mut w = World::new(seed);
        loop {
            // S5: serve page requests before stepping.
            serve_requests(&mut w, &wctrl, &mut last_stories);
            let (paused, speed) = {
                let c = wctrl.lock().unwrap();
                (c.paused, c.speed)
            };
            if paused {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            // A hundredth of a second of world per slice: speed 1 is
            // about 500 ticks a second, speed 8 about 4000.
            let batch = (500i64 * speed / 10).max(1) as usize;
            for _ in 0..batch {
                w.step();
            }
            if w.tick % 4 == 0 {
                let mut s = snapshot(&w);
                {
                    let c = wctrl.lock().unwrap();
                    s.autosaved_year = c.autosaved_year;
                    s.stories = c.stories_result.clone();
                    s.jump_result = c.jump_result.clone();
                    s.follow_result = c.follow_result.clone();
                    s.split_result = c.split_result.clone();
                    s.person = c.person_result.clone();
                }
                *wsnap.lock().unwrap() = s;
            }
            // S4.10: autosave every five minutes: a new file, then a rename.
            if last_auto.elapsed() >= Duration::from_secs(300) {
                if std::fs::create_dir_all("saves").is_ok() {
                    let tmp = std::path::Path::new("saves/seed.autosave.tmp");
                    let fin_path = format!("saves/seed{}.autosave", seed);
                    let fin = std::path::Path::new(&fin_path);
                    if nexterra_core::save::save(&w, tmp).is_ok() {
                        let _ = std::fs::rename(tmp, fin);
                        wctrl.lock().unwrap().autosaved_year = w.year() as i64;
                    }
                }
                last_auto = std::time::Instant::now();
            }
            thread::sleep(Duration::from_millis(100));
        }
    });

    let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
    let listener = match TcpListener::bind((host, port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot bind {host}:{port}: {e}");
            std::process::exit(2);
        }
    };
    eprintln!("nexterra viewer on http://{host}:{port} (seed {seed})");
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let c = control.clone();
                let sn = snap.clone();
                let land = land.clone();
                thread::spawn(move || serve_conn(s, &land, &sn, &c));
            }
            Err(_) => break,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn test_world() -> World {
        let mut w = World::new(1);
        for _ in 0..52 {
            w.step();
        }
        w
    }

    #[test]
    fn the_snapshot_is_a_pure_read() {
        let mut w = test_world();
        let h1 = w.hash();
        let s1 = snapshot(&w);
        let s2 = snapshot(&w);
        // Reading never changes the world, so the fingerprint stands.
        assert_eq!(w.hash(), h1);
        assert_eq!(s1.year, s2.year);
        assert_eq!(s1.groups.len(), s2.groups.len());
        // Stepping after a snapshot moves the world on.
        w.step();
        assert_ne!(snapshot(&w).tick, s1.tick);
    }

    #[test]
    fn the_page_is_served() {
        let w = test_world();
        let s = snapshot(&w);
        let land = json_land(1);
        let mut control = Control {
            paused: false,
            speed: 1,
            autosaved_year: 0,
            god: Vec::new(),
            jump_request: None,
            jump_result: None,
            follow_request: None,
            follow_result: None,
            stories_request: 0,
            stories_result: Vec::new(),
            stories_busy: false,
            split_request: None,
            split_result: None,
            person_request: None,
            person_result: None,
        };
        let (status, ctype, body) = handle("GET", "/", "", &land, &s, &mut control);
        assert_eq!(status, 200);
        assert_eq!(ctype, "text/html");
        assert!(body.contains("<!DOCTYPE html>"));
        let (status, _, _) = handle("GET", "/nope", "", &land, &s, &mut control);
        assert_eq!(status, 404);
    }

    #[test]
    fn the_land_and_state_are_json() {
        let w = test_world();
        let land = json_land(1);
        assert!(land.contains("\"regions\":["));
        assert!(land.contains("\"neighbors\":["));
        let s = snapshot(&w);
        let state = json_state(&s);
        assert!(state.contains(&format!("\"year\":{}", s.year)));
        assert!(state.contains("\"groups\":["));
        assert!(state.contains("\"events\":["));
        assert!(state.contains("\"ledger\":["));
        assert!(state.contains("\"feelings\":["));
        assert!(state.contains("\"choice\":{"));
    }

    #[test]
    fn the_stage_five_requests_parse() {
        let w = test_world();
        let s = snapshot(&w);
        let land = json_land(1);
        let mut control = Control {
            paused: false,
            speed: 1,
            autosaved_year: 0,
            god: Vec::new(),
            jump_request: None,
            jump_result: None,
            follow_request: None,
            follow_result: None,
            stories_request: 0,
            stories_result: Vec::new(),
            stories_busy: false,
            split_request: None,
            split_result: None,
            person_request: None,
            person_result: None,
        };
        let (status, _, _) = handle(
            "POST",
            "/control",
            "{\"god\":{\"week\":100,\"kind\":\"rain\",\"region\":-1,\"people\":-1},\"jump\":50,\"follow\":\"people:3\",\"stories\":2,\"split\":{\"years\":30,\"god\":{\"week\":120,\"kind\":\"plague\"}}}",
            &land,
            &s,
            &mut control,
        );
        assert_eq!(status, 200);
        assert_eq!(control.god.len(), 1);
        assert_eq!(control.god[0].kind, nexterra_core::god::GOD_RAIN);
        assert_eq!(control.jump_request, Some(50));
        assert_eq!(control.follow_request.as_deref(), Some("people:3"));
        assert_eq!(control.stories_request, 2);
        let sp = control.split_request.take().unwrap();
        assert_eq!(sp.years, 30);
        assert_eq!(sp.gods.len(), 1);
        assert_eq!(sp.gods[0].kind, nexterra_core::god::GOD_PLAGUE);
    }

    #[test]
    fn the_control_endpoint_parses_plainly() {
        let w = test_world();
        let s = snapshot(&w);
        let land = json_land(1);
        let mut control = Control {
            paused: false,
            speed: 1,
            autosaved_year: 0,
            god: Vec::new(),
            jump_request: None,
            jump_result: None,
            follow_request: None,
            follow_result: None,
            stories_request: 0,
            stories_result: Vec::new(),
            stories_busy: false,
            split_request: None,
            split_result: None,
            person_request: None,
            person_result: None,
        };
        let (status, _, _) = handle(
            "POST",
            "/control",
            "{\"paused\":true,\"speed\":4}",
            &land,
            &s,
            &mut control,
        );
        assert_eq!(status, 200);
        assert!(control.paused);
        assert_eq!(control.speed, 4);
        handle(
            "POST",
            "/control",
            "{\"paused\":false,\"speed\":2}",
            &land,
            &s,
            &mut control,
        );
        assert!(!control.paused);
        assert_eq!(control.speed, 2);
        // A speed outside 1..8 is ignored.
        handle(
            "POST",
            "/control",
            "{\"speed\":99}",
            &land,
            &s,
            &mut control,
        );
        assert_eq!(control.speed, 2);
    }

    /// S4: the snapshot carries every field the atlas paints with.
    #[test]
    fn the_atlas_fields_are_published() {
        let w = test_world();
        let s = snapshot(&w);
        assert_eq!(s.country_of.len(), REGIONS);
        assert_eq!(s.wild.len(), REGIONS);
        assert_eq!(s.cleared.len(), REGIONS);
        assert_eq!(s.farmed.len(), REGIONS);
        assert_eq!(s.wear.len(), REGIONS);
        assert!(!s.names.is_empty());
        assert_eq!(s.resistant.len(), s.dials.len());
        let j = json_state(&s);
        assert!(j.contains("\"country_of\""));
        assert!(j.contains("\"countries\""));
        assert!(j.contains("\"autosaved_year\""));
        assert!(j.contains("\"infected\""));
        assert!(j.contains("\"resistant\""));
    }
}
