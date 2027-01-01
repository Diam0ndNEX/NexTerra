//! Random numbers: every event has its own luck, derived from four numbers.
//! No stored state, so the same seed always gives the same history.

/// Wrapping-multiply hash of (seed, stream, tick, id) -> u64.
pub fn draw(seed: u64, stream: u64, tick: u64, id: u64) -> u64 {
    let mut z = seed
        ^ stream.wrapping_mul(0x9E3779B97F4A7C15)
        ^ tick.wrapping_mul(0xC2B2AE3D27D4EB4F)
        ^ id.wrapping_mul(0x165667B19E3779F9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

/// Inclusive range: low + (r modulo (high - low + 1)).
pub fn between(r: u64, low: i64, high: i64) -> i64 {
    let span = (high - low + 1) as u64;
    low + (r % span) as i64
}

/// How many of n people something happens to at ppm chances per million.
pub fn chance_count(n: i64, ppm: i64, r: u64) -> i64 {
    let x = n * ppm;
    let mut result = x / 1_000_000;
    if (r % 1_000_000) < ((x % 1_000_000) as u64) {
        result += 1;
    }
    if result > n {
        n
    } else {
        result
    }
}
