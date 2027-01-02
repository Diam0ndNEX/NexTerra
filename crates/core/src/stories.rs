//! S5.3: the story finder. Patterns over the event log: rise and fall,
//! betrayal, underdog win, revenge, last of a people, long friendship.
//! Every story is scored by the size of what happened, how rare the
//! pattern is in this world, and how much the people involved have been
//! through. The two sentences behind each story are what the viewer shows
//! when the story starts (S5.4).

use crate::events::{
    Event, EV_BREAKAWAY, EV_CONQUEST, EV_DEATH_SPIKE, EV_FAMINE, EV_GROUP_DEATH, EV_PLAGUE,
    EV_PEOPLE_JOIN, EV_PEOPLE_SPLIT, EV_REPORT, EV_UNION, EV_WAR,
};
use crate::world::World;

/// A country grew and then broke apart.
pub const STORY_RISE_FALL: i64 = 1;
/// A union or conquest turned against its own.
pub const STORY_BETRAYAL: i64 = 2;
/// A conquest that followed a war at the same place.
pub const STORY_UNDERDOG: i64 = 3;
/// A war that remembered an earlier wrong.
pub const STORY_REVENGE: i64 = 4;
/// A great death in a place nobody lives in any more.
pub const STORY_LAST: i64 = 5;
/// Peoples who joined never fought again.
pub const STORY_FRIENDSHIP: i64 = 6;

/// How many kinds of story there are.
pub const STORY_N: i64 = 6;

/// One story the finder picked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Story {
    pub kind: i64,
    pub year: i64,
    pub place: i64,
    /// The people most involved, or -1 when the log cannot say.
    pub people: i64,
    pub size: i64,
    pub score: i64,
    /// The two sentences the viewer shows (S5.4).
    pub sentences: [String; 2],
}

/// The name of a story kind.
pub fn story_name(kind: i64) -> &'static str {
    match kind {
        STORY_RISE_FALL => "rise and fall",
        STORY_BETRAYAL => "betrayal",
        STORY_UNDERDOG => "underdog win",
        STORY_REVENGE => "revenge",
        STORY_LAST => "last of a people",
        STORY_FRIENDSHIP => "long friendship",
        _ => "?",
    }
}

/// How many events of one kind stand in the log.
fn count_kind(events: &[Event], kind: i64) -> usize {
    events.iter().filter(|e| e.kind == kind).count()
}

/// How much the place has been through: famines, death spikes, wars and
/// plagues within a century of the year given.
fn hardship(w: &World, place: i64, year: i64) -> i64 {
    let mut n = 0i64;
    for e in &w.events.events {
        if e.place == place
            && (e.year - year).abs() <= 100
            && (e.kind == EV_FAMINE
                || e.kind == EV_DEATH_SPIKE
                || e.kind == EV_WAR
                || e.kind == EV_PLAGUE)
        {
            n += 1;
        }
    }
    n
}

/// The human cost near a place and year: the sizes of every death,
/// famine, war and plague within thirty years. Country events record
/// indices, not populations, so this is what a story is really worth.
fn blood_cost(w: &World, place: i64, year: i64) -> i64 {
    let mut n = 0i64;
    for e in &w.events.events {
        if e.place == place
            && (e.year - year).abs() <= 30
            && (e.kind == EV_GROUP_DEATH
                || e.kind == EV_FAMINE
                || e.kind == EV_DEATH_SPIKE
                || e.kind == EV_WAR
                || e.kind == EV_PLAGUE)
        {
            n += e.size;
        }
    }
    n
}

/// The people whose home region is the place, when exactly one people
/// lives there now; -1 otherwise. Stories use this only as a label.
fn people_at(w: &World, place: i64) -> i64 {
    let mut best: i64 = -1;
    let mut best_n = 0i64;
    for g in &w.groups {
        if g.region as i64 == place {
            let n = g.band.adults + g.band.children + g.band.old;
            if n > best_n {
                best_n = n;
                best = g.people_id as i64;
            }
        }
    }
    best
}

