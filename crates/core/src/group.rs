//! Groups: one people, one kind of work, one region.
//! Stage 2 replaces the one band per region of stage 1 with these.

use crate::actions::Choice;
use crate::feelings::Feelings;
use crate::learning::Learning;
use crate::memory::Memories;
use crate::people::Band;
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Work {
    Hunter,
    Gatherer,
    /// S3.5: farming. Farmers are bound to their region: they do not
    /// join the free-for-all migration, and they raise the capacity
    /// of the region they work.
    Farmer,
}

impl Work {
    pub fn code(&self) -> i64 {
        match self {
            Work::Hunter => 0,
            Work::Gatherer => 1,
            Work::Farmer => 2,
        }
    }

    /// How much one group of `adults` adults can harvest this week.
    /// Hunters bring meat in every season; gatherers get more in summer;
    /// farmers work enriched land and bring in far more.
    pub fn harvest_cap(&self, adults: i64, season: i64) -> i64 {
        match self {
            Work::Hunter => adults * 24,
            Work::Gatherer => adults * 24 * season / 1000,
            Work::Farmer => adults * 60 * season / 1000,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Group {
    pub region: usize,
    pub people_id: usize,
    pub work: Work,
    pub band: Band,
    pub feelings: Feelings,
    /// Deaths in the last few weeks, a fact behind fear.
    pub recent_deaths: i64,
    /// The action the group decided on, and the reason behind it.
    pub choice: Choice,
    /// What the group remembers: its eight strongest memories.
    pub memories: Memories,
    /// What the group has learned: its last big choice and the
    /// comparisons still due.
    pub learning: Learning,
    /// S3.9: years this group has lived apart from the nearest group
    /// of its own people, and years it has been blending into a
    /// majority people it shares a region with.
    pub apart_years: i64,
    pub blend_years: i64,
}

/// Groups live sorted by (region, people_id, work), so equal groups sit together.
impl Ord for Group {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.region, self.people_id, self.work)
            .cmp(&(other.region, other.people_id, other.work))
    }
}

impl PartialOrd for Group {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn add_band(dst: &mut Band, src: &Band) {
    let np = dst.people() + src.people();
    if np > 0 {
        dst.hunger = (dst.hunger * dst.people() + src.hunger * src.people()) / np;
    }
    dst.children += src.children;
    dst.adults += src.adults;
    dst.old += src.old;
    dst.store += src.store;
}

/// Merge groups under 20 people into a similar one: same region, same people,
/// same work. `groups` must be sorted; the result stays sorted. Returns the
/// (region, people) of every group that was merged away, so the world can
/// record an event for each merge.
pub fn merge_small(groups: &mut Vec<Group>) -> Vec<(i64, i64)> {
    let mut merged_away: Vec<(i64, i64)> = Vec::new();
    // In place: a bucket emits at most as many groups as it consumes, so a
    // write index never passes the read index. The emitted order is the same
    // as building a new vector: groups of 20+ people in order, then merged.
    let mut w = 0usize;
    let mut i = 0usize;
    while i < groups.len() {
        let mut j = i + 1;
        while j < groups.len()
            && groups[j].region == groups[i].region
            && groups[j].people_id == groups[i].people_id
            && groups[j].work == groups[i].work
        {
            j += 1;
        }
        if j - i == 1 {
            groups[w] = groups[i].clone();
            w += 1;
            i = j;
            continue;
        }
        // One bucket of similar groups: small ones merge into the largest.
        let mut big = i;
        for k in i + 1..j {
            if groups[k].band.people() > groups[big].band.people() {
                big = k;
            }
        }
        let mut merged = groups[big].clone();
        for k in i..j {
            if k == big {
                continue;
            }
            if groups[k].band.people() < 20 {
                merged_away.push((groups[k].region as i64, groups[k].band.people()));
                add_band(&mut merged.band, &groups[k].band);
            } else {
                groups[w] = groups[k].clone();
                w += 1;
            }
        }
        groups[w] = merged;
        w += 1;
        i = j;
    }
    groups.truncate(w);
    merged_away
}