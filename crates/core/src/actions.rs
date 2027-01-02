//! Actions: simple rules turn feelings and dials into work, save, move,
//! share, protest or follow. Every action records the strongest reason
//! behind it, so "why?" has a true answer (S2.8 builds the event log on
//! top of these reasons).

/// What a group does until the next decision, every fourth week.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// The default: keep harvesting and eating as usual.
    Work,
    /// Eat half of the usual amount and keep more in the store.
    Save,
    /// Move to a better neighbour even without crowding.
    Move,
    /// Move a twentieth of the store to the poorest group nearby.
    Share,
    /// Refuse to work: the harvest halves until the anger passes.
    Protest,
    /// Do what the biggest group of the people does.
    Follow,
}

impl Action {
    pub fn code(&self) -> i64 {
        match self {
            Action::Work => 0,
            Action::Save => 1,
            Action::Move => 2,
            Action::Share => 3,
            Action::Protest => 4,
            Action::Follow => 5,
        }
    }

    pub fn from_code(code: i64) -> Option<Action> {
        match code {
            0 => Some(Action::Work),
            1 => Some(Action::Save),
            2 => Some(Action::Move),
            3 => Some(Action::Share),
            4 => Some(Action::Protest),
            5 => Some(Action::Follow),
            _ => None,
        }
    }
}

/// What fired an action. The value is the feeling or dial behind it, or
/// for Follow, the region of the group that was followed.
pub const REASON_NONE: i64 = 0;
pub const REASON_ANGER: i64 = 1;
pub const REASON_MOVE_EARLY: i64 = 2;
pub const REASON_SHARE_FOOD: i64 = 3;
pub const REASON_SAVE_FOOD: i64 = 4;
pub const REASON_FOLLOW: i64 = 5;
pub const REASON_LEADER: i64 = 6;

/// A group's chosen action and the strongest reason behind it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Choice {
    pub action: Action,
    pub reason: i64,
    pub reason_value: i64,
}

impl Choice {
    pub fn new(action: Action, reason: i64, reason_value: i64) -> Choice {
        Choice {
            action,
            reason,
            reason_value,
        }
    }

    /// The default: work, with no special reason.
    pub fn work() -> Choice {
        Choice {
            action: Action::Work,
            reason: REASON_NONE,
            reason_value: 0,
        }
    }
}

impl Default for Choice {
    fn default() -> Choice {
        Choice::work()
    }
}
