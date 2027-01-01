//! S2.7 leaders: named people who rise when a group's support passes
//! 600, give one order every 13 weeks, and whose traits shift with
//! strong events. Plain rules only; the rng names and ages them.

use crate::dials::Dials;
use crate::rng::{between, draw};

/// Weeks between two orders.
pub const ORDER_PERIOD: u64 = 13;
/// Support (loyalty) a group must pass for a leader to rise.
pub const SUPPORT_RISE: i64 = 600;
/// obedience >= OBEDY_BAND: obey; < -OBEDY_BAND: refuse; between: stall.
pub const OBEDY_BAND: i64 = 100;
/// A strong event shifts one trait by at most this much.
pub const TRAIT_SHIFT: i64 = 200;

/// Trait slots: cautious, ruthless, generous, proud.
pub const TRAIT_CAUTIOUS: usize = 0;
pub const TRAIT_RUTHLESS: usize = 1;
pub const TRAIT_GENEROUS: usize = 2;
pub const TRAIT_PROUD: usize = 3;
pub const N_TRAITS: usize = 4;

/// The order kinds, cycled by the order count.
pub const ORDER_MOVE: i64 = 0;
pub const ORDER_SHARE: i64 = 1;
pub const ORDER_PUNISH: i64 = 2;

/// What obedience decides.
pub const OBEY: i64 = 1;
pub const STALL: i64 = 0;
pub const REFUSE: i64 = -1;

/// The name pool. Leaders are saved by index, never by string, so the
/// save format stays plain numbers.
pub const NAMES: [&str; 32] = [
    "Aka", "Bela", "Cora", "Dema", "Eko", "Fara", "Golo", "Hana",
    "Ilo", "Juna", "Kara", "Lema", "Miro", "Nala", "Oko", "Pera",
    "Rusa", "Sela", "Tamo", "Uma", "Vero", "Wena", "Xalo", "Zela",
    "Bora", "Dela", "Gera", "Kira", "Mara", "Nera", "Sara", "Tera",
];

/// A named person: age, traits, dials of their own, and the record of
/// the orders they gave.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Leader {
    /// Index into NAMES.
    pub name_idx: usize,
    pub age_years: i64,
    /// cautious, ruthless, generous, proud — each 0..1000.
    pub traits: [i64; N_TRAITS],
    /// The leader's dials, cloned from the people's at rise. Inert
    /// until a later stage gives them a job.
    pub dials: Dials,
    /// The region of the group whose support raised them.
    pub region: usize,
    /// How many orders they have given; the kind cycles with it.
    pub orders: u64,
    /// The year of the last order, or -1 before the first.
    pub last_order_year: i64,
    /// How many groups refused the last order.
    pub refused: i64,
}

impl Leader {
    /// A new leader from the rng: a name and an age, all traits
    /// neutral, and the people's dials as their own.
    pub fn new(seed: u64, tick: u64, people_id: usize, region: usize, dials: &Dials) -> Leader {
        let r = draw(seed, 40, tick, people_id as u64 * 2 + 1);
        let name_idx = between(r, 0, (NAMES.len() - 1) as i64) as usize;
        let r2 = draw(seed, 41, tick, people_id as u64 * 2 + 2);
        let age_years = between(r2, 20, 50);
        Leader {
            name_idx,
            age_years,
            traits: [500; N_TRAITS],
            dials: dials.clone(),
            region,
            orders: 0,
            last_order_year: -1,
            refused: 0,
        }
    }
}

/// Plain rule: loyalty and fear decide what a group does with an order.
pub fn obedience(loyalty: i64, fear: i64) -> i64 {
    let x = loyalty - fear;
    if x >= OBEDY_BAND {
        OBEY
    } else if x > -OBEDY_BAND {
        STALL
    } else {
        REFUSE
    }
}

/// A strong event shifts one trait, by at most TRAIT_SHIFT.
pub fn shift_trait(leader: &mut Leader, trait_idx: usize) {
    leader.traits[trait_idx] = (leader.traits[trait_idx] + TRAIT_SHIFT).min(1000);
}