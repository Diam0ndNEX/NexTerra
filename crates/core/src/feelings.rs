//! Feelings: hunger, fear, anger, hope, loyalty. Every feeling runs from 0 to
//! 1000 and moves a quarter of the way to its target every 4 weeks. Targets
//! come from facts: food stores, deaths, hunger compared with neighbours, and
//! whether the leader helped.

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Feelings {
    pub hunger: i64,
    pub fear: i64,
    pub anger: i64,
    pub hope: i64,
    pub loyalty: i64,
}

impl Feelings {
    pub fn clamp(&mut self) {
        self.hunger = self.hunger.clamp(0, 1000);
        self.fear = self.fear.clamp(0, 1000);
        self.anger = self.anger.clamp(0, 1000);
        self.hope = self.hope.clamp(0, 1000);
        self.loyalty = self.loyalty.clamp(0, 1000);
    }

    /// Move every feeling a quarter of the way to its target.
    pub fn move_toward(&mut self, target: &Feelings) {
        self.hunger += (target.hunger - self.hunger) / 4;
        self.fear += (target.fear - self.fear) / 4;
        self.anger += (target.anger - self.anger) / 4;
        self.hope += (target.hope - self.hope) / 4;
        self.loyalty += (target.loyalty - self.loyalty) / 4;
        self.clamp();
    }
}
