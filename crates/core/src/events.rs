//! S2.8 events: a log of what happened, with year, place, kind, size
//! and the number of an earlier event as its cause. Old small events
//! squash into yearly totals, but every event a kept one points to
//! stays. Ids are permanent and are what `nexterra why` takes.

/// Kinds of events.
pub const EV_GROUP_DEATH: i64 = 1;
pub const EV_MIGRATION: i64 = 2;
pub const EV_MERGE: i64 = 3;
pub const EV_PROTEST: i64 = 4;
pub const EV_MOVE: i64 = 5;
pub const EV_FAMINE: i64 = 6;
pub const EV_DEATH_SPIKE: i64 = 7;
pub const EV_LEADER_RISE: i64 = 8;
pub const EV_LEADER_FALL: i64 = 9;
pub const EV_DISCOVERY: i64 = 10;
pub const EV_PEOPLE_SPLIT: i64 = 11;
pub const EV_PEOPLE_JOIN: i64 = 12;
// S3.7: war.
pub const EV_WAR: i64 = 13;
// S3.8: countries.
pub const EV_CONQUEST: i64 = 14;
pub const EV_UNION: i64 = 15;
pub const EV_BREAKAWAY: i64 = 16;
pub const EV_REPORT: i64 = 17;
// S3.10: disease.
pub const EV_PLAGUE: i64 = 18;
// S5.1: the god actions.
pub const EV_GOD_RAIN: i64 = 19;
pub const EV_GOD_DROUGHT: i64 = 20;
pub const EV_GOD_PLAGUE: i64 = 21;
pub const EV_GOD_GENIUS: i64 = 22;
pub const EV_GOD_PROPHET: i64 = 23;
pub const EV_GOD_SIGN: i64 = 24;
// S6: religions, myths and legend wars.
pub const EV_RELIGION: i64 = 25;
pub const EV_MYTH: i64 = 26;
pub const EV_LEGEND_WAR: i64 = 27;

/// S5.6: a kind important enough to jump to.
pub fn important(kind: i64) -> bool {
    matches!(
        kind,
        EV_FAMINE
            | EV_DEATH_SPIKE
            | EV_LEADER_RISE
            | EV_LEADER_FALL
            | EV_DISCOVERY
            | EV_PEOPLE_SPLIT
            | EV_PEOPLE_JOIN
            | EV_WAR
            | EV_CONQUEST
            | EV_UNION
            | EV_BREAKAWAY
            | EV_PLAGUE
            | EV_GOD_RAIN
            | EV_GOD_DROUGHT
            | EV_GOD_PLAGUE
            | EV_GOD_GENIUS
            | EV_GOD_PROPHET
            | EV_GOD_SIGN
            | EV_RELIGION
            | EV_LEGEND_WAR
    )
}

/// A year total has no single place.
pub const PLACE_TOTAL: i64 = -1;

/// An event older than this many years is a squash candidate.
pub const SQUASH_AGE_YEARS: i64 = 200;
/// Events below this size are small.
pub const SMALL_EVENT: i64 = 50;
/// Squash runs every this many years.
pub const SQUASH_PERIOD_YEARS: i64 = 50;

/// One event. `cause` is the id of an earlier event, or -1.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Event {
    pub id: i64,
    pub year: i64,
    pub place: i64,
    pub kind: i64,
    pub size: i64,
    pub cause: i64,
}

/// The log: events sorted by (year, id), and the next permanent id.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct EventLog {
    pub events: Vec<Event>,
    pub next_id: i64,
}

impl EventLog {
    pub fn new() -> EventLog {
        EventLog {
            events: Vec::new(),
            next_id: 0,
        }
    }

    /// Record an event and return its id. The caller passes the cause
    /// id (or -1); `record` never checks it, so tests stay plain.
    pub fn record(&mut self, year: i64, place: i64, kind: i64, size: i64, cause: i64) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        self.events.push(Event {
            id,
            year,
            place,
            kind,
            size,
            cause,
        });
        id
    }

    /// The newest event of a kind in a region within `within` years of
    /// `year`, or -1. Places: -1 matches only totals; `place` matches
    /// exactly. The log is sorted by year, so the scan runs backwards:
    /// the first match is the newest, and once past the window there
    /// can be none.
    pub fn recent(&self, kind: i64, place: i64, year: i64, within: i64) -> i64 {
        for e in self.events.iter().rev() {
            if e.year < year - within {
                break;
            }
            if e.kind == kind && e.place == place && e.year <= year {
                return e.id;
            }
        }
        -1
    }

    /// Squash small events older than SQUASH_AGE_YEARS into per-(year,
    /// kind) totals, keeping every event a kept one points to. Runs at
    /// the year boundary every SQUASH_PERIOD_YEARS years.
    pub fn squash(&mut self, current_year: i64) {
        let cutoff = current_year - SQUASH_AGE_YEARS;
        // The ids some event points to, sorted, for a binary search.
        let mut cited: Vec<i64> = self.events.iter().map(|e| e.cause).collect();
        cited.sort_unstable();
        // Split into keepers and squash candidates.
        let mut kept: Vec<Event> = Vec::with_capacity(self.events.len());
        let mut cand: Vec<Event> = Vec::new();
        for e in self.events.iter() {
            if e.year <= cutoff && e.size < SMALL_EVENT && !cited.binary_search(&e.id).is_ok() {
                cand.push(e.clone());
            } else {
                kept.push(e.clone());
            }
        }
        if cand.is_empty() {
            return;
        }
        // One total per (year, kind), summed.
        let mut totals: Vec<(i64, i64, i64)> = Vec::new(); // (year, kind, size)
        for e in cand.iter() {
            match totals.iter_mut().find(|t| t.0 == e.year && t.1 == e.kind) {
                Some(t) => t.2 += e.size,
                None => totals.push((e.year, e.kind, e.size)),
            }
        }
        totals.sort_unstable();
        // The log stays sorted by (year, id): merge the totals into the
        // kept events by year, giving each total a fresh id.
        let mut out: Vec<Event> = Vec::with_capacity(kept.len() + totals.len());
        let mut ti = 0usize;
        let mut last_year = i64::MIN;
        for e in kept.iter() {
            // Totals of earlier or equal years go before this event's
            // year; equal years sort totals before real events by place.
            while ti < totals.len()
                && (totals[ti].0 < e.year || (totals[ti].0 == e.year && PLACE_TOTAL < e.place))
            {
                out.push(Event {
                    id: self.next_id,
                    year: totals[ti].0,
                    place: PLACE_TOTAL,
                    kind: totals[ti].1,
                    size: totals[ti].2,
                    cause: -1,
                });
                self.next_id += 1;
                ti += 1;
            }
            out.push(e.clone());
            last_year = e.year;
        }
        while ti < totals.len() {
            out.push(Event {
                id: self.next_id,
                year: totals[ti].0,
                place: PLACE_TOTAL,
                kind: totals[ti].1,
                size: totals[ti].2,
                cause: -1,
            });
            self.next_id += 1;
            ti += 1;
        }
        let _ = last_year;
        self.events = out;
    }
}
