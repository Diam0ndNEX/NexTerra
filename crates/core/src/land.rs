//! The land: a 25x20 hex grid of regions, each with a kind and a food capacity.

use crate::rng::{between, draw};

pub const WIDTH: usize = 25;
pub const HEIGHT: usize = 20;
pub const REGIONS: usize = WIDTH * HEIGHT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Water,
    Desert,
    Grass,
    Forest,
    Mountain,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Region {
    pub kind: Kind,
    pub capacity: i64,
    pub neighbors: Vec<usize>,
}

/// Six hex neighbours of region i, outside the map left out, sorted ascending.
fn neighbors_of(i: usize) -> Vec<usize> {
    let x = i % WIDTH;
    let y = i / WIDTH;
    let s: i64 = if y % 2 == 0 { -1 } else { 1 };
    let mut out = Vec::new();
    let mut push = |nx: i64, ny: i64| {
        if nx >= 0 && nx < WIDTH as i64 && ny >= 0 && ny < HEIGHT as i64 {
            out.push((ny * WIDTH as i64 + nx) as usize);
        }
    };
    push((x as i64) - 1, y as i64);
    push((x as i64) + 1, y as i64);
    push(x as i64, (y as i64) - 1);
    push(x as i64, (y as i64) + 1);
    push((x as i64) + s, (y as i64) - 1);
    push((x as i64) + s, (y as i64) + 1);
    out.sort_unstable();
    out
}

/// Smoothed noise for one stream: raw values, then three averaging rounds.
fn noise(seed: u64, stream: u64, neighbors: &[Vec<usize>]) -> Vec<i64> {
    let mut value: Vec<i64> = (0..REGIONS)
        .map(|i| between(draw(seed, stream, 0, i as u64), 0, 1000))
        .collect();
    for _ in 0..3 {
        let mut new = vec![0i64; REGIONS];
        for i in 0..REGIONS {
            let mut sum = value[i];
            for &j in &neighbors[i] {
                sum += value[j];
            }
            new[i] = sum / (1 + neighbors[i].len() as i64);
        }
        value = new;
    }
    value
}

/// Rank every region 0..1000 by (value, region number).
fn rank(values: &[i64]) -> Vec<i64> {
    let mut order: Vec<usize> = (0..REGIONS).collect();
    order.sort_by(|&a, &b| values[a].cmp(&values[b]).then(a.cmp(&b)));
    let mut ranks = vec![0i64; REGIONS];
    for (p, &i) in order.iter().enumerate() {
        ranks[i] = (p as i64) * 1000 / REGIONS as i64;
    }
    ranks
}

pub fn generate(seed: u64) -> Vec<Region> {
    let neighbors: Vec<Vec<usize>> = (0..REGIONS).map(neighbors_of).collect();
    let height = rank(&noise(seed, 1, &neighbors));
    let moisture = rank(&noise(seed, 2, &neighbors));
    (0..REGIONS)
        .map(|i| {
            let kind = if height[i] < 300 {
                Kind::Water
            } else if height[i] >= 880 {
                Kind::Mountain
            } else if moisture[i] < 200 {
                Kind::Desert
            } else if moisture[i] < 600 {
                Kind::Grass
            } else {
                Kind::Forest
            };
            let (lo, hi) = match kind {
                Kind::Water => (0, 0),
                Kind::Desert => (20, 60),
                Kind::Mountain => (30, 90),
                Kind::Grass => (150, 300),
                Kind::Forest => (200, 400),
            };
            let capacity = between(draw(seed, 3, 0, i as u64), lo, hi);
            Region {
                kind,
                capacity,
                neighbors: neighbors[i].clone(),
            }
        })
        .collect()
}
