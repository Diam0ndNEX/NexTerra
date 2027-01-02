//! The world: land, wild food, groups, and a weekly step.
//! Stage 2: one band per region is replaced by groups (people, work, region).
//! Every good has a ledger entry, so nothing appears or vanishes unseen.

use crate::actions::{
    Action, Choice, REASON_ANGER, REASON_FOLLOW, REASON_LEADER, REASON_MOVE_EARLY,
    REASON_SAVE_FOOD, REASON_SHARE_FOOD,
};
use crate::beliefs;
use crate::dials::Dials;
use crate::events;
use crate::events::{
    EventLog, EV_BREAKAWAY, EV_CONQUEST, EV_DEATH_SPIKE, EV_DISCOVERY, EV_FAMINE, EV_GROUP_DEATH,
    EV_LEADER_FALL, EV_LEADER_RISE, EV_MERGE, EV_MIGRATION, EV_MOVE, EV_PEOPLE_JOIN,
    EV_PEOPLE_SPLIT, EV_PLAGUE, EV_PROTEST, EV_REPORT, EV_UNION, EV_WAR, SQUASH_PERIOD_YEARS,
};
use crate::feelings::Feelings;
use crate::god;
use crate::goods;
use crate::group::{merge_small, Group, Work};
use crate::persons;
use crate::knowledge;
use crate::land::{generate, Kind, Region, REGIONS, WIDTH};
use crate::leaders::{
    obedience, shift_trait, Leader, ORDER_MOVE, ORDER_PERIOD, ORDER_PUNISH, ORDER_SHARE,
    SUPPORT_RISE, TRAIT_CAUTIOUS, TRAIT_RUTHLESS,
};
use crate::learning::{dial_for, score, Learning, LearningMove, PendingCheck, LEARN_STEP};
use crate::memory::{
    Memories, Memory, MEM_DEATHS, MEM_MOVE, MEM_PLAGUE, MEM_PROTEST, MEM_STARVATION, MEM_WAR,
};
use crate::myths;
use crate::names::tribe_name;
use crate::people::Band;
use crate::rng::{chance_count, draw};
use crate::routes;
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
    /// One ledger entry set per good, indexed by goods::GOODS. Food (0)
    /// keeps the food ledger above; the region goods count what the
    /// land began with, what has been extracted, and what spent.
    pub good_start: [i64; goods::N],
    pub good_produced: [i64; goods::N],
    pub good_consumed: [i64; goods::N],
}

/// S3.8: a country is land under one leader: one people's leader rules
/// every region it holds, and several peoples can live inside it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Country {
    /// The capital region of the country.
    pub capital: usize,
    /// The people whose leader rules.
    pub leader_people: usize,
    /// S7.1: the year the country was founded; a city's age follows.
    pub founded: i64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct World {
    pub seed: u64,
    pub tick: u64,
    pub wetness: i64,
    pub land: Vec<Region>,
    pub wild: Vec<i64>,
    /// The cheapest path between every pair of regions, flat:
    /// `routes[a * REGIONS + b]`, -1 when unreachable. Derived state:
    /// built from the land, never saved, rebuilt after a load.
    pub routes: Vec<i64>,
    /// Set when something changes the travel costs; the yearly step
    /// then rebuilds the matrix at most once.
    pub routes_dirty: bool,
    /// One boat flag per people, indexed by people_id. A people has
    /// boats when it has made the boats discovery (knowledge::BOATS).
    /// Saved and hashed like any other state.
    pub boats: Vec<bool>,
    /// One skill per discovery per people, 0 to 1000. Saved and hashed.
    pub skills: Vec<[i16; knowledge::N]>,
    /// One made flag per discovery per people. Saved and hashed.
    pub made: Vec<[bool; knowledge::N]>,
    /// The size of every land mass, by region, derived from the land
    /// at creation. Not saved: the land never changes.
    pub land_mass: Vec<usize>,
    /// Static home contact: bit u set in home_contact[t] means the
    /// homes of peoples t and u are neighbouring regions. Derived,
    /// not saved. The bitmask is wide for the sixty-four peoples a
    /// world may split into.
    pub home_contact: Vec<u64>,
    /// Which regions are coasts: land touching water. Derived from
    /// the land at creation, never recomputed. Not saved.
    pub coastal: Vec<bool>,
    /// One bitmask per discovery: the earlier discoveries it needs.
    /// Derived from the table at creation. Not saved.
    pub prereq_mask: Vec<u64>,
    /// The discovery table, parsed from the file at creation. The same
    /// for every world; not saved, not hashed.
    pub discoveries: Vec<knowledge::Discovery>,
    /// The fixed deposit of every region, six goods each. Derived at
    /// creation from the land, then spent, so it is saved and hashed.
    pub deposits: Vec<[i64; goods::N]>,
    /// What every region holds of every good, extracted from its
    /// deposits and spent from. Saved and hashed.
    pub stocks: Vec<[i64; goods::N]>,
    /// Soil wear per region, 0 to 1000: a region under farmers wears
    /// out, a fallow region recovers. Saved and hashed.
    pub wear: Vec<i64>,
    /// A forest region that farmers cleared: it counts as grass for
    /// farming and for travel. Saved and hashed.
    pub cleared: Vec<bool>,
    /// Which regions a Farmer group works, derived weekly from the
    /// groups. Not saved.
    pub farmed: Vec<bool>,
    /// The farming multiplier of every region, 5 to 20: what the
    /// peoples farming it raised its land with. Derived weekly.
    /// Not saved.
    pub farm_mult: Vec<i64>,
    pub groups: Vec<Group>,
    /// One set of dials per people, indexed by people_id.
    pub dials: Vec<Dials>,
    /// One leader slot per people, indexed by people_id, beside the
    /// dials. Empty until a group's support passes 600.
    pub leaders: Vec<Option<Leader>>,
    /// The generated name of every people, indexed by people_id.
    pub names: Vec<String>,
    /// Every dial move learning has produced, with its cause.
    pub moves: Vec<LearningMove>,
    /// The event log: what happened, when, where, and why.
    pub events: EventLog,
    /// The newest famine and death-spike id per region, with its year.
    /// Derived state that makes cause lookups O(1): a loaded file
    /// rebuilds it from the log, and a squash can never strand one
    /// inside a lookup window (squash only touches events older than
    /// 200 years; windows are 10 years at most).
    famine_cache: Vec<(i64, i64)>,
    spike_cache: Vec<(i64, i64)>,
    /// S3.7: the year each people stops fighting after a war, and the
    /// debt its wars piled up. Saved and hashed.
    pub war_cooldown: Vec<i64>,
    pub war_debt: Vec<i64>,
    /// S3.8: the countries, and which country holds each region
    /// (-1 when no country holds it). Saved and hashed.
    pub countries: Vec<Country>,
    pub country_of: Vec<i64>,
    /// S3.10: one flag per people: this people survived a plague and
    /// is resistant for good. Saved and hashed.
    pub plague_resistant: Vec<bool>,
    pub ledger: Ledger,
    /// S5.1: god actions, sorted by week. Saved and hashed.
    pub god_actions: Vec<god::GodAction>,
    /// S5.1: how many god actions have been applied already.
    pub god_done: usize,
    /// S6.1: one belief bank per people, indexed by people_id.
    /// Saved and hashed.
    pub beliefs: Vec<beliefs::BeliefBank>,
    /// S6.2: one religion slot per people, indexed by people_id.
    /// Saved and hashed.
    pub religions: Vec<Option<beliefs::Religion>>,
    /// S6.3: one legend bank per people, indexed by people_id.
    /// Saved and hashed.
    pub myths: Vec<myths::MythBank>,
    /// S6.3: a legend war queued by the yearly beat and fought by the
    /// next war beat. Saved and hashed.
    pub legend_war: Option<(usize, usize)>,
    /// S7.3: the people seen so far and their families. Saved and
    /// hashed; once seen they live on.
    pub people: persons::PeopleBank,
}

/// The fullest wild food a region can hold.
fn fullest(r: &Region) -> i64 {
    r.capacity * 10 * 12
}

impl World {
    /// S3.5: the effective capacity of a region. Farming raises it 5
    /// to 20 times; soil wear cuts the rise back, so a fully worn farm
    /// yields its base capacity again. A region no farmer works has
    /// its base capacity.
    pub fn capacity_eff(&self, i: usize) -> i64 {
        if !self.farmed[i] {
            return self.land[i].capacity;
        }
        let mult = self.farm_mult[i];
        self.land[i].capacity * (1000 + (mult - 1) * (1000 - self.wear[i])) / 1000
    }

    /// S3.5: the fullest wild food a region can hold, farming included.
    pub fn farm_fullest(&self, i: usize) -> i64 {
        self.capacity_eff(i) * 10 * 12
    }

    /// S5.1: apply every god action whose week has come. Actions run
    /// before the normal beats, so seed plus actions give one history.
    pub fn god_step(&mut self) {
        while self.god_done < self.god_actions.len()
            && self.god_actions[self.god_done].week <= self.tick
        {
            let a = self.god_actions[self.god_done];
            self.apply_god(&a);
            self.god_done += 1;
        }
    }

    /// S5.1: one god action, and the event it leaves behind.
    pub fn apply_god(&mut self, a: &god::GodAction) {
        let year = self.year() as i64;
        match a.kind {
            god::GOD_RAIN => {
                // S6.6: the god's power grows with the number of
                // believers; few believers mean a weak rain.
                let power = self.believer_power();
                self.wetness = self.wetness.max(400 + 4 * power);
                let mut fed = 0i64;
                for i in 0..REGIONS {
                    if a.region >= 0 && i as i64 != a.region {
                        continue;
                    }
                    if self.land[i].kind == Kind::Water {
                        continue;
                    }
                    let full = self.farm_fullest(i);
                    self.wild[i] =
                        (self.wild[i] + self.capacity_eff(i) * (2 + power / 500)).min(full);
                    for g in self.groups.iter() {
                        if g.region == i {
                            fed += g.band.adults + g.band.children;
                        }
                    }
                }
                self.events
                    .record(year, a.region, events::EV_GOD_RAIN, fed, -1);
            }
            god::GOD_DROUGHT => {
                // S6.6: few believers mean a weak drought.
                let power = self.believer_power();
                self.wetness = self.wetness.min(100 + (1000 - power) / 10);
                let mut hungry = 0i64;
                for g in self.groups.iter() {
                    if a.region < 0 || g.region as i64 == a.region {
                        hungry += g.band.adults + g.band.children;
                    }
                }
                self.events
                    .record(year, a.region, events::EV_GOD_DROUGHT, hungry, -1);
            }
            god::GOD_PLAGUE => {
                let target = if a.region >= 0 {
                    a.region as usize
                } else {
                    self.crowdedst_region()
                };
                let mut dead = 0i64;
                for g in self.groups.iter_mut() {
                    if g.region != target || g.band.infected {
                        continue;
                    }
                    g.band.infected = true;
                    let lost = (g.band.adults / 4).max(1);
                    g.band.adults -= lost;
                    dead += lost;
                }
                self.events
                    .record(year, target as i64, events::EV_GOD_PLAGUE, dead, -1);
            }
            god::GOD_GENIUS => {
                let p = if a.people >= 0 {
                    a.people as usize
                } else {
                    self.drawn_people(a.kind)
                };
                if p < self.skills.len() {
                    // The first discovery this people has not made yet.
                    let mut k = -1i64;
                    for d in 0..knowledge::N {
                        if !self.made[p][d] {
                            k = d as i64;
                            break;
                        }
                    }
                    if k >= 0 {
                        let d = k as usize;
                        self.skills[p][d] = (self.skills[p][d] as i64 + 150).min(1000) as i16;
                    }
                    let mut pop = 0i64;
                    for g in self.groups.iter() {
                        if g.people_id == p {
                            pop += g.band.adults + g.band.children;
                        }
                    }
                    self.events.record(year, -1, events::EV_GOD_GENIUS, pop, -1);
                }
            }
            god::GOD_PROPHET => {
                let p = if a.people >= 0 {
                    a.people as usize
                } else {
                    self.drawn_people(a.kind)
                };
                if p < self.dials.len() {
                    let d = &mut self.dials[p].trust_leader;
                    d.value = (d.value + 200).clamp(d.min, d.max);
                    for g in self.groups.iter_mut() {
                        if g.people_id == p {
                            g.feelings.hope += 200;
                            g.feelings.fear -= 100;
                            g.feelings.clamp();
                        }
                    }
                    let mut pop = 0i64;
                    for g in self.groups.iter() {
                        if g.people_id == p {
                            pop += g.band.adults + g.band.children;
                        }
                    }
                    self.events
                        .record(year, -1, events::EV_GOD_PROPHET, pop, -1);
                }
            }
            _ => {
                // GOD_SIGN: everyone sees it.
                let mut all = 0i64;
                for g in self.groups.iter_mut() {
                    g.feelings.fear += 150;
                    g.feelings.hope += 100;
                    g.feelings.clamp();
                    all += g.band.adults + g.band.children;
                }
                self.events.record(year, -1, events::EV_GOD_SIGN, all, -1);
            }
        }
    }

    /// S5.1: the most crowded region, for a plague with no target.
    fn crowdedst_region(&self) -> usize {
        let mut pop = vec![0i64; REGIONS];
        for g in &self.groups {
            pop[g.region] += g.band.adults + g.band.children;
        }
        let mut best = 0usize;
        for i in 1..REGIONS {
            if pop[i] > pop[best] {
                best = i;
            }
        }
        best
    }

    /// S5.1: a people picked from the seed, for actions with no target.
    fn drawn_people(&self, kind: i64) -> usize {
        if self.names.is_empty() {
            return 0;
        }
        (draw(self.seed, 63, self.tick, kind as u64) % self.names.len() as u64) as usize
    }

    /// S3.5: a region is farmable when it is bare grass, or a forest
    /// that farmers cleared.
    pub fn farmable(&self, i: usize) -> bool {
        self.land[i].capacity > 0
            && (self.land[i].kind == Kind::Grass
                || (self.land[i].kind == Kind::Forest && self.cleared[i]))
    }

