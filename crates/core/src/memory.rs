//! Memories: every group keeps its eight strongest memories — what
//! happened, when, how strong, and who is blamed or thanked. Strength
//! fades every year; a new memory replaces the weakest one when it is
//! stronger, so the bank always holds the group's eight strongest.
//!
//! S2.6 learning reads these memories; the `who` field stays 0 (nobody)
//! until S2.7 gives the groups leaders to blame or thank.

/// At most this many memories per group.
pub const MAX_MEMORIES: usize = 8;
/// Strength lost per year, a starting value meant to be tuned.
pub const FADE_PER_YEAR: i64 = 50;

// What happened.
pub const MEM_STARVATION: i64 = 1;
pub const MEM_DEATHS: i64 = 2;
pub const MEM_PROTEST: i64 = 3;
pub const MEM_MOVE: i64 = 4;
// S3.7: war — who attacked whom.
pub const MEM_WAR: i64 = 5;
// S3.10: plague.
pub const MEM_PLAGUE: i64 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Memory {
    /// What happened, one of the MEM_ codes.
    pub kind: i64,
    /// The year it happened.
    pub year: i64,
    /// How strong it is, 1 to 1000; it fades every year.
    pub strength: i64,
    /// Who is blamed or thanked; 0 means nobody yet.
    pub who: i64,
}

impl Memory {
    pub fn new(kind: i64, year: i64, strength: i64) -> Memory {
        Memory {
            kind,
            year,
            strength,
            who: 0,
        }
    }
}

/// One group's memory bank: at most eight, strongest first.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Memories {
    pub items: Vec<Memory>,
}

impl Memories {
    pub fn new() -> Memories {
        Memories { items: Vec::new() }
    }

    /// Remember something: the bank keeps the eight strongest. A new
    /// memory replaces the weakest one only when it is stronger; a weaker
    /// newcomer is forgotten at once.
    pub fn remember(&mut self, m: Memory) {
        if m.strength <= 0 || m.strength > 1000 {
            return;
        }
        if self.items.len() < MAX_MEMORIES {
            self.insert_sorted(m);
            return;
        }
        let weakest = self.items[MAX_MEMORIES - 1].strength;
        if m.strength > weakest {
            self.items.pop();
            self.insert_sorted(m);
        }
    }

    fn insert_sorted(&mut self, m: Memory) {
        let pos = self
            .items
            .iter()
            .position(|x| x.strength < m.strength)
            .unwrap_or(self.items.len());
        self.items.insert(pos, m);
    }

    /// Start of a new year: every memory loses strength, and the ones
    /// faded to nothing are forgotten. Fading lowers every strength by
    /// the same amount, so the strongest-first order cannot change.
    pub fn fade_year(&mut self) {
        let mut w = 0usize;
        for i in 0..self.items.len() {
            let mut m = self.items[i];
            m.strength -= FADE_PER_YEAR;
            if m.strength > 0 {
                self.items[w] = m;
                w += 1;
            }
        }
        self.items.truncate(w);
    }
}
