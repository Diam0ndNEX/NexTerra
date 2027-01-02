//! Learning: when a group makes a big choice, it notes the dial behind
//! that choice and its wellbeing. One year and five years later the
//! group compares its wellbeing with the average of all other groups of
//! its people at the same moment. Better: the dial moves up a little.
//! Worse: down.
//!
//! The comparison is against the peers of the same moment, not against
//! the group's own past: otherwise one drought teaches everyone that
//! whatever they did was wrong. It is naive on purpose — unrelated
//! events may get the credit, and that is what makes superstition.
//!
//! The moves of all groups of a people are added up and applied once a
//! year through `Dial::push`, so the top speed holds. Every move is
//! saved with its cause.

/// How far a dial moves per learning result, a starting value meant to
/// be tuned. Ten points a year is the top speed, so two results fit.
pub const LEARN_STEP: i64 = 20;
/// At most this many pending comparisons per group; the oldest go first.
pub const MAX_PENDING: usize = 16;

// Dial indices, in Dials spec order.
pub const DIAL_SAVE_FOOD: usize = 0;
pub const DIAL_MOVE_EARLY: usize = 1;
pub const DIAL_PROTEST: usize = 2;
pub const DIAL_SHARE_FOOD: usize = 6;

/// A big choice a group made, and what it was holding when it made it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Episode {
    /// The year the choice began.
    pub start_year: i64,
    /// The dial behind the choice.
    pub dial: usize,
    /// The store at the start, food units.
    pub start_store: i64,
    /// The deaths of the last four weeks at the start.
    pub start_deaths: i64,
    /// The hunger feeling at the start, 0 to 1000.
    pub start_hunger: i64,
}

/// A comparison that is due in a future year, with its cause.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PendingCheck {
    /// The year the comparison is due.
    pub due_year: i64,
    /// The dial the result will move.
    pub dial: usize,
    /// The year of the choice that caused it.
    pub cause_year: i64,
    /// The action code of the choice that caused it.
    pub cause_kind: i64,
}

/// A dial move that learning produced, with its cause.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LearningMove {
    /// The year the move was decided.
    pub year: i64,
    /// The people whose dial moves.
    pub people: usize,
    /// The dial that moves.
    pub dial: usize,
    /// Signed points the group wanted the dial to move.
    pub delta: i64,
    /// The year of the choice that caused it.
    pub cause_year: i64,
    /// The action code of the choice that caused it.
    pub cause_kind: i64,
}

/// How good a group looks right now, in food units. Starting weights,
/// meant to be tuned: one hunger point counts as 20 food, one recent
/// death as 2000.
pub fn score(store: i64, hunger: i64, recent_deaths: i64) -> i64 {
    store - hunger * 20 - recent_deaths * 2000
}

/// The dial behind a big choice, or None for work and follow.
pub fn dial_for(action: crate::actions::Action) -> Option<usize> {
    use crate::actions::Action;
    match action {
        Action::Save => Some(DIAL_SAVE_FOOD),
        Action::Move => Some(DIAL_MOVE_EARLY),
        Action::Share => Some(DIAL_SHARE_FOOD),
        Action::Protest => Some(DIAL_PROTEST),
        Action::Work | Action::Follow => None,
    }
}

/// One group's learning state: its last big choice and the comparisons
/// still due. It travels with the group through merges and splits.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Learning {
    /// The last big choice, if any.
    pub episode: Option<Episode>,
    /// Comparisons due in future years, oldest first.
    pub pending: Vec<PendingCheck>,
}

impl Learning {
    pub fn new() -> Learning {
        Learning {
            episode: None,
            pending: Vec::new(),
        }
    }

    /// A big choice was made: note it, and schedule the comparisons due
    /// one and five years later. Returns nothing; the previous episode
    /// keeps its scheduled comparisons.
    pub fn note_choice(
        &mut self,
        year: i64,
        dial: usize,
        store: i64,
        deaths: i64,
        hunger: i64,
        cause_kind: i64,
    ) {
        self.episode = Some(Episode {
            start_year: year,
            dial,
            start_store: store,
            start_deaths: deaths,
            start_hunger: hunger,
        });
        self.pending.push(PendingCheck {
            due_year: year + 1,
            dial,
            cause_year: year,
            cause_kind,
        });
        self.pending.push(PendingCheck {
            due_year: year + 5,
            dial,
            cause_year: year,
            cause_kind,
        });
        // Keep the bank bounded: the oldest comparisons go first.
        if self.pending.len() > MAX_PENDING {
            self.pending.drain(..self.pending.len() - MAX_PENDING);
        }
    }

    /// Drop the comparisons that are due in `year`, returning them.
    pub fn take_due(&mut self, year: i64) -> Vec<PendingCheck> {
        let mut due = Vec::new();
        let mut keep = Vec::with_capacity(self.pending.len());
        for c in self.pending.drain(..) {
            if c.due_year <= year {
                due.push(c);
            } else {
                keep.push(c);
            }
        }
        self.pending = keep;
        due
    }
}
