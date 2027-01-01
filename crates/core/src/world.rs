//! The world: land, wild food, groups, and a weekly step.
//! Stage 2: one band per region is replaced by groups (people, work, region).
//! Every good has a ledger entry, so nothing appears or vanishes unseen.

use crate::feelings::Feelings;
use crate::group::{merge_small, Group, Work};
use crate::land::{generate, Kind, Region, REGIONS};
use crate::people::Band;
use crate::rng::draw;
use crate::weather::{local_wetness, next_wetness, season};

/// At most this many groups may exist.
pub const MAX_GROUPS: usize = 5000;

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
    pub groups: Vec<Group>,
    pub ledger: Ledger,
}

/// The fullest wild food a region can hold.
fn fullest(r: &Region) -> i64 {
    r.capacity * 10 * 12
}

impl World {
    pub fn new(seed: u64) -> World {
        let land = generate(seed);
        let wild = land.iter().map(fullest).collect();
        let mut groups: Vec<Group> = Vec::new();

        // Home: largest own + neighbour capacity, ties to the lower number.
        let score = |i: usize| -> i64 {
            land[i].capacity
                + land[i].neighbors.iter().map(|&j| land[j].capacity).sum::<i64>()
        };
        let mut home = 0usize;
        for i in 1..REGIONS {
            if score(i) > score(home) {
                home = i;
            }
        }
        // Up to 3 neighbours with capacity above 0, largest first, ties lower first.
        let mut nb: Vec<usize> = land[home]
            .neighbors
            .iter()
            .copied()
            .filter(|&j| land[j].capacity > 0)
            .collect();
        nb.sort_by(|&a, &b| land[b].capacity.cmp(&land[a].capacity).then(a.cmp(&b)));
        nb.truncate(3);

        let mut homes = vec![home];
        homes.extend(nb);
        for i in homes {
            let work = if land[i].kind == Kind::Forest {
                Work::Hunter
            } else {
                Work::Gatherer
            };
            groups.push(Group {
                region: i,
                people_id: 0,
                work,
                band: Band { children: 45, adults: 65, old: 15, store: 5000, hunger: 0 },
                feelings: Feelings::default(),
                recent_deaths: 0,
            });
        }
        groups.sort();

        let mut ledger = Ledger::default();
        ledger.start_people = groups.iter().map(|g| g.band.people()).sum();
        ledger.start_food = groups.iter().map(|g| g.band.store).sum();
        World { seed, tick: 0, wetness: 1000, land, wild, groups, ledger }
    }

    pub fn people(&self) -> i64 {
        self.groups.iter().map(|g| g.band.people()).sum()
    }

    pub fn food(&self) -> i64 {
        self.groups.iter().map(|g| g.band.store).sum()
    }

