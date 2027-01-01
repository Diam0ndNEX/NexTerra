//! Weather: one tick is one week, 1000 always means "normal".

use crate::rng::{between, draw};

pub const WEEKS: u64 = 52;

/// Seasonal wetness of a week: peaks at week 26 (summer), 400 in deep winter.
pub fn season(tick: u64) -> i64 {
    let week = tick % WEEKS;
    let distance = (week as i64 - 26).abs();
    1600 - distance * 1200 / 26
}

/// Next year's global wetness: drift toward 1000 plus a shock, clamped.
pub fn next_wetness(old: i64, seed: u64, year: u64) -> i64 {
    let shock = between(draw(seed, 4, year, 0), -220, 220);
    (1000 + (old - 1000) * 7 / 10 + shock).clamp(400, 1500)
}

/// Local wetness of one region in one year.
pub fn local_wetness(seed: u64, year: u64, region: usize) -> i64 {
    between(draw(seed, 5, year, region as u64), 800, 1200)
}