    /// S3.5: derive which regions a Farmer group works (farmed) and
    /// the multiplier those regions gained (farm_mult: five for
    /// planting, five more for each of irrigation, grain_store and
    /// plough that any people farming the region has made, at most
    /// twenty), from the groups and the made flags. Soil wear is not
    /// touched, so a loaded world can rebuild this derived state.
    pub fn farm_derive(&mut self) {
        let n = self.dials.len();
        let mut farmed = vec![false; REGIONS];
        let mut farm_people = vec![0u64; REGIONS];
        for g in &self.groups {
            if g.work == Work::Farmer && g.band.people() > 0 {
                farmed[g.region] = true;
                farm_people[g.region] |= 1u64 << g.people_id;
            }
        }
        // The three farming upgrades, as a three-bit mask per people.
        let mut upgrade = vec![0u64; n];
        for t in 0..n {
            let mut m = 0u64;
            if self.made[t][knowledge::IRRIGATION] {
                m |= 1;
            }
            if self.made[t][knowledge::GRAIN_STORE] {
                m |= 2;
            }
            if self.made[t][knowledge::PLOUGH] {
                m |= 4;
            }
            upgrade[t] = m;
        }
        let mut farm_mult = vec![5i64; REGIONS];
        for i in 0..REGIONS {
            if !farmed[i] {
                continue;
            }
            let mut m = 0u64;
            let mut pm = farm_people[i];
            while pm != 0 {
                let t = pm.trailing_zeros() as usize;
                pm &= pm - 1;
                m |= upgrade[t];
            }
            farm_mult[i] = (5 + 5 * m.count_ones() as i64).min(20);
        }
        self.farmed = farmed;
        self.farm_mult = farm_mult;
    }

    /// S3.5: one weekly farm pass. Derive the farm state, then wear
    /// the soil: one a week under farmers, one a week fallow, clamped
    /// to 0..1000.
    pub fn farm_refresh(&mut self) {
        self.farm_derive();
        // Soil wear: farmed regions wear out, fallow regions recover.
        for i in 0..REGIONS {
            if self.farmed[i] {
                self.wear[i] = (self.wear[i] + 1).min(1000);
            } else if self.wear[i] > 0 {
                self.wear[i] -= 1;
            }
        }
    }

    /// Rebuild the travel cost matrix from the current land, with
    /// cleared forests counting as grass, and the current boat flags.
    pub fn rebuild_routes(&mut self) {
        let any_boats = self.boats.iter().any(|&b| b);
        if self.cleared.iter().any(|&c| c) {
            let mut eff = self.land.clone();
            for i in 0..REGIONS {
                if self.cleared[i] && eff[i].kind == Kind::Forest {
                    eff[i].kind = Kind::Grass;
                }
            }
            self.routes = routes::build(&eff, any_boats);
        } else {
            self.routes = routes::build(&self.land, any_boats);
        }
    }

    /// Wild food growing in region i this week.
    pub fn yield_now(&self, i: usize) -> i64 {
        let mut y = self.capacity_eff(i) * 10;
        y = y * season(self.tick) / 1000;
        y = y * self.wetness / 1000;
        y = y * local_wetness(self.seed, self.year(), i) / 1000;
        y
    }
    pub fn new(seed: u64) -> World {
        let land = generate(seed);
        let wild = land.iter().map(fullest).collect();

        // Thirty tribes, far apart, biggest land masses first. A land
        // mass is a connected set of non-water regions; the candidate
        // order prefers big masses, so "at least 30 regions" holds
        // wherever the land allows. Homes keep a squared grid distance
        // of at least 16 (4 apart); when the land cannot hold 30 that
        // far apart, the distance relaxes to 9, then 4, then 1.
        const TRIBES: usize = 30;
        let mass = Self::land_mass_sizes(&land);
        let mut cand: Vec<usize> = (0..REGIONS).filter(|&i| land[i].capacity > 0).collect();
        cand.sort_by(|&a, &b| {
            mass[b]
                .cmp(&mass[a])
                .then(land[b].capacity.cmp(&land[a].capacity))
                .then(a.cmp(&b))
        });
        let mut homes: Vec<usize> = Vec::new();
        let mut min_d2 = 16i64;
        loop {
            homes.clear();
            for &c in &cand {
                if homes.len() == TRIBES {
                    break;
                }
                let cx = (c % WIDTH) as i64;
                let cy = (c / WIDTH) as i64;
                let far = homes.iter().all(|&h| {
                    let dx = cx - (h % WIDTH) as i64;
                    let dy = cy - (h / WIDTH) as i64;
                    dx * dx + dy * dy >= min_d2
                });
                if far {
                    homes.push(c);
                }
            }
            if homes.len() >= TRIBES || min_d2 == 1 {
                break;
            }
            min_d2 = if min_d2 == 16 {
                9
            } else if min_d2 == 9 {
                4
            } else {
                1
            };
        }
        // People are numbered by home region, so the lowest home is
        // always people 0 and every test that touches dials[0] means
        // the first tribe.
        homes.sort();

        // Every tribe: 150 people in one region, hunters and gatherers
        // each half, its own dials, its own generated name.
        let mut groups: Vec<Group> = Vec::new();
        let mut dials: Vec<Dials> = Vec::with_capacity(homes.len());
        let mut names: Vec<String> = Vec::with_capacity(homes.len());
        for (t, &home) in homes.iter().enumerate() {
            for work in [Work::Hunter, Work::Gatherer] {
                groups.push(Group {
                    region: home,
                    people_id: t,
                    work,
                    band: Band {
                        children: 27,
                        adults: 39,
                        old: 9,
                        store: 2500,
                        hunger: 0,
                        infected: false,
                    },
                    feelings: Feelings::default(),
                    recent_deaths: 0,
                    choice: Choice::default(),
                    memories: Memories::new(),
                    learning: Learning::new(),
                    apart_years: 0,
                    blend_years: 0,
                });
            }
            dials.push(Dials::new(500));
            names.push(tribe_name(seed, t));
        }
        groups.sort();

        let mut ledger = Ledger::default();
        ledger.start_people = groups.iter().map(|g| g.band.people()).sum();
        ledger.start_food = groups.iter().map(|g| g.band.store).sum();
        // Boats start undiscovered: the island rule of S3.2b became
        // the boats discovery (knowledge::BOATS) in S3.4, and island
        // peoples discover it through the knowledge system.
        let boats = vec![false; homes.len()];
        let routes = routes::build(&land, false);
        // Knowledge: the discovery table, one skill set and one made
        // set per people, and the static home-adjacency contact.
        let discoveries = knowledge::table();
        let skills = vec![[0i16; knowledge::N]; homes.len()];
        let made = vec![[false; knowledge::N]; homes.len()];
        let mut home_contact = vec![0u64; homes.len()];
        for t in 0..homes.len() {
            for &k in land[homes[t]].neighbors.iter() {
                if land[k].kind == Kind::Water {
                    continue;
                }
                for (u, &h2) in homes.iter().enumerate() {
                    if u != t && h2 == k {
                        home_contact[t] |= 1u64 << u;
                    }
                }
            }
        }
        // Derived: which regions are coasts, once and for all.
        let coastal: Vec<bool> = (0..REGIONS)
            .map(|i| {
                land[i].kind != Kind::Water
                    && land[i]
                        .neighbors
                        .iter()
                        .any(|&k| land[k].kind == Kind::Water)
            })
            .collect();
        // Derived: one bitmask per discovery of the earlier discoveries
        // it needs, so the weekly pass never walks a prerequisite list.
        let prereq_mask: Vec<u64> = discoveries
            .iter()
            .map(|d| {
                let mut m = 0u64;
                for &p in &d.prereqs {
                    m |= 1u64 << p;
                }
                m
            })
            .collect();
        // Goods: every region's fixed deposit by its kind, stocks empty.
        let mut deposits: Vec<[i64; goods::N]> = Vec::with_capacity(REGIONS);
        for r in land.iter() {
            let coastal =
                r.kind != Kind::Water && r.neighbors.iter().any(|&k| land[k].kind == Kind::Water);
            deposits.push(goods::deposit_of(r.kind, coastal));
        }
        let stocks = vec![[0i64; goods::N]; REGIONS];
        let mut good_start = [0i64; goods::N];
        for d in deposits.iter() {
            for g in 0..goods::N {
                good_start[g] += d[g];
            }
        }
        ledger.good_start = good_start;
        World {
            seed,
            tick: 0,
            wetness: 1000,
            land,
            wild,
            routes,
            routes_dirty: false,
            boats,
            skills,
            made,
            land_mass: mass,
            home_contact,
            coastal,
            prereq_mask,
            discoveries,
            deposits,
            stocks,
            wear: vec![0; REGIONS],
            cleared: vec![false; REGIONS],
            farmed: vec![false; REGIONS],
            farm_mult: vec![5; REGIONS],
            groups,
            dials,
            leaders: vec![None; homes.len()],
            names,
            moves: Vec::new(),
            events: EventLog::new(),
            famine_cache: vec![(-1, i64::MIN); REGIONS],
            spike_cache: vec![-1; REGIONS].iter().map(|_| (-1, i64::MIN)).collect(),
            war_cooldown: vec![0; homes.len()],
            war_debt: vec![0; homes.len()],
            countries: Vec::new(),
            country_of: vec![-1; REGIONS],
            plague_resistant: vec![false; homes.len()],
            ledger,
            god_actions: Vec::new(),
            god_done: 0,
            beliefs: (0..homes.len())
                .map(|_| beliefs::BeliefBank::new())
                .collect(),
            religions: vec![None; homes.len()],
            myths: (0..homes.len()).map(|_| myths::MythBank::new()).collect(),
            legend_war: None,
            people: persons::PeopleBank::new(),
        }
    }

    /// The size of the land mass (connected non-water component) each
    /// region belongs to. Water has capacity 0.
    fn land_mass_sizes(land: &[Region]) -> Vec<usize> {
        let mut size = vec![0usize; REGIONS];
        let mut stack: Vec<usize> = Vec::new();
        for start in 0..REGIONS {
            if land[start].capacity == 0 || size[start] > 0 {
                continue;
            }
            let mut comp: Vec<usize> = Vec::new();
            stack.push(start);
            size[start] = usize::MAX; // visited marker
            while let Some(i) = stack.pop() {
                comp.push(i);
                for &j in &land[i].neighbors {
                    if land[j].capacity > 0 && size[j] == 0 {
                        size[j] = usize::MAX;
                        stack.push(j);
                    }
                }
            }
            for &i in &comp {
                size[i] = comp.len();
            }
        }
        size
    }

    /// Rebuild the cause caches from the event log. A loaded file has
    /// no caches; the log is the truth. The log is sorted by year, so
    /// the last write per region wins, and totals (place -1) are
    /// skipped: a region lookup never matches one.
    pub fn rebuild_event_caches(&mut self) {
        for c in self.famine_cache.iter_mut() {
            *c = (-1, i64::MIN);
        }
        for c in self.spike_cache.iter_mut() {
            *c = (-1, i64::MIN);
        }
        for e in self.events.events.iter() {
            if e.place < 0 || (e.place as usize) >= REGIONS {
                continue;
            }
            match e.kind {
                EV_FAMINE => self.famine_cache[e.place as usize] = (e.id, e.year),
                EV_DEATH_SPIKE => self.spike_cache[e.place as usize] = (e.id, e.year),
                _ => {}
            }
        }
    }

    pub fn people(&self) -> i64 {
        self.groups.iter().map(|g| g.band.people()).sum()
    }

    pub fn food(&self) -> i64 {
        self.groups.iter().map(|g| g.band.store).sum()
    }

