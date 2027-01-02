//! Myths (S6.3): when a memory passes to a new generation it may
//! change — bigger numbers, a new villain, a wrong place. Each people
//! keeps its twelve strongest legends. Legends move dials and can
//! start wars.
//!
//! Rule 2: no floats, no HashMap iteration, no system time; every
//! random pick comes from rng::draw.

use crate::rng::draw;

/// At most this many legends per people.
pub const MAX_MYTHS: usize = 12;
/// Strength a legend loses every year.
pub const MYTH_FADE: i64 = 40;
/// A memory this weak or weaker is ready to pass into legend.
pub const MEMORY_PASS_LIMIT: i64 = 250;
/// The legend must still be told for it to start a war.
pub const WAR_STRENGTH: i64 = 100;
/// The magnitude a legend needs to start a war: the telling must have
/// grown beyond what happened.
pub const WAR_MAGNITUDE: i64 = 400;
/// The adults a people needs to act on a legend.
pub const WAR_ADULTS: i64 = 200;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Myth {
    /// The memory it grew from, one of the MEM_ codes.
    pub kind: i64,
    /// The year it actually happened.
    pub origin_year: i64,
    /// The year it became a legend.
    pub recorded_year: i64,
    /// How big the telling has grown, 1 to 1000.
    pub magnitude: i64,
    /// The people the legend blames: a people index, or -1.
    pub villain: i64,
    /// Where the legend says it happened.
    pub place: usize,
    /// Where it actually happened.
    pub true_place: usize,
    /// How strongly it is told, 1 to 1000; it fades every year.
    pub strength: i64,
}

impl Myth {
    /// A legend told in the world's own words.
    pub fn sentence(&self, names: &[String], my_name: &str) -> String {
        let villain = match self.villain {
            -1 => String::new(),
            v if (v as usize) < names.len() => format!(" and blamed the {} ", names[v as usize]),
            _ => String::new(),
        };
        format!(
            "{} tells that in year {} {}at region {} the world changed forever — though it truly happened at region {}.",
            my_name, self.recorded_year, villain, self.place, self.true_place
        )
    }
}

/// One people's legend bank: at most MAX_MYTHS, strongest first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MythBank {
    pub items: Vec<Myth>,
}

impl MythBank {
    pub fn new() -> MythBank {
        MythBank { items: Vec::new() }
    }

    /// Remember a legend: the bank keeps the twelve strongest.
    pub fn remember(&mut self, m: Myth) {
        if m.strength <= 0 || m.strength > 1000 {
            return;
        }
        // One legend per kind at one place: the stronger telling wins.
        for old in self.items.iter_mut() {
            if old.kind == m.kind && old.place == m.place {
                if m.magnitude > old.magnitude {
                    old.magnitude = m.magnitude;
                    old.villain = m.villain;
                    old.recorded_year = m.recorded_year;
                }
                return;
            }
        }
        if self.items.len() < MAX_MYTHS {
            self.insert_sorted(m);
            return;
        }
        if m.strength > self.items[MAX_MYTHS - 1].strength {
            self.items.pop();
            self.insert_sorted(m);
        }
    }

    fn insert_sorted(&mut self, m: Myth) {
        let pos = self
            .items
            .iter()
            .position(|x| x.strength < m.strength)
            .unwrap_or(self.items.len());
        self.items.insert(pos, m);
    }

    /// Start of a new year: legends fade; the empty ones are forgotten.
    pub fn fade_year(&mut self) {
        let mut w = 0usize;
        for i in 0..self.items.len() {
            let mut m = self.items[i];
            m.strength -= MYTH_FADE;
            if m.strength > 0 {
                self.items[w] = m;
                w += 1;
            }
        }
        self.items.truncate(w);
    }

    /// The strongest legend, if any.
    pub fn strongest(&self) -> Option<&Myth> {
        self.items.first()
    }
}

/// Turn a fading memory into a legend. The telling grows (bigger
/// numbers), may name a new villain, and may move to a wrong place —
/// all from the seed, so the same world always tells the same legends.
///
/// `neighbors` are the regions next to the true place; `candidate_villain`
/// is the neighbouring people the memory blames, if any (-1 for none).
pub fn mutate(
    seed: u64,
    people: usize,
    mem_kind: i64,
    origin_year: i64,
    mem_strength: i64,
    true_place: usize,
    neighbors: &[usize],
    candidate_villain: i64,
    recorded_year: i64,
) -> Myth {
    // Bigger numbers: the telling adds to what actually happened.
    let growth = (draw(seed, 65, people as u64, origin_year as u64) % 300) as i64;
    let magnitude = (mem_strength + 100 + growth).clamp(1, 1000);
    // A new villain: half the legends name someone who did not do it.
    let villain = if candidate_villain >= 0 && draw(seed, 65, people as u64, 1) % 2 == 0 {
        candidate_villain
    } else {
        -1
    };
    // A wrong place: a third of the legends move it to a neighbour.
    let place = if !neighbors.is_empty() && draw(seed, 65, people as u64, 2) % 3 == 0 {
        let pick = (draw(seed, 65, people as u64, 3) % neighbors.len() as u64) as usize;
        neighbors[pick]
    } else {
        true_place
    };
    Myth {
        kind: mem_kind,
        origin_year,
        recorded_year,
        magnitude,
        villain,
        place,
        true_place,
        strength: mem_strength.clamp(50, 1000),
    }
}
