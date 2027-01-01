//! The world: land, wild food, one band per region, and a weekly step.
//! Every good has a ledger entry, so nothing appears or vanishes unseen.

use crate::land::{generate, Region, REGIONS};
use crate::people::Band;
use crate::rng::draw;
use crate::weather::{local_wetness, next_wetness, season};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Ledger {
    pub start_people: i64,
    pub births: i64,
    pub deaths: i64,
    pub start_food: i64,
    pub gathered: i64,
    pub eaten: i64,
    pub spoiled: i64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct World {
    pub seed: u64,
    pub tick: u64,
    pub wetness: i64,
    pub land: Vec<Region>,
    pub wild: Vec<i64>,
    pub bands: Vec<Band>,
    pub ledger: Ledger,
}

/// The fullest wild food a region can hold.
fn fullest(r: &Region) -> i64 {
    r.capacity * 10 * 12
}

impl World {
    pub fn new(seed: u64) -> World {
        let land = generate(seed);
        let wild = land.iter().map(|r| fullest(r)).collect();
        let mut bands = vec![Band::default(); REGIONS];

        // Home: largest own + neighbour capacity, ties to the lower number.
        let score = |i: usize| -> i64 {
            land[i].capacity + land[i].neighbors.iter().map(|&j| land[j].capacity).sum::<i64>()
        };
        let mut home = 0usize;
        for i in 1..REGIONS {
            if score(i) > score(home) {
                home = i;
            }
        }
        // Up to 3 neighbours with capacity above 0, largest first, ties lower first.
        let mut nb: Vec<usize> = land[home].neighbors.iter().copied()
            .filter(|&j| land[j].capacity > 0)
            .collect();
        nb.sort_by(|&a, &b| land[b].capacity.cmp(&land[a].capacity).then(a.cmp(&b)));
        nb.truncate(3);

        let start_band = Band { children: 45, adults: 65, old: 15, store: 5000, hunger: 0 };
        let mut homes = vec![home];
        homes.extend(nb);
        for &i in &homes {
            bands[i] = start_band;
        }

        let mut ledger = Ledger::default();
        ledger.start_people = bands.iter().map(|b| b.people()).sum();
        ledger.start_food = bands.iter().map(|b| b.store).sum();
        World { seed, tick: 0, wetness: 1000, land, wild, bands, ledger }
    }

    pub fn people(&self) -> i64 {
        self.bands.iter().map(|b| b.people()).sum()
    }

    pub fn food(&self) -> i64 {
        self.bands.iter().map(|b| b.store).sum()
    }

    pub fn year(&self) -> u64 {
        self.tick / 52
    }

    /// True only when both ledgers add up.
    pub fn balanced(&self) -> bool {
        self.people() == self.ledger.start_people + self.ledger.births - self.ledger.deaths
            && self.food()
                == self.ledger.start_food + self.ledger.gathered - self.ledger.eaten - self.ledger.spoiled
    }

    /// Wild food growing in region i this week.
    pub fn yield_now(&self, i: usize) -> i64 {
        let mut y = self.land[i].capacity * 10;
        y = y * season(self.tick) / 1000;
        y = y * self.wetness / 1000;
        y = y * local_wetness(self.seed, self.year(), i) / 1000;
        y
    }

    /// One week of the world.
    pub fn step(&mut self) {
        if self.tick % 52 == 0 {
            self.wetness = next_wetness(self.wetness, self.seed, self.year());
        }
        for i in 0..REGIONS {
            // a. wild food grows, up to the fullest possible amount.
            let grown = self.wild[i] + self.yield_now(i);
            self.wild[i] = grown.min(fullest(&self.land[i]));
            // b. nobody lives here.
            if self.bands[i].people() == 0 {
                continue;
            }
            // c. how much the band wants to gather.
            let want = (self.bands[i].need() * 9 - self.bands[i].store).max(0);
            // d. gather what is possible.
            let got = want.min(self.bands[i].adults * 24).min(self.wild[i]);
            self.wild[i] -= got;
            self.bands[i].store += got;
            self.ledger.gathered += got;
            // e. eat.
            self.ledger.eaten += self.bands[i].eat();
            // f. spoilage.
            let bad = self.bands[i].store * 15 / 1000;
            self.bands[i].store -= bad;
            self.ledger.spoiled += bad;
            // g. births, deaths, ageing.
            let c = self.bands[i].grow(self.seed, self.tick, i);
            self.ledger.births += c.births;
            self.ledger.deaths += c.deaths;
            // h. the band died out.
            if self.bands[i].people() == 0 {
                self.ledger.spoiled += self.bands[i].store;
                self.bands[i] = Band::default();
            }
        }
        if self.tick % 4 == 3 {
            self.migrate();
        }
        self.tick += 1;
    }

    /// Every fourth week the crowding pushes bands to move.
    /// Decisions read a copy; moves change the real bands.
    fn migrate(&mut self) {
        let before = self.bands.clone();
        let crowd_of = |b: &Band, i: usize| -> i64 {
            let cap = self.land[i].capacity.max(1);
            (b.people() + 25) * 1000 / cap
        };
        for i in 0..REGIONS {
            let p = before[i].people();
            if p == 0 {
                continue;
            }
            // a. the neighbour with the least crowding and food to give.
            let mut target: Option<usize> = None;
            let mut best_crowd = i64::MAX;
            for &j in &self.land[i].neighbors {
                if self.land[j].capacity <= 0 {
                    continue;
                }
                let c = crowd_of(&before[j], j);
                if c < best_crowd || (c == best_crowd && Some(j) < target) {
                    best_crowd = c;
                    target = Some(j);
                }
            }
            let j = match target {
                Some(j) => j,
                None => continue,
            };
            // b/c/d. is there a reason to go?
            let lonely = p < 25;
            let cap_i = self.land[i].capacity.max(1);
            let push = before[i].hunger > 100 || p * 1000 / cap_i > 700;
            if !lonely && !(push && best_crowd < crowd_of(&before[i], i) * 8 / 10) {
                continue;
            }
            // e. not lonely bands only move sometimes.
            if !lonely && draw(self.seed, 20, self.tick, i as u64) % 4 != 0 {
                continue;
            }
            // f. the movers.
            let share = if lonely { 1 } else { 4 };
            let src = self.bands[i];
            let movers = Band {
                children: src.children / share,
                adults: src.adults / share,
                old: src.old / share,
                store: src.store / share,
                hunger: src.hunger,
            };
            // g. take them out of band i.
            self.bands[i].children -= movers.children;
            self.bands[i].adults -= movers.adults;
            self.bands[i].old -= movers.old;
            self.bands[i].store -= movers.store;
            if self.bands[i].people() == 0 {
                self.bands[i] = Band::default();
            }
            // h. blend hunger by people, then add them to band j.
            let np = self.bands[j].people() + movers.people();
            if np > 0 {
                let blended = (self.bands[j].hunger * self.bands[j].people()
                    + movers.hunger * movers.people())
                    / np;
                self.bands[j].hunger = blended;
            }
            self.bands[j].children += movers.children;
            self.bands[j].adults += movers.adults;
            self.bands[j].old += movers.old;
            self.bands[j].store += movers.store;
        }
    }

    /// A fingerprint of the whole world.
    pub fn hash(&self) -> u64 {
        let mut h = draw(self.seed, self.tick, self.wetness as u64, 0);
        for i in 0..REGIONS {
            let b = &self.bands[i];
            for v in [self.wild[i], b.children, b.adults, b.old, b.store, b.hunger] {
                h = draw(h, v as u64, i as u64, 1);
            }
        }
        h
    }
}