    /// Regions where people live.
    /// S6: the region a people lives in, taken from its groups;
    /// None when the people has no living group. Unlike homes(),
    /// this is exact per people and never shifts when a people dies.
    fn home_of(&self, pp: usize) -> Option<usize> {
        self.groups
            .iter()
            .find(|g| g.people_id == pp)
            .map(|g| g.region)
    }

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
            // Every region good counts: what stands in deposits and
            // stocks is what the land began with, minus what spent.
            // Food keeps the food ledger above.
            && (1..goods::N).all(|g| {
                let mut standing = 0i64;
                for d in self.deposits.iter() {
                    standing += d[g];
                }
                for s in self.stocks.iter() {
                    standing += s[g];
                }
                standing == self.ledger.good_start[g] - self.ledger.good_consumed[g]
            })
    }

    /// One week of the world.
    pub fn step(&mut self) {
        // S5.1: god actions due this week come first, before any beat.
        self.god_step();
        // S3.5: the farm state the weekly pass reads — which regions a
        // Farmer group works, their multiplier, and soil wear.
        self.farm_refresh();
        if self.tick % 52 == 0 {
            self.wetness = next_wetness(self.wetness, self.seed, self.year());
            // New year: learning compares the year's results and applies
            // its moves through the fresh speed budget, every memory
            // fades a step, and every leader grows a year older.
            self.learning_year();
            for g in self.groups.iter_mut() {
                g.memories.fade_year();
            }
            for l in self.leaders.iter_mut() {
                if let Some(l) = l {
                    l.age_years += 1;
                }
            }
            // S3.9: once a year, groups that live apart from their own
            // people for two generations become a new people, and
            // minorities in mixed regions blend into the majority or
            // harden against it.
            self.peoples_beat();
            // S3.10: plague breaks out in crowded hungry places, and
            // S3.8: countries control, break away, union and govern.
            self.disease_beat();
            self.country_beat();
            // S6.1/S6.2: beliefs form around unusual events, and
            // religions grow, spread and rule from them.
            self.beliefs_beat();
            // S6.3: fading memories pass into legend, legends move
            // dials, and a strong legend can start a war.
            self.myths_beat();
            self.people_beat();
            // Every fifty years the old small events squash into yearly
            // totals, keeping every event a kept one points to.
            let y = self.year() as i64;
            if y > 0 && y % SQUASH_PERIOD_YEARS == 0 {
                self.events.squash(y);
                // The caches point at log entries; squash removes some,
                // so they are rebuilt from what stands.
                self.rebuild_event_caches();
            }
            // S3.5: every Farmer group clears one neighbouring forest
            // it has not cleared yet. A cleared forest counts as grass,
            // for farming and for travel.
            let mut cleared_any = false;
            for gi in 0..self.groups.len() {
                let g = &self.groups[gi];
                if g.work != Work::Farmer || g.band.people() == 0 {
                    continue;
                }
                let i = g.region;
                for &j in &self.land[i].neighbors {
                    if self.land[j].kind == Kind::Forest && !self.cleared[j] {
                        self.cleared[j] = true;
                        cleared_any = true;
                        break;
                    }
                }
            }
            if cleared_any {
                self.routes_dirty = true;
            }
            // Routes are rebuilt at most once a year, and only when
            // something set the dirty flag. Cleared forests count as
            // grass for the rebuild, so the change is real.
            if self.routes_dirty {
                self.rebuild_routes();
                self.routes_dirty = false;
            }
        }
        // a. wild food grows in every region. A region already at its fullest
        //    stays there (grown >= full, so min keeps full), so it can be
        //    skipped without changing anything.
        for i in 0..REGIONS {
            let full = self.farm_fullest(i);
            if self.wild[i] >= full {
                continue;
            }
            let grown = self.wild[i] + self.yield_now(i);
            self.wild[i] = grown.min(full);
        }
        // b. every group works, eats, spoils and grows. Groups are sorted by
        //    region, so wild food is gathered in region order.
        let seas = season(self.tick);
        let year = (self.tick / 52) as i64;
        let mut dead: Vec<(usize, i64)> = Vec::new();
        // A strong event shifts the people's leader's trait at most once
        // per week, so a world-wide famine does not swing every trait.
        let mut shifted_this_week = vec![false; self.leaders.len()];
        for gi in 0..self.groups.len() {
            let g = &mut self.groups[gi];
            let i = g.region;
            let pid = g.people_id;
            let hunger_before = g.band.hunger;
            let deaths_before = g.recent_deaths;
            let people_before = g.band.people();
            let want = (g.band.need() * 9 - g.band.store).max(0);
            let mut cap = g.work.harvest_cap(g.band.adults, seas);
            // A protesting group refuses half of its usual work.
            if g.choice.action == Action::Protest {
                cap -= cap / 2;
            }
            let got = want.min(cap).min(self.wild[i]);
            self.wild[i] -= got;
            g.band.store += got;
            self.ledger.gathered += got;
            // A group that chose to save eats half and keeps more.
            let eaten = if g.choice.action == Action::Save {
                g.band.eat_part(1, 2)
            } else {
                g.band.eat()
            };
            self.ledger.eaten += eaten;
            let bad = g.band.store * 15 / 1000;
            g.band.store -= bad;
            self.ledger.spoiled += bad;
            // Goods: the group works its region's fixed deposits by its
            // work, and its hearth burns wood for warmth and cooking.
            let (w_want, s_want) = match g.work {
                Work::Hunter => (15i64, 0i64),
                Work::Gatherer => (5, 10),
                // A farming hearth burns wood like any settled one.
                Work::Farmer => (5, 10),
            };
            let w_take = w_want.min(self.deposits[i][goods::WOOD]).max(0);
            self.deposits[i][goods::WOOD] -= w_take;
            self.stocks[i][goods::WOOD] += w_take;
            self.ledger.good_produced[goods::WOOD] += w_take;
            if s_want > 0 {
                let coastal = self.land[i]
                    .neighbors
                    .iter()
                    .any(|&k| self.land[k].kind == Kind::Water);
                if coastal {
                    let s_take = s_want.min(self.deposits[i][goods::SALT]).max(0);
                    self.deposits[i][goods::SALT] -= s_take;
                    self.stocks[i][goods::SALT] += s_take;
                    self.ledger.good_produced[goods::SALT] += s_take;
                }
            }
            let burn = g.band.adults / 5;
            let b_take = burn.min(self.stocks[i][goods::WOOD]).max(0);
            self.stocks[i][goods::WOOD] -= b_take;
            self.ledger.good_consumed[goods::WOOD] += b_take;
            let c = g.band.grow(self.seed, self.tick, i);
            self.ledger.births += c.births;
            self.ledger.deaths += c.deaths;
            g.recent_deaths += c.deaths;
            // Memories: a week that crossed into starvation, and deaths
            // spiking within the four-week window. A strong event also
            // shifts a trait of the people's leader, if one stands.
            if g.band.hunger >= 700 && hunger_before < 700 {
                g.memories
                    .remember(Memory::new(MEM_STARVATION, year, g.band.hunger));
                // An event: the group crossed into starvation.
                let people = g.band.people();
                let fid = self.events.record(year, i as i64, EV_FAMINE, people, -1);
                self.famine_cache[i] = (fid, year);
                if !shifted_this_week[pid] {
                    shifted_this_week[pid] = true;
                    if let Some(l) = self.leaders[pid].as_mut() {
                        shift_trait(l, TRAIT_CAUTIOUS);
                    }
                }
            }
            if g.recent_deaths >= 2 && deaths_before < 2 {
                let strength = (g.recent_deaths * 200).min(1000);
                g.memories.remember(Memory::new(MEM_DEATHS, year, strength));
                // An event: deaths spiked. A recent famine of the same
                // region within four years is its cause, if one stands.
                let (fid, fyear) = self.famine_cache[i];
                let cause = if fyear >= year - 4 { fid } else { -1 };
                let sid =
                    self.events
                        .record(year, i as i64, EV_DEATH_SPIKE, g.recent_deaths, cause);
                self.spike_cache[i] = (sid, year);
                if !shifted_this_week[pid] {
                    shifted_this_week[pid] = true;
                    if let Some(l) = self.leaders[pid].as_mut() {
                        shift_trait(l, TRAIT_RUTHLESS);
                    }
                }
            }
            if g.band.people() == 0 {
                dead.push((gi, people_before));
            }
        }
        // c. groups that died out leave, their last food rots.
        for &(gi, people) in dead.iter().rev() {
            self.ledger.spoiled += self.groups[gi].band.store;
            // An event: the group died out. The newest famine or death
            // spike of the same region within ten years is its cause,
            // if one stands.
            let region = self.groups[gi].region;
            let year = (self.tick / 52) as i64;
            let (fid, fyear) = self.famine_cache[region];
            let (sid, syear) = self.spike_cache[region];
            let mut cause = if fyear >= year - 10 { fid } else { -1 };
            if syear >= year - 10 && sid > cause {
                cause = sid;
            }
            self.events
                .record(year, region as i64, EV_GROUP_DEATH, people, cause);
            self.groups.remove(gi);
        }
        // c2. sharing: a group that chose to share moves a twentieth of its
        //     store to the poorest group of the same region. The food only
        //     changes hands, so the books stay balanced.
        let mut poor_store = [i64::MAX; REGIONS];
        let mut poor_gi = [usize::MAX; REGIONS];
        for (gi, g) in self.groups.iter().enumerate() {
            if g.band.people() > 0 && g.band.store < poor_store[g.region] {
                poor_store[g.region] = g.band.store;
                poor_gi[g.region] = gi;
            }
        }
        for gi in 0..self.groups.len() {
            let g = &self.groups[gi];
            if g.choice.action != Action::Share || g.band.people() == 0 {
                continue;
            }
            let p = poor_gi[g.region];
            if p == usize::MAX || p == gi {
                continue;
            }
            let x = g.band.store / 20;
            if x <= 0 {
                continue;
            }
            self.groups[gi].band.store -= x;
            self.groups[p].band.store += x;
        }
        // d. every fourth week feelings move a quarter of the way to their
        //    targets, groups switch work when the other kind feeds better,
        //    feelings and dials turn into actions, crowding pushes groups to
        //    move, then small groups merge.
        if self.tick % 4 == 0 {
            self.feelings_step();
            self.switch_work();
            self.decide_actions();
        }
        if self.tick % 4 == 3 {
            self.migrate();
            let merges = merge_small(&mut self.groups);
            // An event for every group that was merged away.
            let year = (self.tick / 52) as i64;
            for (region, people) in merges {
                self.events.record(year, region, EV_MERGE, people, -1);
            }
        }
        // S3.6: on its own beat, groups with a surplus of a good send it
        // along routes to places that lack it.
        if self.tick % 4 == 2 {
            self.trade_step();
        }
        // S3.7: once a month, the peoples sharing a region fight when
        // one is clearly stronger than the other.
        if self.tick % 8 == 1 {
            self.war_step();
        }
        // Every thirteenth week the leaders rise, fall and give orders.
        if self.tick % ORDER_PERIOD == 0 {
            self.leadership_beat();
        }
        // e. knowledge: every people's skill in every discovery grows
        //    with use and contact, shrinks when few practise it, and a
        //    skill that reaches its top is a discovery made.
        if std::env::var_os("NEX_SKIP_KNOWLEDGE").is_none() {
            self.knowledge_week();
        }
        // S3.5: sync the derived farm state with the groups as they now
        // stand. Work switched and migration ran inside this step, so
        // the farm state derived at the top is a week behind; a saved
        // world must carry the derived state a loaded world recomputes.
        self.farm_derive();
        self.tick += 1;
    }

    /// S3.4: one weekly pass of knowledge. Every people's skill in
    /// every discovery grows with use and contact, shrinks when few
    /// people practise it, and a skill that reaches its top (1000) is
    /// a discovery made. A discovery's needs are earlier discoveries
    /// (known by anyone), the land of the people's home, and the
    /// people's head count.
    fn knowledge_week(&mut self) {
        let n = self.dials.len();
        let year = (self.tick / 52) as i64;
        // What every people is: head count, work, and the region of
        // its first group (groups are sorted, so that is its lowest).
        let mut adults = vec![0i64; n];
        let mut work_h = vec![false; n];
        let mut work_g = vec![false; n];
        let mut work_f = vec![false; n];
        let mut home = vec![usize::MAX; n];
        for g in &self.groups {
            adults[g.people_id] += g.band.adults;
            match g.work {
                Work::Hunter => work_h[g.people_id] = true,
                Work::Gatherer => work_g[g.people_id] = true,
                Work::Farmer => work_f[g.people_id] = true,
            }
            if home[g.people_id] == usize::MAX {
                home[g.people_id] = g.region;
            }
        }
        // Contact: neighbouring homes, plus any peoples sharing a
        // region this week. Every people present in a region is in
        // contact with all of them at once.
        let mut contact = self.home_contact.clone();
        let mut present = vec![0u64; REGIONS];
        for g in &self.groups {
            present[g.region] |= 1u64 << g.people_id;
        }
        for i in 0..REGIONS {
            let p = present[i];
            let mut m = p;
            while m != 0 {
                let b = m.trailing_zeros() as usize;
                m &= m - 1;
                contact[b] |= p;
            }
        }
        // What anyone has made and what contact has made, as bitmasks
        // over the forty discoveries.
        let mut made_bits = vec![0u64; n];
        let mut known_bits = 0u64;
        for t in 0..n {
            let mut bits = 0u64;
            for d in 0..knowledge::N {
                if self.made[t][d] {
                    bits |= 1u64 << d;
                }
            }
            made_bits[t] = bits;
            known_bits |= bits;
        }
        let mut contact_bits = vec![0u64; n];
        for t in 0..n {
            let mut m = contact[t];
            while m != 0 {
                let b = m.trailing_zeros() as usize;
                m &= m - 1;
                contact_bits[t] |= made_bits[b];
            }
        }
        // The weekly mutation. The discovery table and the land facts
        // are read; skills, made, boats and events are written.
        let table = &self.discoveries;
        for t in 0..n {
            if home[t] == usize::MAX {
                continue;
            }
            let h = home[t];
            let island = self.land_mass[h] < 30;
            let coast = self.coastal[h];
            let hk = self.land[h].kind;
            for d in 0..knowledge::N {
                if self.made[t][d] {
                    continue;
                }
                let disc = &table[d];
                let prereqs_ok = (self.prereq_mask[d] & known_bits) == self.prereq_mask[d];
                let land_ok = match disc.land {
                    knowledge::LandReq::None => true,
                    knowledge::LandReq::Forest => hk == Kind::Forest,
                    knowledge::LandReq::Mountain => hk == Kind::Mountain,
                    knowledge::LandReq::Grass => hk == Kind::Grass,
                    knowledge::LandReq::Desert => hk == Kind::Desert,
                    knowledge::LandReq::Coast => coast,
                    knowledge::LandReq::Island => island,
                };
                if !(prereqs_ok && land_ok && adults[t] >= disc.min_people) {
                    continue;
                }
                let practises = match disc.work {
                    knowledge::WorkReq::None => false,
                    knowledge::WorkReq::Hunter => work_h[t],
                    knowledge::WorkReq::Gatherer => work_g[t],
                    knowledge::WorkReq::Farmer => work_f[t],
                    knowledge::WorkReq::Both => work_h[t] || work_g[t],
                };
                let mut delta: i32 = 0;
                if adults[t] < knowledge::PRACTICE_MIN {
                    delta = -knowledge::DECAY_RATE;
                } else {
                    if practises {
                        delta += knowledge::USE_RATE;
                    }
                    if (contact_bits[t] >> d) & 1 == 1 {
                        delta += knowledge::CONTACT_RATE;
                    }
                }
                if delta == 0 {
                    continue;
                }
                let s = (self.skills[t][d] as i32 + delta).clamp(0, 1000);
                self.skills[t][d] = s as i16;
                if s >= 1000 {
                    self.made[t][d] = true;
                    self.events
                        .record(year, h as i64, EV_DISCOVERY, 1, d as i64);
                    if d == knowledge::BOATS {
                        self.boats[t] = true;
                        self.routes_dirty = true;
                    }
                }
            }
        }
    }

    /// Every fourth week: a group switches work when another kind feeds
    /// better in the same region — their hunger is at least 100 higher.
    /// Farmers never switch back: farming is a commitment. And a people
    /// that made planting turns its gatherer groups in farmable regions
    /// into farmers (S3.5).
    fn switch_work(&mut self) {
        // One pass of facts: hunger sum and group count per region and
        // work, over the three works; and which regions are farmable.
        let mut sum = [0i64; REGIONS * 3];
        let mut n = [0i64; REGIONS * 3];
        for g in &self.groups {
            if g.band.people() > 0 {
                let k = g.region * 3 + g.work.code() as usize;
                sum[k] += g.band.hunger;
                n[k] += 1;
            }
        }
        let farmable: Vec<bool> = (0..REGIONS)
            .map(|i| {
                self.land[i].capacity > 0
                    && (self.land[i].kind == Kind::Grass
                        || (self.land[i].kind == Kind::Forest && self.cleared[i]))
            })
            .collect();
        let mut changed = false;
        for g in &mut self.groups {
            if g.band.people() == 0 {
                continue;
            }
            // S3.5: the planting discovery turns gatherers into farmers
            // when their region is farmable. Farmers never switch back.
            if g.work == Work::Gatherer
                && self.made[g.people_id][knowledge::PLANTING]
                && farmable[g.region]
            {
                g.work = Work::Farmer;
                changed = true;
                continue;
            }
            if g.work == Work::Farmer {
                continue;
            }
            // Hunters and gatherers: switch when the other kind of work
            // feeds at least 100 better in the same region.
            let mut best = i64::MAX;
            let mut best_work = usize::MAX;
            for other in 0..2 {
                if other == g.work.code() as usize {
                    continue;
                }
                let k = g.region * 3 + other;
                if n[k] == 0 {
                    continue;
                }
                let hunger = sum[k] / n[k];
                if hunger < best {
                    best = hunger;
                    best_work = other;
                }
            }
            if best_work != usize::MAX && best + 100 < g.band.hunger {
                g.work = if best_work == 0 {
                    Work::Hunter
                } else {
                    Work::Gatherer
                };
                changed = true;
            }
        }
        if changed {
            self.groups.sort();
        }
    }

    /// Every fourth week: each feeling moves a quarter of the way to its
    /// target. Targets come from facts: stores, deaths, hunger compared with
    /// neighbours, and whether the leader helped.
    pub fn feelings_step(&mut self) {
        // One pass of facts per region, so every group stays O(neighbours).
        let mut hunger_sum = [0i64; REGIONS];
        let mut hunger_n = [0i64; REGIONS];
        for g in &self.groups {
            if g.band.people() > 0 {
                hunger_sum[g.region] += g.band.hunger;
                hunger_n[g.region] += 1;
            }
        }
        for gi in 0..self.groups.len() {
            let g = &self.groups[gi];
            let b = &g.band;
            let need = b.need();
            // hunger compared with neighbours: are they better fed?
            let mut neighbour_hunger = b.hunger;
            let mut n = 0;
            for &j in &self.land[g.region].neighbors {
                neighbour_hunger += hunger_sum[j];
                n += hunger_n[j];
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
            // loyalty: well-fed and hopeful groups support whoever
            // rises; a leader whose last order met no refusal helps.
            // (S2.7: this is what makes support pass 600 possible.)
            let mut loyalty_target = 500 + hope_target / 2 - fear_target / 2;
            if let Some(l) = &self.leaders[g.people_id] {
                if l.orders > 0 && l.refused == 0 {
                    loyalty_target += 150;
                }
            }
            let loyalty_target = loyalty_target.clamp(0, 1000);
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

    /// S3.9: once a year, groups that live apart from their own people
    /// for two generations become a new people with a copy of the
    /// dials; minorities in mixed regions blend into the majority
    /// people or harden against it.
    fn peoples_beat(&mut self) {
        self.split_apart_groups();
        self.blend_minorities();
    }

    /// A group whose nearest fellow-group of its own people stands more
    /// than APART_COST route-cost away, for APART_YEARS years, becomes
    /// a new people: the dials, the skills, the made flags and the
    /// boats are copied; the new people gets its own name and a leader
    /// at the next leadership beat. A world never numbers more than
    /// MAX_PEOPLE peoples, the width of the contact bitmasks.
    fn split_apart_groups(&mut self) {
        const APART_COST: i64 = 40;
        const APART_YEARS: i64 = 40;
        const MAX_PEOPLE: usize = 64;
        // How far each group stands from the nearest group of its own
        // people in another region. Groups alone stand at nothing: a
        // people with one group left is not apart from anybody.
        let n = self.groups.len();
        let mut nearest = vec![i64::MAX; n];
        for a in 0..n {
            let ga = &self.groups[a];
            for b in 0..n {
                if a == b {
                    continue;
                }
                let gb = &self.groups[b];
                if gb.people_id != ga.people_id || gb.region == ga.region {
                    continue;
                }
                let c = self.routes[ga.region * REGIONS + gb.region];
                if c > 0 && c < nearest[a] {
                    nearest[a] = c;
                }
            }
        }
        let year = (self.tick / 52) as i64;
        let mut changed = false;
        for gi in 0..n {
            if nearest[gi] != i64::MAX && nearest[gi] > APART_COST {
                self.groups[gi].apart_years += 1;
            } else {
                self.groups[gi].apart_years = 0;
            }
            if self.groups[gi].apart_years < APART_YEARS {
                continue;
            }
            let t = self.names.len();
            if t >= MAX_PEOPLE {
                continue;
            }
            let old = self.groups[gi].people_id;
            self.names.push(tribe_name(self.seed, t));
            self.dials.push(self.dials[old].clone());
            self.skills.push(self.skills[old]);
            self.made.push(self.made[old]);
            self.boats.push(self.boats[old]);
            // The new people has no static home contact; its people
            // meet others by sharing regions, like everyone else.
            self.home_contact.push(0);
            self.leaders.push(None);
            self.war_cooldown.push(0);
            self.war_debt.push(0);
            self.plague_resistant.push(false);
            // S6.2: the religion splits with the people; the banks
            // travel with it.
            self.beliefs.push(self.beliefs[old].clone());
            self.religions
                .push(self.religions[old].clone().map(|mut r| {
                    r.faith = r.faith / 2;
                    r
                }));
            self.myths.push(self.myths[old].clone());
            self.groups[gi].people_id = t;
            self.groups[gi].apart_years = 0;
            self.events.record(
                year,
                self.groups[gi].region as i64,
                EV_PEOPLE_SPLIT,
                self.groups[gi].band.people(),
                -1,
            );
            changed = true;
        }
        if changed {
            self.groups.sort();
        }
    }

    /// In a region where two peoples stand, a minority group either
    /// blends into the majority people or hardens against it. Living
    /// no worse than the majority, every year it drifts a twentieth of
    /// the way to the majority's dials, and after thirty years it
    /// joins the majority people. Hungering worse by HARDEN_GAP or
    /// more, it hardens instead: braver, less obedient, less trusting.
    fn blend_minorities(&mut self) {
        const BLEND_YEARS: i64 = 30;
        const HARDEN_GAP: i64 = 50;
        const DIALS: usize = 8;
        // Groups are sorted by region, so one pass walks the regions.
        let mut start = 0;
        let year = (self.tick / 52) as i64;
        let mut changed = false;
        while start < self.groups.len() {
            let region = self.groups[start].region;
            let mut end = start;
            while end < self.groups.len() && self.groups[end].region == region {
                end += 1;
            }
            // The peoples present, their head count, hunger sum and
            // group count in this region.
            let mut peoples: Vec<(usize, i64, i64, i64)> = Vec::new();
            for k in start..end {
                let g = &self.groups[k];
                let mut found = false;
                for x in peoples.iter_mut() {
                    if x.0 == g.people_id {
                        x.1 += g.band.people();
                        x.2 += g.band.hunger;
                        x.3 += 1;
                        found = true;
                        break;
                    }
                }
                if !found {
                    peoples.push((g.people_id, g.band.people(), g.band.hunger, 1));
                }
            }
            if peoples.len() >= 2 {
                // The majority: the most people, ties by lowest index.
                let mut best = 0;
                for k in 1..peoples.len() {
                    if peoples[k].1 > peoples[best].1 {
                        best = k;
                    }
                }
                let maj = peoples[best].0;
                let maj_hunger = peoples[best].2 / peoples[best].3.max(1);
                for k in start..end {
                    let (pid, hunger, np) = {
                        let g = &self.groups[k];
                        (g.people_id, g.band.hunger, g.band.people())
                    };
                    if np == 0 {
                        continue;
                    }
                    if pid == maj {
                        self.groups[k].blend_years = 0;
                        continue;
                    }
                    if hunger <= maj_hunger + HARDEN_GAP {
                        // Blend: every dial moves a twentieth of the
                        // way to the majority people's dial.
                        self.groups[k].blend_years += 1;
                        for d in 0..DIALS {
                            let cur = self.dials[pid].values()[d];
                            let tgt = self.dials[maj].values()[d];
                            self.dials[pid].dial_mut(d).push((tgt - cur) / 20);
                        }
                        if self.groups[k].blend_years >= BLEND_YEARS {
                            // The group joins the majority people.
                            self.groups[k].people_id = maj;
                            self.groups[k].blend_years = 0;
                            self.events
                                .record(year, region as i64, EV_PEOPLE_JOIN, np, -1);
                            changed = true;
                        }
                    } else {
                        // Hardened: braver, less obedient, less trusting.
                        self.groups[k].blend_years = 0;
                        self.dials[pid].dial_mut(7).push(2); // courage
                        self.dials[pid].dial_mut(3).push(-2); // obey
                        self.dials[pid].dial_mut(5).push(-1); // trust_strangers
                    }
                }
            } else {
                for k in start..end {
                    self.groups[k].blend_years = 0;
                }
            }
            start = end;
        }
        if changed {
            self.groups.sort();
        }
    }

    /// S3.11: the survey table of one world: population, countries,
    /// the largest country in regions, wars and collapses.
    pub fn survey_stats(&self) -> (i64, usize, i64, usize, usize) {
        let population = self.people();
        let countries = self.countries.len();
        let mut largest = 0i64;
        for ci in 0..self.countries.len() {
            let n = (0..REGIONS)
                .filter(|&r| self.country_of[r] == ci as i64)
                .count() as i64;
            if n > largest {
                largest = n;
            }
        }
        let wars = self
            .events
            .events
            .iter()
            .filter(|e| e.kind == EV_WAR)
            .count();
        let collapses = self
            .events
            .events
            .iter()
            .filter(|e| e.kind == EV_BREAKAWAY)
            .count();
        (population, countries, largest, wars, collapses)
    }

    /// S3.7: war. Once a month, the two strongest peoples that share
    /// a region fight when one is clearly stronger than the other. The
    /// strength of a people is its soldiers times its morale times its
    /// knowledge, and the land decides how hard the defence strikes. An
    /// army needs food for the road from home. Wars end through hunger,
    /// losses, debt or a changed mind; the event log and the memories
    /// say who did what to whom.
    pub fn war_step(&mut self) {
        // S6.3: a legend started a war; the legend's people march on
        // the people the legend blames.
        if let Some((atk, def)) = self.legend_war.take() {
            self.legend_war_fight(atk, def);
        }
        const RATIO_NUM: i64 = 3; // the attacker needs one and a half times
        const RATIO_DEN: i64 = 2;
        const LOSS_DIV: i64 = 8;
        const DEBT_MONTH: i64 = 50;
        const DEBT_LIMIT: i64 = 2000;
        const COOLDOWN_YEARS: i64 = 10;
        const MIN_ADULTS: i64 = 20;
        const MARCH_MULT: i64 = 2;

        let year = self.year() as i64;
        // Who is where: per region, one entry per people with the
        // adults and stores its groups hold there.
        let mut by_rp: Vec<Vec<(usize, i64, i64)>> = vec![Vec::new(); REGIONS];
        for g in self.groups.iter() {
            match by_rp[g.region].iter_mut().find(|e| e.0 == g.people_id) {
                Some(e) => {
                    e.1 += g.band.adults;
                    e.2 += g.band.store;
                }
                None => by_rp[g.region].push((g.people_id, g.band.adults, g.band.store)),
            }
        }
        for region in 0..REGIONS {
            let mut entries = std::mem::take(&mut by_rp[region]);
            if entries.len() < 2 {
                by_rp[region] = entries;
                continue;
            }
            // Strength: soldiers x morale x knowledge, and the terrain
            // of the land for the defence. Morale is 500 plus courage;
            // knowledge is 1000 plus 25 per discovery the people made.
            let made_count = |pp: usize| self.made[pp].iter().filter(|&&m| m).count() as i64;
            let strength = |pp: usize, adults: i64, attacker: bool| -> i64 {
                let morale = 500 + self.dials[pp].values()[7];
                let knowledge = 1000 + 25 * made_count(pp);
                let terrain = match (self.land[region].kind, attacker) {
                    (Kind::Mountain, false) => 1500,
                    (Kind::Mountain, true) => 1200,
                    (Kind::Forest, false) => 1250,
                    (Kind::Forest, true) => 1100,
                    (Kind::Desert, false) => 1100,
                    _ => 1000,
                };
                adults * morale * knowledge / 1000 * terrain / 1000
            };
            entries.sort_by(|a, b| {
                let sa = strength(a.0, a.1, true);
                let sb = strength(b.0, b.1, true);
                sb.cmp(&sa).then(a.0.cmp(&b.0))
            });
            let (atk, adults_a, store_a) = entries[0];
            let (def, adults_d, store_d) = entries[1];
            // Cooldown: these peoples fought recently.
            if self.war_cooldown[atk] > year || self.war_cooldown[def] > year {
                by_rp[region] = entries;
                continue;
            }
            // A changed mind: the defender is too afraid to fight.
            if self.dials[def].values()[7] < 300 {
                by_rp[region] = entries;
                continue;
            }
            let sa = strength(atk, adults_a, true);
            let sd = strength(def, adults_d, false);
            if sa * RATIO_DEN < sd * RATIO_NUM {
                by_rp[region] = entries;
                continue;
            }
            // Armies need food along the route from home.
            let home = self.homes()[atk];
            let cost = self.routes[home * REGIONS + region];
            if cost > 0 && store_a < cost * MARCH_MULT * adults_a / 100 {
                by_rp[region] = entries;
                continue;
            }
            // The battle: both sides lose soldiers in proportion to
            // the other's strength; the stronger side loses less.
            let total = sa + sd;
            let loss_a = adults_a * sd / total / LOSS_DIV;
            let loss_d = adults_d * sa / total / LOSS_DIV;
            self.war_losses(region, atk, loss_a);
            self.war_losses(region, def, loss_d);
            // The loot goes to the stronger side.
            if sa >= sd {
                self.war_loot(region, def, atk, store_d / 4);
            } else {
                self.war_loot(region, atk, def, store_a / 4);
            }
            // The war ends through hunger, losses, debt or a changed
            // mind; the two peoples keep away for ten years.
            let ends = store_a < 100
                || store_d < 100
                || adults_a - loss_a < MIN_ADULTS
                || adults_d - loss_d < MIN_ADULTS
                || self.war_debt[atk] + DEBT_MONTH > DEBT_LIMIT
                || self.war_debt[def] + DEBT_MONTH > DEBT_LIMIT;
            self.war_debt[atk] += DEBT_MONTH;
            self.war_debt[def] += DEBT_MONTH;
            if ends {
                self.war_cooldown[atk] = year + COOLDOWN_YEARS;
                self.war_cooldown[def] = year + COOLDOWN_YEARS;
                // Conquest: an exhausted defender loses the region.
                if adults_d - loss_d < MIN_ADULTS {
                    self.conquer_region(region, atk);
                }
            }
            // Remember who did what to whom: the event log says the
            // attacker, and the memories of the defender name him too.
            let losses = loss_a + loss_d;
            self.events
                .record(year, region as i64, EV_WAR, losses, atk as i64);
            for gi in 0..self.groups.len() {
                let g = &mut self.groups[gi];
                if g.region == region && g.people_id == def {
                    let mut m = Memory::new(MEM_WAR, year, losses.clamp(1, 1000));
                    m.who = if self.leaders[atk].is_some() {
                        atk as i64 + 1
                    } else {
                        0
                    };
                    g.memories.remember(m);
                }
            }
            by_rp[region] = entries;
        }
    }

    /// S6.3: fight the war a legend started. The two peoples meet
    /// where they can; if they cannot meet, the legend fades unused.
    fn legend_war_fight(&mut self, atk: usize, def: usize) {
        let year = self.year() as i64;
        // Where can they meet? A region both peoples hold.
        let mut region = usize::MAX;
        let mut adults_a = 0i64;
        let mut adults_d = 0i64;
        for r in 0..REGIONS {
            let mut a = 0i64;
            let mut d = 0i64;
            for g in self.groups.iter() {
                if g.region != r {
                    continue;
                }
                if g.people_id == atk {
                    a += g.band.adults;
                }
                if g.people_id == def {
                    d += g.band.adults;
                }
            }
            if a >= 20 && d >= 20 {
                region = r;
                adults_a = a;
                adults_d = d;
                break;
            }
        }
        if region == usize::MAX {
            return; // the legend fades unused
        }
        // The battle: equal strength, so both lose a like share.
        const LOSS_DIV: i64 = 8;
        let loss_a = adults_a / 2 / LOSS_DIV;
        let loss_d = adults_d / 2 / LOSS_DIV;
        self.war_losses(region, atk, loss_a);
        self.war_losses(region, def, loss_d);
        self.war_cooldown[atk] = year + 10;
        self.war_cooldown[def] = year + 10;
        let losses = loss_a + loss_d;
        self.events.record(
            year,
            region as i64,
            events::EV_LEGEND_WAR,
            losses,
            atk as i64,
        );
        // The defender remembers the attack, as in any war.
        for gi in 0..self.groups.len() {
            let g = &mut self.groups[gi];
            if g.region == region && g.people_id == def {
                let mut m = Memory::new(MEM_WAR, year, losses.clamp(1, 1000));
                m.who = if self.leaders[atk].is_some() {
                    atk as i64 + 1
                } else {
                    0
                };
                g.memories.remember(m);
            }
        }
    }

    /// The strength of a people's newest death memory, from the
    /// memories of its groups.
    pub fn death_memory(&self, pp: usize) -> i64 {
        let mut best = 0i64;
        for g in self.groups.iter() {
            if g.people_id != pp {
                continue;
            }
            for m in g.memories.items.iter() {
                if m.kind == MEM_DEATHS && m.strength > best {
                    best = m.strength;
                }
            }
        }
        best
    }

    /// S6.6: the god's power, 500 to 1000, grows with the number of
    /// peoples that hold beliefs.
    fn believer_power(&self) -> i64 {
        let n = self.dials.len().max(1);
        let believers = self.beliefs.iter().filter(|b| b.total() >= 200).count();
        500 + 500 * believers as i64 / n as i64
    }

    /// S6.1/S6.2: once a year, beliefs form around unusual events,
    /// religions grow from shared beliefs, spread along trade routes,
    /// and their rules take effect. Silence fades faith.
    fn beliefs_beat(&mut self) {
        let year = self.year() as i64;
        let n = self.dials.len();
        // Belief banks fade first.
        for b in self.beliefs.iter_mut() {
            b.fade_year();
        }
        // What last year's belief-worthy events were about.
        let worth = |e: &events::Event| -> Option<i64> {
            match e.kind {
                events::EV_FAMINE if e.size >= 50 => Some(beliefs::WANT_FOOD),
                events::EV_DEATH_SPIKE if e.size >= 50 => Some(beliefs::WANT_SAFETY),
                events::EV_PLAGUE if e.size >= 20 => Some(beliefs::WANT_SAFETY),
                events::EV_CONQUEST if e.size >= 5 => Some(beliefs::WANT_LAND),
                events::EV_GOD_RAIN | events::EV_GOD_DROUGHT => Some(beliefs::WANT_FOOD),
                events::EV_GOD_PLAGUE
                | events::EV_GOD_GENIUS
                | events::EV_GOD_PROPHET
                | events::EV_GOD_SIGN => Some(beliefs::WANT_SAFETY),
                events::EV_LEADER_RISE | events::EV_LEADER_FALL => Some(beliefs::WANT_UNKNOWN),
                _ => None,
            }
        };
        let mut formed_this_year = vec![false; n];
        // One belief per people per event; the explanation follows the
        // people's dials and its death memories.
        for ei in 0..self.events.events.len() {
            let e = &self.events.events[ei];
            if e.year < year - 1 {
                continue;
            }
            let want = match worth(&e) {
                Some(w) => w,
                None => continue,
            };
            let strength = match e.kind {
                events::EV_FAMINE | events::EV_DEATH_SPIKE | events::EV_PLAGUE => e.size * 4,
                events::EV_CONQUEST => e.size * 40,
                events::EV_GOD_RAIN
                | events::EV_GOD_DROUGHT
                | events::EV_GOD_PLAGUE
                | events::EV_GOD_GENIUS
                | events::EV_GOD_PROPHET
                | events::EV_GOD_SIGN => 400,
                _ => 300,
            };
            // Who was there: the peoples with groups at the place.
            let mut affected: Vec<usize> = Vec::new();
            if e.place >= 0 {
                for g in self.groups.iter() {
                    if g.region == e.place as usize && !affected.contains(&g.people_id) {
                        affected.push(g.people_id);
                    }
                }
            } else {
                for g in self.groups.iter() {
                    if !affected.contains(&g.people_id) {
                        affected.push(g.people_id);
                    }
                }
            }
            for &pp in &affected {
                if self.beliefs[pp].items.iter().any(|b| b.event_id == e.id) {
                    continue;
                }
                let deaths = self.death_memory(pp);
                let has_leader = self.leaders[pp].is_some();
                let b = beliefs::explain(
                    &self.dials[pp],
                    deaths,
                    has_leader,
                    pp,
                    e.kind,
                    want,
                    e.id,
                    year,
                    strength,
                );
                self.beliefs[pp].remember(b);
                formed_this_year[pp] = true;
            }
        }
        // S6.2: religions grow from shared beliefs.
        for pp in 0..n {
            let total = self.beliefs[pp].total();
            if self.religions[pp].is_none() && total >= beliefs::FAITH_FOUND {
                let kind = self.beliefs[pp]
                    .items
                    .first()
                    .map(|b| b.kind)
                    .unwrap_or(beliefs::BEL_FATE);
                let name = format!("{} faith", self.names[pp]);
                let home = self.home_of(pp).unwrap_or(0);
                let r = beliefs::Religion::found(self.seed, pp, kind, name, total / 2, year);
                self.religions[pp] = Some(r);
                self.events
                    .record(year, home as i64, events::EV_RELIGION, total, -1);
                formed_this_year[pp] = true;
            }
            if let Some(r) = self.religions[pp].as_mut() {
                if formed_this_year[pp] {
                    r.faith = (r.faith + total / 4).min(1000);
                } else {
                    r.faith -= beliefs::FAITH_FADE;
                }
                if r.faith <= 0 {
                    self.religions[pp] = None; // silence ends the religion
                }
            }
        }
        // S6.2: spread along trade routes to neighbours without one.
        let spreads: Vec<(usize, usize)> = {
            let mut v: Vec<(usize, usize)> = Vec::new();
            for pp in 0..n {
                if self.religions[pp].is_some() {
                    let home = match self.home_of(pp) {
                        Some(h) => h,
                        None => continue,
                    };
                    let nbs: Vec<usize> = self.land[home].neighbors.iter().cloned().collect();
                    for nb in nbs {
                        for g in self.groups.iter() {
                            if g.region == nb && g.people_id != pp {
                                let has = self.religions[g.people_id].is_some();
                                if !has && !v.contains(&(g.people_id, pp)) {
                                    v.push((g.people_id, pp));
                                }
                            }
                        }
                    }
                }
            }
            v
        };
        for &(target, source) in &spreads {
            if let Some(r) = self.religions[source].clone() {
                let name = format!("{} faith", self.names[target]);
                let mut nr = r;
                nr.name = name;
                nr.faith = beliefs::FAITH_SEED;
                nr.founded_year = year;
                self.religions[target] = Some(nr);
                let home = self.home_of(target).unwrap_or(0);
                self.events.record(
                    year,
                    home as i64,
                    events::EV_RELIGION,
                    beliefs::FAITH_SEED,
                    source as i64,
                );
            }
        }
        // S6.2: the rules take effect.
        let week = (self.tick % 52) as i64;
        for pp in 0..n {
            if let Some(r) = self.religions[pp].clone() {
                // The feast: a shared meal in the feast week. What
                // the ritual brings is counted, so the ledger holds.
                if week == r.feast {
                    let mut brought = 0i64;
                    for g in self.groups.iter_mut() {
                        if g.people_id == pp {
                            let add = (g.band.adults / 2).min(500);
                            g.band.store += add;
                            brought += add;
                        }
                    }
                    self.ledger.gathered += brought;
                }
                // The holy place: sharing grows there; the tabooed
                // work there weighs on the groups that do it.
                let holy = r.holy_place;
                let taboo = r.taboo;
                for gi in 0..self.groups.len() {
                    let g = &mut self.groups[gi];
                    if g.people_id != pp || g.region != holy {
                        continue;
                    }
                    if g.work.code() == taboo - 1 {
                        g.feelings.fear += 10; // the rule weighs
                    } else {
                        self.dials[pp].share_food.push(5);
                    }
                }
            }
        }
    }

    /// S6.3: once a year, fading memories pass into legend, legends
    /// fade, the strongest legend moves dials, and a strong legend
    /// can start a war.
    fn myths_beat(&mut self) {
        let year = self.year() as i64;
        let n = self.dials.len();
        for m in self.myths.iter_mut() {
            m.fade_year();
        }
        // Fading memories pass into legend.
        let mut new_myths: Vec<(usize, myths::Myth)> = Vec::new();
        for pp in 0..n {
            let home = match self.home_of(pp) {
                Some(h) => h,
                None => continue,
            };
            let neighbors: Vec<usize> = self.land[home].neighbors.iter().cloned().collect();
            // The villain the people's war memories name; when the
            // memories are gone, the log's recent wars name one.
            let mut villain = -1i64;
            let mut mems: Vec<(i64, i64, i64)> = Vec::new();
            for g in self.groups.iter() {
                if g.people_id != pp {
                    continue;
                }
                for m in g.memories.items.iter() {
                    if m.strength <= myths::MEMORY_PASS_LIMIT
                        && matches!(m.kind, MEM_WAR | MEM_PLAGUE | MEM_STARVATION | MEM_DEATHS)
                    {
                        mems.push((m.kind, m.year, m.strength));
                        if m.kind == MEM_WAR && m.who > 0 && m.who - 1 != pp as i64 {
                            villain = m.who - 1;
                        }
                    }
                }
            }
            if villain < 0 {
                for e in self.events.events.iter().rev() {
                    if e.kind == events::EV_WAR
                        && e.cause >= 0
                        && (e.cause as usize) != pp
                        && year - e.year <= 100
                    {
                        villain = e.cause;
                        break;
                    }
                }
            }
            for (kind, oyear, ostrength) in mems {
                // Not every fading memory passes; a quarter do.
                if draw(self.seed, 66, pp as u64, (oyear ^ kind) as u64) % 4 != 0 {
                    continue;
                }
                // One legend per kind each 100 years; older ones
                // give room to new tellings.
                let already = self.myths[pp]
                    .items
                    .iter()
                    .any(|m| m.kind == kind && m.recorded_year >= year - 100);
                if already {
                    continue;
                }
                let m = myths::mutate(
                    self.seed, pp, kind, oyear, ostrength, home, &neighbors, villain, year,
                );
                new_myths.push((pp, m));
            }
        }
        for (pp, m) in new_myths {
            self.myths[pp].remember(m);
            self.events.record(
                m.recorded_year,
                m.place as i64,
                events::EV_MYTH,
                m.magnitude,
                m.villain,
            );
        }
        // Legends move dials.
        for pp in 0..n {
            if let Some(m) = self.myths[pp].strongest().copied() {
                if m.strength >= 200 {
                    let push = (m.magnitude / 200).clamp(1, 5);
                    self.dials[pp].courage.push(push);
                    self.dials[pp].protest.push(push);
                }
            }
        }
        // A strong legend can start a war.
        if self.legend_war.is_none() {
            for pp in 0..n {
                if let Some(m) = self.myths[pp].strongest().copied() {
                    let adults: i64 = self
                        .groups
                        .iter()
                        .filter(|g| g.people_id == pp)
                        .map(|g| g.band.adults)
                        .sum();
                    if m.villain >= 0
                        && m.villain as usize != pp
                        && m.strength >= myths::WAR_STRENGTH
                        && m.magnitude >= myths::WAR_MAGNITUDE
                        && adults >= myths::WAR_ADULTS
                    {
                        self.legend_war = Some((pp, m.villain as usize));
                        break;
                    }
                }
            }
        }
    }

    /// S7.3: once a year, the seen families live on: a death event in
    /// a family's region can take its eldest member, and the killing
    /// event is remembered, so the family matches the event log.
    fn people_beat(&mut self) {
        let year = self.year() as i64;
        // The year that just ended: all of its events are in the log.
        let y = year - 1;
        if self.people.families.is_empty() {
            return;
        }
        // The death events of that year, by region: region, event, year.
        let mut deaths: Vec<(usize, i64, i64)> = Vec::new();
        for e in self.events.events.iter() {
            if e.year != y || e.place < 0 {
                continue;
            }
            if matches!(
                e.kind,
                EV_WAR | EV_CONQUEST | EV_FAMINE | EV_PLAGUE | EV_DEATH_SPIKE
            ) || e.kind == events::EV_LEGEND_WAR
            {
                deaths.push((e.place as usize, e.id, e.year));
            }
        }
        for fi in 0..self.people.families.len() {
            let region = self.people.families[fi].region;
            let mut killer: Option<(i64, i64)> = None;
            for &(r, id, ey) in deaths.iter() {
                if r == region {
                    killer = Some((id, ey));
                    break;
                }
            }
            let (kid, key) = match killer {
                Some(t) => t,
                None => continue,
            };
            // One loss per family per event, by a drawn chance.
            let members = self.people.families[fi].members.clone();
            for &m in members.iter().rev() {
                if !self.people.persons[m].alive {
                    continue;
                }
                if draw(self.seed, 903, m as u64, (key % 1000) as u64) % 6 == 0 {
                    self.people.pass_away(m, key, kid);
                    break;
                }
            }
        }
    }

    /// Share `loss` soldiers across the groups of one people in one
    /// region, and count the deaths in the ledger.
    fn war_losses(&mut self, region: usize, people: usize, loss: i64) {
        let held: i64 = self
            .groups
            .iter()
            .filter(|g| g.region == region && g.people_id == people)
            .map(|g| g.band.adults)
            .sum();
        if held <= 0 || loss <= 0 {
            return;
        }
        let mut left = loss.min(held);
        let mut given = 0i64;
        for gi in 0..self.groups.len() {
            if left <= 0 {
                break;
            }
            let g = &mut self.groups[gi];
            if g.region != region || g.people_id != people {
                continue;
            }
            let share = left * g.band.adults / held;
            let take = share.min(g.band.adults).min(left);
            g.band.adults -= take;
            left -= take;
            given += take;
        }
        self.ledger.deaths += given;
    }

    /// Move `amt` food from the groups of one people in one region to
    /// the groups of another, in proportion to their adults. The food
    /// total never changes.
    fn war_loot(&mut self, region: usize, from: usize, to: usize, amt: i64) {
        let held: i64 = self
            .groups
            .iter()
            .filter(|g| g.region == region && g.people_id == from)
            .map(|g| g.band.store)
            .sum();
        let amt = amt.min(held);
        if amt <= 0 {
            return;
        }
        let mut left = amt;
        for gi in 0..self.groups.len() {
            if left <= 0 {
                break;
            }
            let g = &mut self.groups[gi];
            if g.region != region || g.people_id != from {
                continue;
            }
            let take = left.min(g.band.store);
            g.band.store -= take;
            left -= take;
        }
        let need: i64 = self
            .groups
            .iter()
            .filter(|g| g.region == region && g.people_id == to)
            .map(|g| g.band.adults)
            .sum();
        if need <= 0 {
            return;
        }
        let mut given = 0i64;
        let mut last: Option<usize> = None;
        for gi in 0..self.groups.len() {
            let g = &mut self.groups[gi];
            if g.region != region || g.people_id != to {
                continue;
            }
            let share = amt * g.band.adults / need;
            g.band.store += share;
            given += share;
            last = Some(gi);
        }
        if let Some(gi) = last {
            self.groups[gi].band.store += amt - given;
        }
    }

    /// S3.8: conquest. The war region comes under the attacker's
    /// people: their leader rules it, joining or founding a country.
    fn conquer_region(&mut self, region: usize, attacker: usize) {
        let year = self.year() as i64;
        let existing = self
            .countries
            .iter()
            .position(|c| c.leader_people == attacker);
        match existing {
            Some(ci) => self.country_of[region] = ci as i64,
            None => {
                let home = self.homes()[attacker];
                self.countries.push(Country {
                    capital: home,
                    leader_people: attacker,
                    founded: year,
                });
                self.country_of[region] = (self.countries.len() - 1) as i64;
            }
        }
        self.events
            .record(year, region as i64, EV_CONQUEST, attacker as i64, -1);
    }

    /// S3.8: countries. Control falls with travel time from the
    /// capital: a far region that goes hungry breaks away. Far
    /// regions are run by governors, who send reports that are late
    /// or false, take a share of the store, and rebel when
    /// mistreated. Neighbouring countries merge under the bigger.
    pub fn country_beat(&mut self) {
        const CONTROL_PER_COST: i64 = 16;
        const BREAKAWAY_AT: i64 = 600;
        const GOVERN_AT: i64 = 800;
        const REBEL_HUNGER: i64 = 300;
        const UNION_COST: i64 = 8;

        let year = self.year() as i64;
        // 1. Breakaway: far hungry regions leave their country.
        let mut breakaways: Vec<(usize, usize)> = Vec::new();
        for ci in 0..self.countries.len() {
            let cap = self.countries[ci].capital;
            for region in 0..REGIONS {
                if self.country_of[region] != ci as i64 || region == cap {
                    continue;
                }
                let cost = self.routes[cap * REGIONS + region];
                let control = if cost < 0 {
                    0
                } else {
                    (1000 - CONTROL_PER_COST * cost).clamp(0, 1000)
                };
                if control >= BREAKAWAY_AT {
                    continue;
                }
                let hungry = self
                    .groups
                    .iter()
                    .any(|g| g.region == region && g.band.hunger > REBEL_HUNGER);
                if hungry {
                    breakaways.push((ci, region));
                }
            }
        }
        for &(ci, region) in &breakaways {
            self.country_of[region] = -1;
            self.events
                .record(year, region as i64, EV_BREAKAWAY, ci as i64, -1);
        }
        // 2. Union: neighbouring countries merge under the bigger.
        let mut merged: Vec<bool> = vec![false; self.countries.len()];
        for ci in 0..self.countries.len() {
            if merged[ci] {
                continue;
            }
            for cj in (ci + 1)..self.countries.len() {
                if merged[cj] {
                    continue;
                }
                let mut near = false;
                for ra in 0..REGIONS {
                    if self.country_of[ra] != ci as i64 {
                        continue;
                    }
                    for rb in 0..REGIONS {
                        if self.country_of[rb] != cj as i64 {
                            continue;
                        }
                        let cost = self.routes[ra * REGIONS + rb];
                        if cost >= 0 && cost <= UNION_COST {
                            near = true;
                            break;
                        }
                    }
                    if near {
                        break;
                    }
                }
                if !near {
                    continue;
                }
                let size_a = (0..REGIONS)
                    .filter(|&r| self.country_of[r] == ci as i64)
                    .count();
                let size_b = (0..REGIONS)
                    .filter(|&r| self.country_of[r] == cj as i64)
                    .count();
                let (big, small) = if size_a >= size_b { (ci, cj) } else { (cj, ci) };
                for r in 0..REGIONS {
                    if self.country_of[r] == small as i64 {
                        self.country_of[r] = big as i64;
                    }
                }
                merged[small] = true;
                self.events.record(
                    year,
                    self.countries[small].capital as i64,
                    EV_UNION,
                    size_b as i64,
                    big as i64,
                );
            }
        }
        // 3. Dissolve the countries that lost every region, and
        // renumber what stands.
        let alive: Vec<bool> = (0..self.countries.len())
            .map(|ci| !merged[ci] && (0..REGIONS).any(|r| self.country_of[r] == ci as i64))
            .collect();
        for ci in 0..self.countries.len() {
            if !alive[ci] && !merged[ci] {
                self.events
                    .record(year, self.countries[ci].capital as i64, EV_BREAKAWAY, 0, -1);
            }
        }
        let mut new_ids: Vec<i64> = vec![-1; self.countries.len()];
        let mut kept: Vec<Country> = Vec::new();
        for ci in 0..self.countries.len() {
            if alive[ci] {
                new_ids[ci] = kept.len() as i64;
                kept.push(self.countries[ci].clone());
            }
        }
        self.countries = kept;
        for region in 0..REGIONS {
            let c = self.country_of[region];
            self.country_of[region] = if c < 0 { -1 } else { new_ids[c as usize] };
        }
        // 4. Governors: far regions send reports, steal, and rebel.
        for ci in 0..self.countries.len() {
            let cap = self.countries[ci].capital;
            for region in 0..REGIONS {
                if self.country_of[region] != ci as i64 || region == cap {
                    continue;
                }
                let cost = self.routes[cap * REGIONS + region];
                let control = if cost < 0 {
                    0
                } else {
                    (1000 - CONTROL_PER_COST * cost).clamp(0, 1000)
                };
                if control >= GOVERN_AT {
                    continue;
                }
                // The governor is the largest group of the region.
                let gov = match self
                    .groups
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| g.region == region)
                    .max_by_key(|(_, g)| g.band.people())
                {
                    Some((gi, _)) => gi,
                    None => continue,
                };
                let gov_people = self.groups[gov].people_id;
                let true_size: i64 = self
                    .groups
                    .iter()
                    .filter(|g| g.region == region)
                    .map(|g| g.band.people())
                    .sum();
                // The report is late, and it may be false.
                let late = draw(self.seed, 61, self.tick, region as u64) % 4;
                let lie = (draw(self.seed, 62, self.tick, region as u64) % 1000) as i64;
                let reported = true_size * (600 + lie * 8 / 10) / 1000;
                // A late report may not push the log backwards: it
                // stands at the year of the last event at worst.
                let report_year = (year - late as i64)
                    .max(0)
                    .max(self.events.events.last().map_or(0, |e| e.year));
                self.events.record(
                    report_year,
                    region as i64,
                    EV_REPORT,
                    reported,
                    gov_people as i64,
                );
                // The governor steals a share of the region's food.
                let total_store: i64 = self
                    .groups
                    .iter()
                    .filter(|g| g.region == region)
                    .map(|g| g.band.store)
                    .sum();
                let steal = total_store / 10;
                if steal > 0 {
                    let giver = self
                        .groups
                        .iter()
                        .enumerate()
                        .filter(|(gi, g)| g.region == region && *gi != gov)
                        .max_by_key(|(_, g)| g.band.store);
                    if let Some((gi, _)) = giver {
                        let take = steal.min(self.groups[gi].band.store);
                        self.groups[gi].band.store -= take;
                        self.groups[gov].band.store += take;
                    }
                }
            }
        }
    }

    /// S3.10: disease. Plague breaks out in crowded hungry places,
    /// spreads along routes to the regions nearby, and spares the
    /// guarded: a people that made medicine, or that shares its food
    /// well, loses fewer. The survivors become resistant for good.
    pub fn disease_beat(&mut self) {
        const CROWD: i64 = 300;
        const SPREAD_COST: i64 = 4;
        const RISK: i64 = 150;
        const MEDICINE: usize = 35; // discoveries.txt: medicine.

        let year = self.year() as i64;
        // 1. Outbreaks: crowded hungry regions, one region in eight.
        let mut outbreaks: Vec<usize> = Vec::new();
        for region in 0..REGIONS {
            let crowd: i64 = self
                .groups
                .iter()
                .filter(|g| g.region == region)
                .map(|g| g.band.people())
                .sum();
            if crowd < CROWD {
                continue;
            }
            let hungry = self
                .groups
                .iter()
                .any(|g| g.region == region && g.band.hunger > 200);
            if !hungry {
                continue;
            }
            if draw(self.seed, 60, self.tick, region as u64) % 8 == 0 {
                outbreaks.push(region);
            }
        }
        // 2. Infection: the outbreak hits every group whose people is
        // not resistant, and spreads along the cheap routes.
        for &region in &outbreaks {
            for gi in 0..self.groups.len() {
                let g = &mut self.groups[gi];
                if g.region == region && !self.plague_resistant[g.people_id] {
                    g.band.infected = true;
                }
            }
            for other in 0..REGIONS {
                if other == region {
                    continue;
                }
                let cost = self.routes[region * REGIONS + other];
                if cost < 0 || cost > SPREAD_COST {
                    continue;
                }
                for gi in 0..self.groups.len() {
                    let g = &mut self.groups[gi];
                    if g.region != other || self.plague_resistant[g.people_id] {
                        continue;
                    }
                    if draw(self.seed, 61, self.tick, (other * REGIONS + gi) as u64) % 2 == 0 {
                        g.band.infected = true;
                    }
                }
            }
            self.events.record(year, region as i64, EV_PLAGUE, 0, -1);
        }
        // 3. The plague runs its course: the infected lose adults,
        // less when their people made medicine or shares its food,
        // and the survivors become resistant.
        for gi in 0..self.groups.len() {
            let g = &mut self.groups[gi];
            if !g.band.infected {
                continue;
            }
            let mut risk = RISK;
            if self.made[g.people_id][MEDICINE] {
                risk /= 2;
            }
            if self.dials[g.people_id].values()[6] > 500 {
                risk /= 2;
            }
            let dead = chance_count(
                g.band.adults,
                risk * 1000,
                draw(self.seed, 63, self.tick, gi as u64),
            );
            g.band.adults -= dead;
            g.band.infected = false;
            if dead > 0 {
                self.ledger.deaths += dead;
                let mut m = Memory::new(MEM_PLAGUE, year, dead.clamp(1, 1000));
                m.who = 0;
                g.memories.remember(m);
            }
            // The survivors become resistant for good.
            if g.band.adults > 0 {
                self.plague_resistant[g.people_id] = true;
            }
        }
    }

    /// S3.6: groups with a surplus of a good send it along routes to
    /// places that lack it. One shipment per region per good per beat,
    /// delivered instantly along the cheapest reachable route. The gain
    /// raises trust_strangers on both sides.
    pub fn trade_step(&mut self) {
        // The reserve each region keeps and the amount a region without
        // the good wants. Only wood and salt are produced yet.
        let reserve = [0i64, 300, 0, 150, 0, 0];
        let want = [0i64, 60, 0, 30, 0, 0];
        // Regions that lack each good, gathered once per beat.
        let mut wood_lack = [usize::MAX; REGIONS];
        let mut salt_lack = [usize::MAX; REGIONS];
        let mut n_wood_lack = 0;
        let mut n_salt_lack = 0;
        for j in 0..REGIONS {
            if self.stocks[j][goods::WOOD] < want[goods::WOOD] {
                wood_lack[n_wood_lack] = j;
                n_wood_lack += 1;
            }
            if self.stocks[j][goods::SALT] < want[goods::SALT] {
                salt_lack[n_salt_lack] = j;
                n_salt_lack += 1;
            }
        }
        for i in 0..REGIONS {
            for g in [goods::WOOD, goods::SALT] {
                let surplus = self.stocks[i][g].saturating_sub(reserve[g]);
                if surplus <= 0 {
                    continue;
                }
                // The cheapest reachable region that lacks the good.
                let mut best_cost = i64::MAX;
                let mut best_j = usize::MAX;
                let lack = if g == goods::WOOD {
                    &wood_lack[..n_wood_lack]
                } else {
                    &salt_lack[..n_salt_lack]
                };
                for &j in lack {
                    if j == i {
                        continue;
                    }
                    let c = self.routes[i * REGIONS + j];
                    if c <= 0 || c > 80 || c >= best_cost {
                        continue;
                    }
                    best_cost = c;
                    best_j = j;
                }
                if best_j == usize::MAX {
                    continue;
                }
                let j = best_j;
                let gap = want[g] - self.stocks[j][g];
                let amt = surplus.min(gap).min(80);
                if amt <= 0 {
                    continue;
                }
                // The goods move; the total stays the same, so the ledger
                // stays balanced without a new entry.
                self.stocks[i][g] -= amt;
                self.stocks[j][g] += amt;
                // Gains raise trust_strangers (dial 5) on both sides.
                let gain = amt / 8;
                if gain > 0 {
                    let oi = self.largest_group_people(i);
                    let oj = self.largest_group_people(j);
                    if let Some(p) = oi {
                        let _ = self.dials[p].dial_mut(5).push(gain);
                    }
                    if let Some(p) = oj {
                        let _ = self.dials[p].dial_mut(5).push(gain);
                    }
                }
            }
        }
    }

    /// The people of the largest group working in region i. Groups are
    /// sorted by (region, people_id, work), so the first largest is also
    /// the lowest people_id among ties.
    fn largest_group_people(&self, region: usize) -> Option<usize> {
        let mut best_n = -1i64;
        let mut best_p = usize::MAX;
        for g in &self.groups {
            if g.region != region {
                continue;
            }
            let n = g.band.people() as i64;
            if n > best_n {
                best_n = n;
                best_p = g.people_id;
            }
        }
        if best_p == usize::MAX {
            None
        } else {
            Some(best_p)
        }
    }

    /// Every fourth week the crowding pushes groups to move.
    /// Decisions read a copy; moves change the real groups.
    fn migrate(&mut self) {
        // Decisions use the groups as they were at the start of the pass.
        // Only people and hunger can change inside the pass (region, work
        // and people_id never do), so a small snapshot replaces the clone.
        let mut snap: Vec<(i64, i64, usize)> = Vec::with_capacity(self.groups.len());
        for g in &self.groups {
            snap.push((g.band.people(), g.band.hunger, g.region));
        }
        // One pass of facts per region, so decisions stay O(neighbours).
        let mut region_people = [0i64; REGIONS];
        for &(p, _, r) in &snap {
            region_people[r] += p;
        }
        // S3.5: the effective capacity of every region, farming and
        // wear included, computed once for the pass.
        let mut cap_eff = [0i64; REGIONS];
        for i in 0..REGIONS {
            cap_eff[i] = self.capacity_eff(i).max(1);
        }
        let crowd_of = |r: usize| -> i64 { (region_people[r] + 25) * 1000 / cap_eff[r] };
        // Groups are sorted by (region, people_id, work), so the groups of a
        // region and work form one contiguous bucket. first_of[k] is the first
        // group of bucket k = region * 3 + work code. people_id is 0 for this
        // stage, so the first group of the bucket is the only match.
        let mut first_of = [usize::MAX; REGIONS * 3];
        for (gi, g) in self.groups.iter().enumerate() {
            let k = g.region * 3 + g.work.code() as usize;
            if first_of[k] == usize::MAX {
                first_of[k] = gi;
            }
        }
        // Groups created during this pass, per bucket, so a second move to an
        // empty region joins the first new group, exactly as a full scan would.
        let mut pushed = [usize::MAX; REGIONS * 3];
        let mut new_groups = 0;
        for gi in 0..snap.len() {
            let (p, hunger_before, i) = snap[gi];
            if p == 0 {
                continue;
            }
            // S3.5: farmers are bound to the place. They only ever move
            // to a farmable neighbour, and only under pressure.
            let is_farmer = self.groups[gi].work == Work::Farmer;
            // a. the neighbour region with the least crowding and food to
            //    give; farmers may go only to farmable ground.
            let mut target: Option<usize> = None;
            let mut best_crowd = i64::MAX;
            for &j in &self.land[i].neighbors {
                if self.land[j].capacity <= 0 {
                    continue;
                }
                if is_farmer && !self.farmable(j) {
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
            // A group that chose to move goes even without crowding.
            let wants_move = self.groups[gi].choice.action == Action::Move;
            let push = hunger_before > 100 || region_people[i] * 1000 / cap_eff[i] > 700;
            // S3.5: farmers are bound. Hunger and crowding make them
            // spread to a farmable neighbour (the scan above already
            // limits them to farmable ground); loneliness and a mere
            // wish to move never do. Where no farmable neighbour
            // stands, they endure — that is the price of the binding.
            if is_farmer {
                if !push {
                    continue;
                }
            } else if !lonely && !wants_move && !(push && best_crowd < crowd_of(i) * 8 / 10) {
                continue;
            }
            // e. not lonely groups only move sometimes. Farmers under
            // pressure move every pass; their need is real.
            if !lonely
                && !wants_move
                && !is_farmer
                && draw(self.seed, 20, self.tick, i as u64) % 4 != 0
            {
                continue;
            }
            // f. the movers, taken from the real group as it is now.
            let share = if lonely { 1 } else { 4 };
            let src_work = self.groups[gi].work;
            let src_people = self.groups[gi].people_id;
            let src_choice = self.groups[gi].choice;
            let movers = Band {
                children: self.groups[gi].band.children / share,
                adults: self.groups[gi].band.adults / share,
                old: self.groups[gi].band.old / share,
                store: self.groups[gi].band.store / share,
                hunger: self.groups[gi].band.hunger,
                infected: false,
            };
            // g. take them out of the real group.
            self.groups[gi].band.children -= movers.children;
            self.groups[gi].band.adults -= movers.adults;
            self.groups[gi].band.old -= movers.old;
            self.groups[gi].band.store -= movers.store;
            // h. put them into region j: into a group of the same work if one
            //    exists, else a new group of the same work.
            let k = j * 3 + src_work.code() as usize;
            let dst = if first_of[k] != usize::MAX {
                Some(first_of[k])
            } else if pushed[k] != usize::MAX {
                Some(pushed[k])
            } else {
                None
            };
            match dst {
                Some(k2) => {
                    let np = self.groups[k2].band.people() + movers.people();
                    if np > 0 {
                        self.groups[k2].band.hunger = (self.groups[k2].band.hunger
                            * self.groups[k2].band.people()
                            + movers.hunger * movers.people())
                            / np;
                    }
                    self.groups[k2].band.children += movers.children;
                    self.groups[k2].band.adults += movers.adults;
                    self.groups[k2].band.old += movers.old;
                    self.groups[k2].band.store += movers.store;
                }
                None => {
                    if self.groups.len() < MAX_GROUPS {
                        let new_idx = self.groups.len();
                        self.groups.push(Group {
                            region: j,
                            people_id: src_people,
                            work: src_work,
                            band: movers,
                            feelings: self.groups[gi].feelings,
                            recent_deaths: self.groups[gi].recent_deaths,
                            choice: src_choice,
                            memories: self.groups[gi].memories.clone(),
                            learning: self.groups[gi].learning.clone(),
                            apart_years: 0,
                            blend_years: 0,
                        });
                        pushed[k] = new_idx;
                        new_groups += 1;
                    }
                }
            }
            // An event: people moved. A recent famine of the region they
            // left is its cause, if one stands.
            if movers.people() > 0 {
                let year = (self.tick / 52) as i64;
                let (fid, fyear) = self.famine_cache[i];
                let cause = if fyear >= year - 10 { fid } else { -1 };
                self.events
                    .record(year, j as i64, EV_MIGRATION, movers.people(), cause);
            }
        }
        // Only groups created in this pass can be out of order: every other
        // group kept its sort key (band changes are not part of the key).
        // A pushed group's key cannot match an existing group's, so binary
        // insertion gives exactly what a stable sort would.
        if new_groups > 0 {
            let base = self.groups.len() - new_groups;
            let fresh: Vec<Group> = self.groups.drain(base..).collect();
            for g in fresh {
                let pos = match self.groups.binary_search(&g) {
                    Ok(idx) => idx + 1,
                    Err(pos) => pos,
                };
                self.groups.insert(pos, g);
            }
        }
        // groups that emptied out leave, their last food rots. One compaction
        // pass replaces the repeated removals.
        let mut keep: Vec<Group> = Vec::with_capacity(self.groups.len());
        for g in self.groups.drain(..) {
            if g.band.people() == 0 {
                self.ledger.spoiled += g.band.store;
            } else {
                keep.push(g);
            }
        }
        self.groups = keep;
    }

    /// Every fourth week: simple rules turn feelings and dials into an
    /// action. Every group records the strongest reason behind its action,
    /// so "why?" has a true answer.
    pub fn decide_actions(&mut self) {
        // One pass of facts: people and the poorest store per region, so
        // every decision stays O(1) on top of the group scan.
        let mut region_people = [0i64; REGIONS];
        let mut poor_store = [i64::MAX; REGIONS];
        for g in &self.groups {
            if g.band.people() > 0 {
                region_people[g.region] += g.band.people();
                if g.band.store < poor_store[g.region] {
                    poor_store[g.region] = g.band.store;
                }
            }
        }
        // Phase 1: every group decides on its own feelings and dials. The
        // first rule that fits wins, and its feeling or dial is the reason.
        let year = (self.tick / 52) as i64;
        for gi in 0..self.groups.len() {
            let g = &self.groups[gi];
            if g.band.people() == 0 {
                continue;
            }
            let d = &self.dials[g.people_id];
            let f = &g.feelings;
            let crowded =
                region_people[g.region] * 1000 / self.land[g.region].capacity.max(1) > 700;
            let choice = if f.anger >= 600 && d.protest.value >= 500 {
                Choice::new(Action::Protest, REASON_ANGER, f.anger)
            } else if d.move_early.value >= 700 && (f.hunger >= 500 || crowded) {
                Choice::new(Action::Move, REASON_MOVE_EARLY, d.move_early.value)
            } else if d.share_food.value >= 700
                && g.band.store > 0
                && poor_store[g.region] * 2 < g.band.store
            {
                Choice::new(Action::Share, REASON_SHARE_FOOD, d.share_food.value)
            } else if d.save_food.value >= 700 && f.hunger < 500 {
                Choice::new(Action::Save, REASON_SAVE_FOOD, d.save_food.value)
            } else {
                Choice::work()
            };
            let prev = self.groups[gi].choice.action;
            // A protest or a move that just began is remembered once per
            // episode, not once per week.
            let remember = if choice.action == Action::Protest && prev != Action::Protest {
                Some((MEM_PROTEST, f.anger))
            } else if choice.action == Action::Move && prev != Action::Move {
                Some((MEM_MOVE, 500))
            } else {
                None
            };
            // Learning: a big choice that just began is noted with the
            // dial behind it; the comparisons follow one and five years
            // later. The region and the people count ride along for the
            // episode events below.
            let snap = (
                g.band.store,
                g.recent_deaths,
                g.feelings.hunger,
                g.region,
                g.band.people(),
            );
            self.groups[gi].choice = choice;
            if let Some((kind, strength)) = remember {
                self.groups[gi]
                    .memories
                    .remember(Memory::new(kind, year, strength));
                // An event for the episode start, with the same kind
                // mapping: protest and move episodes only.
                let ev = match kind {
                    MEM_PROTEST => EV_PROTEST,
                    MEM_MOVE => EV_MOVE,
                    _ => -1,
                };
                if ev >= 0 {
                    self.events.record(year, snap.3 as i64, ev, snap.4, -1);
                }
            }
            if choice.action != prev && choice.action != Action::Work {
                if let Some(dial) = dial_for(choice.action) {
                    self.groups[gi].learning.note_choice(
                        year,
                        dial,
                        snap.0,
                        snap.1,
                        snap.2,
                        choice.action.code(),
                    );
                }
            }
        }
        // Phase 2: groups with no strong feeling of their own follow the
        // biggest group of their people that chose an action other than
        // work. The snapshot keeps this phase independent of group order.
        let phase1: Vec<Action> = self.groups.iter().map(|g| g.choice.action).collect();
        // One pass per people: the biggest group that chose an action other
        // than work. Weak groups then follow it without scanning, so this
        // phase stays linear in the number of groups.
        let mut max_people = 0usize;
        for g in &self.groups {
            if g.people_id > max_people {
                max_people = g.people_id;
            }
        }
        let mut best_of: Vec<Option<usize>> = vec![None; max_people + 1];
        let mut best_people_of: Vec<i64> = vec![0; max_people + 1];
        for (kj, o) in self.groups.iter().enumerate() {
            let k = o.people_id;
            if phase1[kj] == Action::Work || phase1[kj] == Action::Follow {
                continue;
            }
            if o.band.people() > best_people_of[k] {
                best_people_of[k] = o.band.people();
                best_of[k] = Some(kj);
            }
        }
        for gi in 0..self.groups.len() {
            let g = &self.groups[gi];
            if g.band.people() == 0 || phase1[gi] != Action::Work {
                continue;
            }
            let f = &g.feelings;
            if f.hunger >= 400
                || f.fear >= 400
                || f.anger >= 400
                || f.hope >= 400
                || f.loyalty >= 400
            {
                continue;
            }
            if let Some(kj) = best_of[g.people_id] {
                let region = self.groups[kj].region as i64;
                let action = phase1[kj];
                let prev = self.groups[gi].choice.action;
                let snap = (
                    self.groups[gi].band.store,
                    self.groups[gi].recent_deaths,
                    self.groups[gi].feelings.hunger,
                );
                self.groups[gi].choice = Choice::new(action, REASON_FOLLOW, region);
                // Following is a big choice too: the dial behind the
                // followed action learns from it.
                if action != prev {
                    if let Some(dial) = dial_for(action) {
                        self.groups[gi].learning.note_choice(
                            year,
                            dial,
                            snap.0,
                            snap.1,
                            snap.2,
                            action.code(),
                        );
                    }
                }
            }
        }
    }

    /// The new-year learning pass. Every group whose comparison is due
    /// compares its wellbeing with the average of the other groups of
    /// its people at this same moment: better moves the dial behind the
    /// choice up a little, worse moves it down. The comparison is
    /// against the peers of the same moment, not against the group's
    /// own past, so one drought does not teach everyone that whatever
    /// they did was wrong. The moves of all groups of a people are
    /// added up and applied once, through the fresh yearly speed
    /// budget, so the top speed holds.
    pub fn learning_year(&mut self) {
        let year = (self.tick / 52) as i64;
        // One score per living group, in food units.
        let mut scores: Vec<i64> = Vec::with_capacity(self.groups.len());
        for g in self.groups.iter() {
            scores.push(if g.band.people() > 0 {
                score(g.band.store, g.feelings.hunger, g.recent_deaths)
            } else {
                0
            });
        }
        // Every comparison due now, from every group.
        let mut due: Vec<(usize, PendingCheck)> = Vec::new();
        for gi in 0..self.groups.len() {
            let checks = self.groups[gi].learning.take_due(year);
            for c in checks {
                due.push((gi, c));
            }
        }
        let mark = self.moves.len();
        for (gi, c) in due.iter() {
            let g = &self.groups[*gi];
            if g.band.people() == 0 {
                continue; // a dead group has nothing to compare
            }
            let mut sum = 0i64;
            let mut count = 0i64;
            for (kj, o) in self.groups.iter().enumerate() {
                if kj == *gi || o.people_id != g.people_id || o.band.people() == 0 {
                    continue;
                }
                sum += scores[kj];
                count += 1;
            }
            if count == 0 {
                continue; // no peers, nothing to learn
            }
            let avg = sum / count;
            let my = scores[*gi];
            let delta = if my > avg {
                LEARN_STEP
            } else if my < avg {
                -LEARN_STEP
            } else {
                0
            };
            if delta != 0 {
                self.moves.push(LearningMove {
                    year,
                    people: g.people_id,
                    dial: c.dial,
                    delta,
                    cause_year: c.cause_year,
                    cause_kind: c.cause_kind,
                });
            }
        }
        // The new year: every speed budget resets.
        for d in self.dials.iter_mut() {
            d.new_year();
        }
        // Add up the moves of all groups of a people and apply them
        // once, so the top speed holds.
        let mut agg: Vec<(usize, usize, i64)> = Vec::new();
        for m in self.moves[mark..].iter() {
            match agg.iter_mut().find(|a| a.0 == m.people && a.1 == m.dial) {
                Some(a) => a.2 += m.delta,
                None => agg.push((m.people, m.dial, m.delta)),
            }
        }
        for (people, dial, delta) in agg {
            let _ = self.dials[people].dial_mut(dial).push(delta);
        }
    }

    /// Every thirteenth week: a leader falls when most groups refused
    /// the last order, a new leader rises when a group's support passes
    /// 600, and the leader who stands gives one order. The kind cycles
    /// move camp, share stores, punish. Groups obey, stall or refuse
    /// depending on loyalty and fear.
    pub fn leadership_beat(&mut self) {
        let year = (self.tick / 52) as i64;
        for pi in 0..self.leaders.len() {
            // One pass of facts for this people: how many living groups,
            // and which supports them most.
            let mut count = 0i64;
            let mut best_gi: Option<usize> = None;
            let mut best_loyalty = -1i64;
            for (gi, g) in self.groups.iter().enumerate() {
                if g.people_id != pi || g.band.people() == 0 {
                    continue;
                }
                count += 1;
                if g.feelings.loyalty > best_loyalty {
                    best_loyalty = g.feelings.loyalty;
                    best_gi = Some(gi);
                }
            }
            // 1. Fall: most groups refused the last order.
            if let Some(l) = self.leaders[pi].as_ref() {
                if count > 0 && l.refused * 2 > count {
                    let region = l.region;
                    self.leaders[pi] = None;
                    self.events
                        .record(year, region as i64, EV_LEADER_FALL, 1, -1);
                    continue;
                }
            }
            // 2. Rise: no leader, and a group's support passes 600.
            if self.leaders[pi].is_none() {
                if let Some(gi) = best_gi {
                    if self.groups[gi].feelings.loyalty > SUPPORT_RISE {
                        let region = self.groups[gi].region;
                        self.leaders[pi] = Some(Leader::new(
                            self.seed,
                            self.tick,
                            pi,
                            region,
                            &self.dials[pi],
                        ));
                        self.events
                            .record(year, region as i64, EV_LEADER_RISE, 1, -1);
                    }
                }
            }
            // 3. Order: the leader who stands gives one. The groups that
            //    obey are collected first, so the leader borrow ends
            //    before the world is mutated.
            if let Some(l) = self.leaders[pi].as_ref() {
                let kind = (l.orders % 3) as i64;
                let region = l.region;
                let mut refusals = 0i64;
                let mut obeying: Vec<usize> = Vec::new();
                for (gi, g) in self.groups.iter().enumerate() {
                    if g.people_id != pi || g.band.people() == 0 {
                        continue;
                    }
                    match obedience(g.feelings.loyalty, g.feelings.fear) {
                        crate::leaders::OBEY => obeying.push(gi),
                        crate::leaders::REFUSE => refusals += 1,
                        _ => {} // stall: nothing happens this order
                    }
                }
                for gi in obeying {
                    self.apply_order(gi, kind, region);
                }
                let l = self.leaders[pi].as_mut().unwrap();
                l.orders += 1;
                l.last_order_year = year;
                l.refused = refusals;
            }
        }
    }

    /// What an obeying group does with the order: move camp becomes a
    /// move, share stores becomes a share, punish costs hope and gains
    /// anger but moves no food.
    fn apply_order(&mut self, gi: usize, kind: i64, leader_region: usize) {
        match kind {
            ORDER_MOVE => {
                self.groups[gi].choice =
                    Choice::new(Action::Move, REASON_LEADER, leader_region as i64);
            }
            ORDER_SHARE => {
                self.groups[gi].choice =
                    Choice::new(Action::Share, REASON_LEADER, leader_region as i64);
            }
            ORDER_PUNISH => {
                let g = &mut self.groups[gi];
                g.feelings.hope = (g.feelings.hope - 100).max(0);
                g.feelings.anger = (g.feelings.anger + 50).min(1000);
            }
            _ => {}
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
                b.infected as i64,
                f.hunger,
                f.fear,
                f.anger,
                f.hope,
                f.loyalty,
                g.recent_deaths,
                g.choice.action.code(),
                g.choice.reason,
                g.choice.reason_value,
                g.apart_years,
                g.blend_years,
            ];
            for v in vals {
                h = draw(h, v as u64, gi as u64, 2);
            }
            // Memories are part of the history too: the count, then every
            // memory the group keeps.
            let mems = &g.memories.items;
            h = draw(h, mems.len() as u64, gi as u64, 4);
            for (mi, m) in mems.iter().enumerate() {
                let base = gi as u64 * 8 + mi as u64;
                h = draw(h, m.kind as u64, base, 5);
                h = draw(h, m.year as u64, base, 6);
                h = draw(h, m.strength as u64, base, 7);
                h = draw(h, m.who as u64, base, 8);
            }
            // Learning is part of the history too: the last big choice
            // and the comparisons still due.
            let l = &g.learning;
            match l.episode {
                None => h = draw(h, 0, gi as u64, 9),
                Some(e) => {
                    h = draw(h, 1, gi as u64, 9);
                    h = draw(h, e.start_year as u64, gi as u64, 10);
                    h = draw(h, e.dial as u64, gi as u64, 11);
                    h = draw(h, e.start_store as u64, gi as u64, 12);
                    h = draw(h, e.start_deaths as u64, gi as u64, 13);
                    h = draw(h, e.start_hunger as u64, gi as u64, 14);
                }
            }
            h = draw(h, l.pending.len() as u64, gi as u64, 15);
            for (pi, c) in l.pending.iter().enumerate() {
                let base = gi as u64 * 16 + pi as u64;
                h = draw(h, c.due_year as u64, base, 16);
                h = draw(h, c.dial as u64, base, 17);
                h = draw(h, c.cause_year as u64, base, 18);
                h = draw(h, c.cause_kind as u64, base, 19);
            }
        }
        // The dials are part of the history too.
        for (di, d) in self.dials.iter().enumerate() {
            let vals = d.values();
            for (k, v) in vals.iter().enumerate() {
                h = draw(h, *v as u64, di as u64 * 8 + k as u64, 3);
            }
        }
        // The learning moves are part of the history too.
        h = draw(h, self.moves.len() as u64, 0, 20);
        for (mi, m) in self.moves.iter().enumerate() {
            h = draw(h, m.year as u64, mi as u64, 21);
            h = draw(h, m.people as u64, mi as u64, 22);
            h = draw(h, m.dial as u64, mi as u64, 23);
            h = draw(h, m.delta as u64, mi as u64, 24);
            h = draw(h, m.cause_year as u64, mi as u64, 25);
            h = draw(h, m.cause_kind as u64, mi as u64, 26);
        }
        // The leaders are part of the history too.
        for (pi, l) in self.leaders.iter().enumerate() {
            match l {
                None => h = draw(h, 0, pi as u64, 27),
                Some(l) => {
                    h = draw(h, 1, pi as u64, 27);
                    h = draw(h, l.name_idx as u64, pi as u64, 28);
                    h = draw(h, l.age_years as u64, pi as u64, 29);
                    for (ti, t) in l.traits.iter().enumerate() {
                        h = draw(h, *t as u64, pi as u64 * 4 + ti as u64, 30);
                    }
                    h = draw(h, l.region as u64, pi as u64, 31);
                    h = draw(h, l.orders, pi as u64, 32);
                    h = draw(h, l.last_order_year as u64, pi as u64, 33);
                    h = draw(h, l.refused as u64, pi as u64, 34);
                    let vals = l.dials.values();
                    for (k, v) in vals.iter().enumerate() {
                        h = draw(h, *v as u64, pi as u64 * 8 + k as u64, 35);
                    }
                }
            }
        }
        // The event log is part of the history too: the next id, then
        // every event with its cause.
        h = draw(h, self.events.next_id as u64, 0, 36);
        for (ei, e) in self.events.events.iter().enumerate() {
            h = draw(h, e.id as u64, ei as u64, 37);
            h = draw(h, e.year as u64, ei as u64, 38);
            h = draw(h, e.place as u64, ei as u64, 39);
            h = draw(h, e.kind as u64, ei as u64, 40);
            h = draw(h, e.size as u64, ei as u64, 41);
            h = draw(h, e.cause as u64, ei as u64, 42);
        }
        // The tribe names are part of the history too.
        h = draw(h, self.names.len() as u64, 0, 43);
        for (ni, n) in self.names.iter().enumerate() {
            for (ci, c) in n.chars().enumerate() {
                h = draw(h, c as u64, ni as u64 * 16 + ci as u64, 44);
            }
        }
        // Goods: every deposit and every stock is part of the history.
        for i in 0..REGIONS {
            for g in 0..goods::N {
                h = draw(h, self.deposits[i][g] as u64, i as u64 * 8 + g as u64, 45);
                h = draw(h, self.stocks[i][g] as u64, i as u64 * 8 + g as u64, 46);
            }
        }
        // Knowledge: every skill and every made flag is part of the
        // history.
        for t in 0..self.skills.len() {
            for d in 0..knowledge::N {
                h = draw(h, self.skills[t][d] as u64, t as u64 * 64 + d as u64, 47);
                h = draw(
                    h,
                    self.made[t][d] as u64,
                    t as u64 * 64 + d as u64 + knowledge::N as u64,
                    48,
                );
            }
        }
        // S3.5: soil wear and cleared forests are part of the history.
        for i in 0..REGIONS {
            h = draw(h, self.wear[i] as u64, i as u64, 49);
            h = draw(h, self.cleared[i] as u64, i as u64, 50);
        }
        // S3.7: war cooldowns and debts are part of the history.
        for t in 0..self.war_cooldown.len() {
            h = draw(h, self.war_cooldown[t] as u64, t as u64, 51);
            h = draw(h, self.war_debt[t] as u64, t as u64, 52);
        }
        // S3.8: countries and their regions are part of the history.
        h = draw(h, self.countries.len() as u64, 0, 53);
        for (ci, c) in self.countries.iter().enumerate() {
            h = draw(h, c.capital as u64, ci as u64, 53);
            h = draw(h, c.leader_people as u64, ci as u64, 54);
            h = draw(h, c.founded as u64, ci as u64, 84);
        }
        for i in 0..REGIONS {
            h = draw(h, self.country_of[i] as u64, i as u64, 55);
        }
        // S3.10: plague resistance is part of the history.
        for t in 0..self.plague_resistant.len() {
            h = draw(h, self.plague_resistant[t] as u64, t as u64, 56);
        }
        // S5.1: the god actions are part of the history. A world with
        // no actions hashes exactly as it did before.
        if !self.god_actions.is_empty() {
            h = draw(h, self.god_done as u64, u64::MAX, 57);
            for (ai, a) in self.god_actions.iter().enumerate() {
                h = draw(h, a.week, ai as u64, 58);
                h = draw(h, a.kind as u64, ai as u64, 59);
                h = draw(h, (a.region + 1) as u64, ai as u64, 60);
                h = draw(h, (a.people + 1) as u64, ai as u64, 61);
            }
        }
        // S6: beliefs, religions and legends are part of the history.
        for (t, bank) in self.beliefs.iter().enumerate() {
            h = draw(h, bank.items.len() as u64, t as u64, 62);
            for (bi, b) in bank.items.iter().enumerate() {
                let base = t as u64 * 16 + bi as u64;
                h = draw(h, b.kind as u64, base, 63);
                h = draw(h, (b.actor + 2) as u64, base, 64);
                h = draw(h, b.want as u64, base, 65);
                h = draw(h, b.year as u64, base, 66);
                h = draw(h, b.strength as u64, base, 67);
            }
        }
        for (t, r) in self.religions.iter().enumerate() {
            match r {
                None => h = draw(h, 0, t as u64, 68),
                Some(r) => {
                    h = draw(h, 1, t as u64, 68);
                    h = draw(h, r.belief as u64, t as u64, 69);
                    h = draw(h, r.faith as u64, t as u64, 70);
                    h = draw(h, r.taboo as u64, t as u64, 71);
                    h = draw(h, r.feast as u64, t as u64, 72);
                    h = draw(h, r.holy_place as u64, t as u64, 73);
                    h = draw(h, r.founded_year as u64, t as u64, 74);
                }
            }
        }
        for (t, bank) in self.myths.iter().enumerate() {
            h = draw(h, bank.items.len() as u64, t as u64, 75);
            for (mi, m) in bank.items.iter().enumerate() {
                let base = t as u64 * 16 + mi as u64;
                h = draw(h, m.kind as u64, base, 76);
                h = draw(h, m.origin_year as u64, base, 77);
                h = draw(h, m.recorded_year as u64, base, 78);
                h = draw(h, m.magnitude as u64, base, 79);
                h = draw(h, (m.villain + 2) as u64, base, 80);
                h = draw(h, m.place as u64, base, 81);
                h = draw(h, m.strength as u64, base, 82);
            }
        }
        match self.legend_war {
            None => h = draw(h, u64::MAX, 0, 83),
            Some((a, v)) => {
                h = draw(h, a as u64, 0, 83);
                h = draw(h, v as u64, 1, 83);
            }
        }
        // S7.3: the seen people and their families are part of the
        // history; once seen they live on.
        h = draw(h, self.people.families.len() as u64, 0, 85);
        for f in self.people.families.iter() {
            h = draw(h, f.people_id as u64, f.id as u64, 85);
            h = draw(h, f.region as u64, f.id as u64, 86);
            for &m in f.members.iter() {
                h = draw(h, m as u64, f.id as u64, 87);
            }
        }
        for pr in self.people.persons.iter() {
            let base = pr.id as u64 * 8;
            h = draw(h, pr.people_id as u64, base, 88);
            h = draw(h, pr.region as u64, base + 1, 88);
            h = draw(h, pr.family as u64, base + 2, 88);
            h = draw(h, pr.birth_year as u64, base + 3, 89);
            h = draw(h, pr.role as u64, base + 4, 89);
            h = draw(h, pr.alive as u64, base + 5, 89);
            h = draw(h, pr.first_seen as u64, base + 6, 90);
            h = draw(h, pr.death_year as u64, base + 7, 90);
            h = draw(h, pr.death_event as u64, base, 91);
            for c in pr.name.chars() {
                h = draw(h, c as u64, base + 1, 91);
            }
        }
        h
    }
}
