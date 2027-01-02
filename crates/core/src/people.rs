//! People: bands of children, adults and old people, with food stores.

use crate::rng::{chance_count, draw};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Band {
    pub children: i64,
    pub adults: i64,
    pub old: i64,
    pub store: i64,
    pub hunger: i64,
    /// S3.10: this band carries the plague this year. The survivors
    /// of a plague year make their people resistant for good.
    pub infected: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Change {
    pub births: i64,
    pub deaths: i64,
}

impl Band {
    pub fn people(&self) -> i64 {
        self.children + self.adults + self.old
    }

    pub fn need(&self) -> i64 {
        self.children * 6 + self.adults * 10 + self.old * 8
    }

    /// Eat from the store; hunger moves 3/4 toward the shortfall.
    pub fn eat(&mut self) -> i64 {
        self.eat_part(1, 1)
    }

    /// Eat from the store, but with the need scaled by num/den: a group
    /// that chose to save eats less and keeps more.
    pub fn eat_part(&mut self, num: i64, den: i64) -> i64 {
        let need = self.need() * num / den;
        let eaten = need.min(self.store);
        self.store -= eaten;
        let short = if need == 0 {
            0
        } else {
            (need - eaten) * 1000 / need
        };
        self.hunger = (self.hunger * 3 + short) / 4;
        eaten
    }

    /// One year of births, deaths and age changes.
    pub fn grow(&mut self, seed: u64, tick: u64, region: usize) -> Change {
        let r = |stream: u64| draw(seed, stream, tick, region as u64);
        let h = self.hunger;
        let births = chance_count(self.adults, 1500 * (1000 - h) / 1000, r(10));
        let dead_children = chance_count(self.children, 850 + h * 25, r(11));
        let dead_adults = chance_count(self.adults, 250 + h * 10, r(12));
        let dead_old = chance_count(self.old, 1500 + h * 30, r(13));
        self.children -= dead_children;
        self.adults -= dead_adults;
        self.old -= dead_old;
        let up = chance_count(self.children, 1282, r(14));
        let aged = chance_count(self.adults, 549, r(15));
        self.children += births - up;
        self.adults += up - aged;
        self.old += aged;
        Change {
            births,
            deaths: dead_children + dead_adults + dead_old,
        }
    }
}