    /// Regions where people live.
    pub fn homes(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self
            .groups
            .iter()
            .filter(|g| g.band.people() > 0)
            .map(|g| g.region)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn year(&self) -> u64 {
        self.tick / 52
    }

    /// True only when both ledgers add up.
    pub fn balanced(&self) -> bool {
        self.people() == self.ledger.start_people + self.ledger.births - self.ledger.deaths
            && self.food()
                == self.ledger.start_food
                    + self.ledger.gathered
                    - self.ledger.eaten
                    - self.ledger.spoiled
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
        // a. wild food grows in every region.
        for i in 0..REGIONS {
            let grown = self.wild[i] + self.yield_now(i);
            self.wild[i] = grown.min(fullest(&self.land[i]));
        }
        // b. every group works, eats, spoils and grows. Groups are sorted by
        //    region, so wild food is gathered in region order.
        let mut dead: Vec<usize> = Vec::new();
        for gi in 0..self.groups.len() {
            let i = self.groups[gi].region;
            let want = (self.groups[gi].band.need() * 9 - self.groups[gi].band.store).max(0);
            let cap = self.groups[gi].work.harvest_cap(self.groups[gi].band.adults, season(self.tick));
            let got = want.min(cap).min(self.wild[i]);
            self.wild[i] -= got;
            self.groups[gi].band.store += got;
            self.ledger.gathered += got;
            self.ledger.eaten += self.groups[gi].band.eat();
            let bad = self.groups[gi].band.store * 15 / 1000;
            self.groups[gi].band.store -= bad;
            self.ledger.spoiled += bad;
            let c = self.groups[gi].band.grow(self.seed, self.tick, i);
            self.ledger.births += c.births;
            self.ledger.deaths += c.deaths;
            self.groups[gi].recent_deaths += c.deaths;
            if self.groups[gi].band.people() == 0 {
                dead.push(gi);
            }
        }
        // c. groups that died out leave, their last food rots.
        for &gi in dead.iter().rev() {
            self.ledger.spoiled += self.groups[gi].band.store;
            self.groups.remove(gi);
        }
        // d. every fourth week feelings move a quarter of the way to their
        //    targets, crowding pushes groups to move, then small groups merge.
        if self.tick % 4 == 0 {
            self.feelings_step();
        }
        if self.tick % 4 == 3 {
            self.migrate();
            merge_small(&mut self.groups);
        }
        self.tick += 1;
    }

    /// Every fourth week: each feeling moves a quarter of the way to its
    /// target. Targets come from facts: stores, deaths, hunger compared with
    /// neighbours, and whether the leader helped.
    pub fn feelings_step(&mut self) {
        for gi in 0..self.groups.len() {
            let g = &self.groups[gi];
            let b = &g.band;
            let need = b.need();
            // hunger compared with neighbours: are they better fed?
            let mut neighbour_hunger = b.hunger;
            let mut n = 0;
            for &j in &self.land[g.region].neighbors {
                for g2 in self.groups.iter() {
                    if g2.region == j && g2.band.people() > 0 {
                        neighbour_hunger += g2.band.hunger;
                        n += 1;
                    }
                }
            }
            if n > 0 {
                neighbour_hunger /= n;
            }
            // hope: full stores raise it, empty ones lower it.
            let hope_target = if need > 0 && b.store >= need * 9 {
                800
            } else if need > 0 && b.store >= need {
                500
            } else {
                150
            };
            // fear: recent deaths and hungry mouths.
            let fear_target = (g.recent_deaths * 200 + (b.hunger * 3) / 10).min(1000);
            // anger: hunger compared with neighbours.
            let anger_target = if neighbour_hunger < b.hunger {
                ((b.hunger - neighbour_hunger) * 2).min(1000)
            } else {
                0
            };
            // loyalty: starts at the people's trust, the leader helps later.
            let loyalty_target = 500;
            let target = Feelings {
                hunger: b.hunger,
                fear: fear_target,
                anger: anger_target,
                hope: hope_target,
                loyalty: loyalty_target,
            };
            self.groups[gi].feelings.move_toward(&target);
            self.groups[gi].recent_deaths = 0;
        }
    }

    /// Every fourth week the crowding pushes groups to move.
    /// Decisions read a copy; moves change the real groups.
    fn migrate(&mut self) {
        let before = self.groups.clone();
        let region_people = |r: usize| -> i64 {
            before.iter().filter(|g| g.region == r).map(|g| g.band.people()).sum()
        };
        let crowd_of = |r: usize| -> i64 {
            let cap = self.land[r].capacity.max(1);
            (region_people(r) + 25) * 1000 / cap
        };
        for gi in 0..before.len() {
            let p = before[gi].band.people();
            if p == 0 {
                continue;
            }
            let i = before[gi].region;
            // a. the neighbour region with the least crowding and food to give.
            let mut target: Option<usize> = None;
            let mut best_crowd = i64::MAX;
            for &j in &self.land[i].neighbors {
                if self.land[j].capacity <= 0 {
                    continue;
                }
                let c = crowd_of(j);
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
            let push = before[gi].band.hunger > 100 || region_people(i) * 1000 / cap_i > 700;
            if !lonely && !(push && best_crowd < crowd_of(i) * 8 / 10) {
                continue;
            }
            // e. not lonely groups only move sometimes.
            if !lonely && draw(self.seed, 20, self.tick, i as u64) % 4 != 0 {
                continue;
            }
            // f. the movers, taken from the real group as it is now.
            let share = if lonely { 1 } else { 4 };
            let src_work = self.groups[gi].work;
            let src_people = self.groups[gi].people_id;
            let movers = Band {
                children: self.groups[gi].band.children / share,
                adults: self.groups[gi].band.adults / share,
                old: self.groups[gi].band.old / share,
                store: self.groups[gi].band.store / share,
                hunger: self.groups[gi].band.hunger,
            };
            // g. take them out of the real group.
            self.groups[gi].band.children -= movers.children;
            self.groups[gi].band.adults -= movers.adults;
            self.groups[gi].band.old -= movers.old;
            self.groups[gi].band.store -= movers.store;
            // h. put them into region j: into a group of the same work if one
            //    exists, else a new group of the same work.
            let dst = self.groups.iter().position(|g| {
                g.region == j && g.work == src_work && g.people_id == src_people
            });
            match dst {
                Some(k) => {
                    let np = self.groups[k].band.people() + movers.people();
                    if np > 0 {
                        self.groups[k].band.hunger = (self.groups[k].band.hunger
                            * self.groups[k].band.people()
                            + movers.hunger * movers.people())
                            / np;
                    }
                    self.groups[k].band.children += movers.children;
                    self.groups[k].band.adults += movers.adults;
                    self.groups[k].band.old += movers.old;
                    self.groups[k].band.store += movers.store;
                }
                None => {
                    if self.groups.len() < MAX_GROUPS {
                        self.groups.push(Group {
                            region: j,
                            people_id: src_people,
                            work: src_work,
                            band: movers,
                            feelings: self.groups[gi].feelings,
                            recent_deaths: self.groups[gi].recent_deaths,
                        });
                    }
                }
            }
        }
        // keep the array sorted again; indices above stayed valid because
        // nothing reordered the array inside the loop.
        self.groups.sort();
        // groups that emptied out leave.
        let mut empty: Vec<usize> = Vec::new();
        for gi in 0..self.groups.len() {
            if self.groups[gi].band.people() == 0 {
                empty.push(gi);
            }
        }
        for &gi in empty.iter().rev() {
            self.ledger.spoiled += self.groups[gi].band.store;
            self.groups.remove(gi);
        }
    }

    /// A fingerprint of the whole world.
    pub fn hash(&self) -> u64 {
        let mut h = draw(self.seed, self.tick, self.wetness as u64, 0);
        for i in 0..REGIONS {
            h = draw(h, self.wild[i] as u64, i as u64, 1);
        }
        for (gi, g) in self.groups.iter().enumerate() {
            let b = &g.band;
            let f = &g.feelings;
            let vals = [
                g.region as i64,
                g.people_id as i64,
                g.work.code(),
                b.children,
                b.adults,
                b.old,
                b.store,
                b.hunger,
                f.hunger,
                f.fear,
                f.anger,
                f.hope,
                f.loyalty,
                g.recent_deaths,
            ];
            for v in vals {
                h = draw(h, v as u64, gi as u64, 2);
            }
        }
        h
    }
}