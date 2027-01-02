//! S7.3: people on demand. Click a figure and a person is made from
//! their group, with a name, family and memories. Once seen they are
//! saved and live on: the same click always makes the same person.

use crate::rng::draw;

/// A person's place in the household: 0 child, 1 adult, 2 old.
pub const ROLE_CHILD: i64 = 0;
pub const ROLE_ADULT: i64 = 1;
pub const ROLE_OLD: i64 = 2;

/// A person, made from the group they belong to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Person {
    pub id: usize,
    pub name: String,
    pub people_id: usize,
    pub region: usize,
    pub family: usize,
    pub birth_year: i64,
    pub role: i64,
    pub alive: bool,
    pub first_seen: i64,
    /// When and by which event they died: the family's story must
    /// match the event log, so the killing event is remembered.
    pub death_year: i64,
    pub death_event: i64,
}

/// A family: the household a clicked figure belongs to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Family {
    pub id: usize,
    pub people_id: usize,
    pub region: usize,
    pub members: Vec<usize>,
}

/// Every person ever seen in a world, and their families.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PeopleBank {
    pub persons: Vec<Person>,
    pub families: Vec<Family>,
}

impl PeopleBank {
    pub fn new() -> Self {
        PeopleBank::default()
    }

    /// The family a person belongs to.
    pub fn family_of(&self, person: usize) -> Option<&Family> {
        self.persons.get(person).map(|p| &self.families[p.family])
    }

    /// See a person of the group at (people_id, region): make their
    /// family from the group's real composition if the group has
    /// never been seen here, else hand back a living member, so the
    /// family lives on across saves. Deterministic from the seed.
    /// usize::MAX when the group has nobody left.
    pub fn see(
        &mut self,
        seed: u64,
        people_id: usize,
        region: usize,
        year: i64,
        children: i64,
        adults: i64,
        old: i64,
    ) -> usize {
        // A family of this group here already? Hand back a living one.
        for f in self.families.iter() {
            if f.people_id == people_id && f.region == region {
                for &m in f.members.iter() {
                    if let Some(p) = self.persons.get(m) {
                        if p.alive && p.role == ROLE_ADULT {
                            return m;
                        }
                    }
                }
                for &m in f.members.iter() {
                    if let Some(p) = self.persons.get(m) {
                        if p.alive {
                            return m;
                        }
                    }
                }
                // Every member died: the line continues below.
                break;
            }
        }
        let total = children + adults + old;
        if total <= 0 {
            return usize::MAX; // nobody here to see
        }
        // The household size follows the band's real shape.
        let size = (total / 4).clamp(2, 6) as usize;
        // Share it out: an old person when there is one, children
        // when there are children, and at least one adult always.
        let n_old = if old > 0 { 1usize } else { 0 };
        let mut n_child = if children > 0 {
            (size / 3).max(1)
        } else {
            0
        };
        if n_old + n_child >= size {
            n_child = size.saturating_sub(n_old + 1);
        }
        let family_id = self.families.len();
        let mut members: Vec<usize> = Vec::new();
        let mut role_queue: Vec<i64> = Vec::new();
        for _ in 0..n_old {
            role_queue.push(ROLE_OLD);
        }
        for _ in 0..n_child {
            role_queue.push(ROLE_CHILD);
        }
        while role_queue.len() < size {
            role_queue.push(ROLE_ADULT);
        }
        for (k, role) in role_queue.into_iter().enumerate() {
            let birth = birth_year(year, role, seed, family_id, k);
            let name = crate::names::person_name(seed, family_id, k);
            let id = self.persons.len();
            self.persons.push(Person {
                id,
                name,
                people_id,
                region,
                family: family_id,
                birth_year: birth,
                role,
                alive: true,
                first_seen: year,
                death_year: -1,
                death_event: -1,
            });
            members.push(id);
        }
        self.families.push(Family {
            id: family_id,
            people_id,
            region,
            members: members.clone(),
        });
        // The clicked figure is the family's first adult.
        for &m in members.iter() {
            if self.persons[m].role == ROLE_ADULT {
                return m;
            }
        }
        members[0]
    }

    /// Mark a person dead when their region's ledger says so: a war,
    /// famine, plague or death spike in their region can take them.
    /// The killing event is remembered, so the family's story matches
    /// the event log.
    pub fn pass_away(&mut self, person: usize, year: i64, event_id: i64) {
        if let Some(p) = self.persons.get_mut(person) {
            if p.alive && p.first_seen <= year {
                p.alive = false;
                p.death_year = year;
                p.death_event = event_id;
            }
        }
    }
}

/// The birth year of a household member, from the role and the seed.
fn birth_year(year: i64, role: i64, seed: u64, family: usize, member: usize) -> i64 {
    let stream = family as u64 * 8 + member as u64;
    match role {
        ROLE_CHILD => year - (draw(seed, 902, stream, 0) % 10) as i64,
        ROLE_OLD => year - (50 + draw(seed, 902, stream, 0) % 25) as i64,
        _ => year - (20 + draw(seed, 902, stream, 0) % 25) as i64,
    }
}