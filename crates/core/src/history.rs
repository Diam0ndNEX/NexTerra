//! History books (S6.4): each country writes its own version from
//! what it knows and wants to believe. The book shows the winner's
//! telling, the loser's telling and the truth side by side.
//!
//! The truth is the event log as it stands; the tellings come from
//! the peoples' beliefs and legends, so a country that was beaten can
//! still tell that it won.

use crate::beliefs::Belief;
use crate::events::{
    Event, EV_CONQUEST, EV_FAMINE, EV_GOD_DROUGHT, EV_GOD_PLAGUE, EV_GOD_RAIN, EV_LEGEND_WAR,
    EV_PLAGUE, EV_WAR,
};
use crate::myths::Myth;
use crate::world::World;

/// One event, told three ways.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BookEntry {
    pub year: i64,
    /// What the winner says happened.
    pub winner_tale: String,
    /// What the loser says happened.
    pub loser_tale: String,
    /// What the event log says happened.
    pub truth: String,
}

/// One country's book.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HistoryBook {
    pub country: usize,
    pub name: String,
    pub entries: Vec<BookEntry>,
}

/// The regions of a country.
fn country_regions(w: &World, country: usize) -> Vec<usize> {
    (0..w.country_of.len())
        .filter(|&i| w.country_of[i] == country as i64)
        .collect()
}

/// The belief a people holds about one event, if any.
fn belief_about(w: &World, people: usize, event_id: i64) -> Option<Belief> {
    w.beliefs[people]
        .items
        .iter()
        .find(|b| b.event_id == event_id)
        .copied()
}

/// The legend a people tells about an event of its kind near a year.
fn myth_about(w: &World, people: usize, kind: i64, year: i64) -> Option<Myth> {
    w.myths[people]
        .items
        .iter()
        .find(|m| m.kind == kind && (m.origin_year - year).abs() <= 30)
        .copied()
}

fn tale(w: &World, people: usize, ev: &Event, side: &str) -> String {
    let name = w
        .names
        .get(people)
        .cloned()
        .unwrap_or_else(|| "someone".to_string());
    if let Some(b) = belief_about(w, people, ev.id) {
        return format!("{} says: {}", name, b.sentence(&w.names, &name));
    }
    if let Some(m) = myth_about(w, people, ev.kind, ev.year) {
        return format!("{} tells: {}", name, m.sentence(&w.names, &name));
    }
    match side {
        "winner" => format!(
            "{} says: we were there in year {} and we prevailed.",
            name, ev.year
        ),
        _ => format!(
            "{} says: it happened to us in year {}. We do not know why.",
            name, ev.year
        ),
    }
}

fn truth_line(_w: &World, ev: &Event) -> String {
    let kind = match ev.kind {
        EV_WAR => "war",
        EV_CONQUEST => "conquest",
        EV_FAMINE => "famine",
        EV_PLAGUE => "plague",
        EV_GOD_RAIN => "rain from the sky",
        EV_GOD_DROUGHT => "drought from the sky",
        EV_GOD_PLAGUE => "plague from the sky",
        EV_LEGEND_WAR => "war started by a legend",
        _ => "event",
    };
    format!(
        "year {}: {} at region {}, size {}, cause {}",
        ev.year, kind, ev.place, ev.size, ev.cause
    )
}

/// Write one country's history book: the events that touched it, told
/// by the winner, by the loser, and by the log.
pub fn book(w: &World, country: usize) -> HistoryBook {
    let regions = country_regions(w, country);
    let leader = w
        .countries
        .get(country)
        .map(|c| c.leader_people)
        .unwrap_or(0);
    let name = w
        .names
        .get(leader)
        .cloned()
        .unwrap_or_else(|| format!("country {}", country));

    // The events that touched this country, biggest first.
    let mut touched: Vec<&Event> = w
        .events
        .events
        .iter()
        .filter(|e| {
            let in_country = regions.contains(&(e.place as usize));
            let about_us = e.cause == leader as i64 || e.size == leader as i64;
            let big_kind = matches!(
                e.kind,
                EV_WAR
                    | EV_CONQUEST
                    | EV_FAMINE
                    | EV_PLAGUE
                    | EV_LEGEND_WAR
                    | EV_GOD_RAIN
                    | EV_GOD_DROUGHT
                    | EV_GOD_PLAGUE
            );
            big_kind && (in_country || about_us)
        })
        .collect();
    touched.sort_by(|a, b| b.size.cmp(&a.size).then(a.year.cmp(&b.year)));
    touched.truncate(6);

    let mut entries = Vec::new();
    for ev in touched {
        // The winner: for a war or conquest, the cause people; for the
        // rest, the country's own leader people.
        let winner = if (ev.kind == EV_WAR || ev.kind == EV_CONQUEST || ev.kind == EV_LEGEND_WAR)
            && ev.cause >= 0
        {
            ev.cause as usize
        } else {
            leader
        };
        // The loser: another people present at the place, if we can find one.
        let loser = {
            let mut found = None;
            for &r in regions.iter() {
                for g in w.groups.iter() {
                    if g.region == r && g.people_id != winner && g.people_id != leader {
                        found = Some(g.people_id);
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            found.unwrap_or(leader)
        };
        entries.push(BookEntry {
            year: ev.year,
            winner_tale: tale(w, winner, ev, "winner"),
            loser_tale: tale(w, loser, ev, "loser"),
            truth: truth_line(w, ev),
        });
    }

    HistoryBook {
        country,
        name,
        entries,
    }
}

/// Print one book side by side: winner, loser, truth.
pub fn print_book(w: &World, country: usize, out: &mut String) {
    let b = book(w, country);
    out.push_str(&format!("the history book of {}:\n", b.name));
    if b.entries.is_empty() {
        out.push_str("  nothing written down yet.\n");
        return;
    }
    for e in &b.entries {
        out.push_str(&format!("year {}:\n", e.year));
        out.push_str(&format!("  winner: {}\n", e.winner_tale));
        out.push_str(&format!("  loser:  {}\n", e.loser_tale));
        out.push_str(&format!("  truth:  {}\n", e.truth));
    }
}
