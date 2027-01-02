//! Dials: slow habit knobs that belong to a people, not to a group.
//! All eight run from 0 to 1000. Each has a minimum, a maximum and a top
//! speed: at most `top` points of movement in one year, 10 at most.
//!
//! Nothing in stage 2.3 moves a dial yet; S2.4 actions and S2.6 learning
//! push them through `Dial::push`, which enforces the speed and the range.

/// The most a dial may move in one year, the spec's ceiling.
pub const DIAL_TOP_MAX: i64 = 10;
/// Weeks in a year; the speed budget resets at every year boundary.
pub const WEEKS_PER_YEAR: u64 = 52;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Dial {
    /// Current position, 0 to 1000.
    pub value: i64,
    /// Lowest the dial may go.
    pub min: i64,
    /// Highest the dial may go.
    pub max: i64,
    /// Most points this dial may move in one year, 10 at most.
    pub top: i64,
    /// Points moved so far this year, as an absolute count.
    pub used: i64,
}

impl Dial {
    pub fn new(value: i64, top: i64) -> Dial {
        Dial {
            value,
            min: 0,
            max: 1000,
            top,
            used: 0,
        }
    }

    /// Move by `delta`, clamped to the range and to the speed left this
    /// year. Returns the points actually moved, signed.
    pub fn push(&mut self, delta: i64) -> i64 {
        let room = if self.top > self.used {
            self.top - self.used
        } else {
            0
        };
        let delta = if delta > room {
            room
        } else if delta < -room {
            -room
        } else {
            delta
        };
        let mut value = self.value + delta;
        if value < self.min {
            value = self.min;
        }
        if value > self.max {
            value = self.max;
        }
        let moved = value - self.value;
        self.value = value;
        self.used += if moved < 0 { -moved } else { moved };
        moved
    }

    /// Start of a new year: the speed budget resets.
    pub fn new_year(&mut self) {
        self.used = 0;
    }
}

/// The eight dials of one people, in spec order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Dials {
    pub save_food: Dial,
    pub move_early: Dial,
    pub protest: Dial,
    pub obey: Dial,
    pub trust_leader: Dial,
    pub trust_strangers: Dial,
    pub share_food: Dial,
    pub courage: Dial,
}

impl Dials {
    /// A people with every dial at `start`, full 0..1000 range and the
    /// spec's top speed. Starting values are meant to be tuned.
    pub fn new(start: i64) -> Dials {
        Dials {
            save_food: Dial::new(start, DIAL_TOP_MAX),
            move_early: Dial::new(start, DIAL_TOP_MAX),
            protest: Dial::new(start, DIAL_TOP_MAX),
            obey: Dial::new(start, DIAL_TOP_MAX),
            trust_leader: Dial::new(start, DIAL_TOP_MAX),
            trust_strangers: Dial::new(start, DIAL_TOP_MAX),
            share_food: Dial::new(start, DIAL_TOP_MAX),
            courage: Dial::new(start, DIAL_TOP_MAX),
        }
    }

    /// The eight values, in spec order.
    pub fn values(&self) -> [i64; 8] {
        [
            self.save_food.value,
            self.move_early.value,
            self.protest.value,
            self.obey.value,
            self.trust_leader.value,
            self.trust_strangers.value,
            self.share_food.value,
            self.courage.value,
        ]
    }

    /// The eight speed budgets used so far, in spec order.
    pub fn used(&self) -> [i64; 8] {
        [
            self.save_food.used,
            self.move_early.used,
            self.protest.used,
            self.obey.used,
            self.trust_leader.used,
            self.trust_strangers.used,
            self.share_food.used,
            self.courage.used,
        ]
    }

    /// Start of a new year: every speed budget resets.
    pub fn new_year(&mut self) {
        self.save_food.new_year();
        self.move_early.new_year();
        self.protest.new_year();
        self.obey.new_year();
        self.trust_leader.new_year();
        self.trust_strangers.new_year();
        self.share_food.new_year();
        self.courage.new_year();
    }

    /// The dial at `index` in spec order (0 save_food .. 7 courage).
    pub fn dial_mut(&mut self, index: usize) -> &mut Dial {
        match index {
            1 => &mut self.move_early,
            2 => &mut self.protest,
            3 => &mut self.obey,
            4 => &mut self.trust_leader,
            5 => &mut self.trust_strangers,
            6 => &mut self.share_food,
            7 => &mut self.courage,
            _ => &mut self.save_food,
        }
    }
}