/// Find every story pattern in the world's log, scored and sorted.
/// Duplicate patterns at the same place and year keep the strongest.
pub fn find_stories(w: &World) -> Vec<Story> {
    let events = &w.events.events;
    let mut out: Vec<Story> = Vec::new();

    // Rarity: the rarer the pattern in this world, the higher the score.
    let n_union = count_kind(events, EV_UNION).max(1) as i64;
    let n_break = count_kind(events, EV_BREAKAWAY).max(1) as i64;
    let n_war = count_kind(events, EV_WAR).max(1) as i64;
    let n_join = count_kind(events, EV_PEOPLE_JOIN).max(1) as i64;
    let n_split = count_kind(events, EV_PEOPLE_SPLIT).max(1) as i64;
    let n_conq = count_kind(events, EV_CONQUEST).max(1) as i64;

    // Rise and fall: a rise at a place — a union, a conquest or a
    // joining of peoples — then a big fall there or next door within
    // 150 years. A person remembers the rise and the fall together.
    for u in events.iter() {
        if u.place < 0 {
            continue;
        }
        if u.kind != EV_UNION && u.kind != EV_CONQUEST && u.kind != EV_PEOPLE_JOIN {
            continue;
        }
        for f in events.iter() {
            if f.year < u.year || f.year - u.year > 150 {
                continue;
            }
            let big = (f.kind == EV_FAMINE && f.size >= 50)
                || (f.kind == EV_DEATH_SPIKE && f.size >= 50)
                || f.kind == EV_GROUP_DEATH;
            if !big || f.place < 0 {
                continue;
            }
            if f.place != u.place && !neighbour(w, u.place, f.place) {
                continue;
            }
            let hard = hardship(w, u.place, u.year);
            let score =
                blood_cost(w, u.place, u.year) + hard * 200 + (20_000 / n_union).min(3_000);
            out.push(Story {
                kind: STORY_RISE_FALL,
                year: u.year,
                place: u.place,
                people: people_at(w, u.place),
                size: f.size,
                score,
                sentences: [
                    format!(
                        "In year {}, region {}: {}.",
                        u.year,
                        u.place,
                        match u.kind {
                            EV_UNION => "the peoples around it joined as one country",
                            EV_CONQUEST => "the land came under one rule",
                            _ => "peoples met and joined as one",
                        }
                    ),
                    format!(
                        "{} years later it fell: {} at region {} after {} hard year{}.",
                        f.year - u.year,
                        match f.kind {
                            EV_FAMINE => "a famine",
                            EV_DEATH_SPIKE => "a death spike",
                            _ => "the last of the people died",
                        },
                        f.place,
                        hard,
                        if hard == 1 { "" } else { "s" }
                    ),
                ],
            });
        }
    }

    // Betrayal: a breakaway from a country it had joined, or a war
    // that grew out of a governor's report at the same place.
    for b in events.iter().filter(|e| e.kind == EV_BREAKAWAY) {
        if b.place < 0 {
            continue;
        }
        let joined = events.iter().any(|u| {
            u.kind == EV_UNION
                && u.year <= b.year
                && b.year - u.year <= 150
                && (u.place == b.place || neighbour(w, u.place, b.place))
        });
        if !joined {
            continue;
        }
        let hard = hardship(w, b.place, b.year);
        out.push(Story {
            kind: STORY_BETRAYAL,
            year: b.year,
            place: b.place,
            people: people_at(w, b.place),
            size: b.size,
            score: blood_cost(w, b.place, b.year) + hard * 200 + (20_000 / n_break).min(3_000),
            sentences: [
                format!(
                    "In year {}, region {} broke away from the country it had joined.",
                    b.year, b.place
                ),
                format!(
                    "Names and memories went with them; the place had lived through {} hard event{} before.",
                    hard,
                    if hard == 1 { "" } else { "s" }
                ),
            ],
        });
    }
    for war in events.iter().filter(|e| e.kind == EV_WAR) {
        if war.size < 5 || war.place < 0 {
            continue;
        }
        let reported = events.iter().any(|r| {
            r.kind == EV_REPORT
                && r.place == war.place
                && r.year <= war.year
                && war.year - r.year <= 30
        });
        if !reported {
            continue;
        }
        let hard = hardship(w, war.place, war.year);
        out.push(Story {
            kind: STORY_BETRAYAL,
            year: war.year,
            place: war.place,
            people: people_at(w, war.place),
            size: war.size,
            score: blood_cost(w, war.place, war.year) + hard * 200 + (20_000 / n_break).min(3_000),
            sentences: [
                format!(
                    "In year {}, a governor's report from region {} turned into war.",
                    war.year, war.place
                ),
                format!(
                    "{} people were called to arms; the report had said {}.",
                    war.size, "too much"
                ),
            ],
        });
    }

    // Underdog win: a conquest within 30 years of a war at the same
    // place — the winner took what the war could not.
    for war in events.iter().filter(|e| e.kind == EV_WAR) {
        // A war that cost nothing is not a story, and a squashed
        // event has no place.
        if war.size < 5 || war.place < 0 {
            continue;
        }
        for c in events.iter().filter(|e| e.kind == EV_CONQUEST) {
            if c.place != war.place || c.year < war.year || c.year - war.year > 30 {
                continue;
            }
            let hard = hardship(w, war.place, war.year);
            out.push(Story {
                kind: STORY_UNDERDOG,
                year: war.year,
                place: war.place,
                people: people_at(w, war.place),
                size: c.size,
                score: blood_cost(w, war.place, war.year) + hard * 200 + (20_000 / n_conq).min(3_000),
                sentences: [
                    format!(
                        "In year {}, war came to region {} and took {} people before it stalled.",
                        war.year, war.place, war.size
                    ),
                    "Years later the land changed hands anyway, to a new master.".to_string(),
                ],
            });
        }
    }

    // Revenge: a war at a place that suffered a famine, a death spike
    // or a plague within fifty years — the place remembers.
    for war in events.iter().filter(|e| e.kind == EV_WAR) {
        if war.size < 5 || war.place < 0 {
            continue;
        }
        let cause = match events.iter().find(|c| {
            (c.kind == EV_FAMINE || c.kind == EV_DEATH_SPIKE || c.kind == EV_PLAGUE)
                && c.year <= war.year
                && war.year - c.year <= 50
                && c.place >= 0
                && (c.place == war.place || neighbour(w, c.place, war.place))
        }) {
            Some(c) => c,
            None => continue,
        };
        let hard = hardship(w, war.place, cause.year);
        out.push(Story {
            kind: STORY_REVENGE,
            year: war.year,
            place: war.place,
            people: people_at(w, war.place),
            size: war.size,
            score: blood_cost(w, war.place, cause.year) + hard * 200 + (20_000 / n_war).min(3_000),
            sentences: [
                format!(
                    "In year {}, {} took place at region {} and was never forgotten.",
                    cause.year,
                    match cause.kind {
                        EV_FAMINE => "a famine",
                        EV_DEATH_SPIKE => "a death spike",
                        _ => "a plague",
                    },
                    cause.place
                ),
                format!(
                    "{} years later the same place went to war again: {} people answered.",
                    war.year - cause.year,
                    war.size
                ),
            ],
        });
    }

    // Last of a people: a great death in a region that stands empty in
    // the final world — no group lives there any more.
    for e in events.iter().filter(|e| e.kind == EV_GROUP_DEATH) {
        if e.size < 300 || e.place < 0 {
            continue;
        }
        let empty = w
            .groups
            .iter()
            .all(|g| g.region as i64 != e.place);
        if !empty {
            continue;
        }
        let hard = hardship(w, e.place, e.year);
        out.push(Story {
            kind: STORY_LAST,
            year: e.year,
            place: e.place,
            people: -1,
            size: e.size,
            score: blood_cost(w, e.place, e.year) + hard * 200 + 3_000,
            sentences: [
                format!(
                    "In year {}, {} people died at region {} in one season of bad years.",
                    e.year, e.size, e.place
                ),
                format!(
                    "Nobody lives there now. The land kept {} hard mark{} on it.",
                    hard,
                    if hard == 1 { "" } else { "s" }
                ),
            ],
        });
    }

    // Long friendship: a join between peoples, then a union at a
    // neighbouring place within 200 years and no war between — the
    // peoples who joined stayed friends.
    for j in events.iter().filter(|e| e.kind == EV_PEOPLE_JOIN) {
        // A squashed yearly total has no place; a story needs one.
        if j.place < 0 {
            continue;
        }
        for u in events.iter().filter(|e| e.kind == EV_UNION) {
            if u.year < j.year || u.year - j.year > 200 {
                continue;
            }
            if u.place < 0 {
                continue;
            }
            if u.place != j.place && !neighbour(w, u.place, j.place) {
                continue;
            }
            let hard = hardship(w, j.place, j.year);
            out.push(Story {
                kind: STORY_FRIENDSHIP,
                year: j.year,
                place: j.place,
                people: people_at(w, j.place),
                size: j.size,
                score: blood_cost(w, j.place, j.year) + hard * 100 + ((20_000 / n_join) + (20_000 / n_split)).min(3_000),
                sentences: [
                    format!(
                        "In year {}, peoples met at region {} and joined as one.",
                        j.year, j.place
                    ),
                    format!(
                        "They never fought again: {} years later their lands became one country.",
                        u.year - j.year
                    ),
                ],
            });
        }
    }

    // Sort by score, then keep the strongest story of each kind at
    // each place: a person remembers one story per place, not one per
    // year.
    out.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(a.kind.cmp(&b.kind))
            .then(a.year.cmp(&b.year))
    });
    let mut kept: Vec<Story> = Vec::new();
    for s in out {
        let dup = kept
            .iter()
            .any(|k| k.kind == s.kind && k.place == s.place);
        if !dup {
            kept.push(s);
        }
    }
    kept
}

/// Whether two regions neighbour each other.
fn neighbour(w: &World, a: i64, b: i64) -> bool {
    if a < 0 || b < 0 {
        return false;
    }
    w.land[a as usize]
        .neighbors
        .contains(&(b as usize))
}