//! Routes: the cheapest path between every pair of regions.
//!
//! Moving INTO a region costs what that region's land makes of it:
//! grass 1, forest 2, desert 2, mountain 4, and any land region
//! touching water (a coast) costs 1 whatever its kind. Water cannot be
//! crossed in S3.2; boats come in S3.2b.

use crate::land::{Kind, Region, REGIONS};

/// The cost of moving into region j, or -1 when j cannot be entered.
fn enter_cost(land: &[Region], j: usize) -> i64 {
    let r = &land[j];
    if r.kind == Kind::Water {
        return -1; // no boats yet
    }
    // Coasts: shoreline travel is easy whatever the kind.
    if r.neighbors.iter().any(|&k| land[k].kind == Kind::Water) {
        return 1;
    }
    match r.kind {
        Kind::Grass => 1,
        Kind::Forest => 2,
        Kind::Desert => 2,
        Kind::Mountain => 4,
        Kind::Water => -1,
    }
}

/// Dijkstra from one region over the hex grid. Returns the cost to
/// every region, -1 when unreachable.
fn dijkstra(land: &[Region], src: usize) -> Vec<i64> {
    let mut dist = vec![-1i64; REGIONS];
    dist[src] = 0;
    let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(i64, usize)>> =
        std::collections::BinaryHeap::new();
    heap.push(std::cmp::Reverse((0, src)));
    while let Some(std::cmp::Reverse((d, i))) = heap.pop() {
        if dist[i] >= 0 && d > dist[i] {
            continue; // a stale heap entry
        }
        for &j in &land[i].neighbors {
            let c = enter_cost(land, j);
            if c < 0 {
                continue;
            }
            let nd = d + c;
            if dist[j] < 0 || nd < dist[j] {
                dist[j] = nd;
                heap.push(std::cmp::Reverse((nd, j)));
            }
        }
    }
    dist
}

/// The full route matrix: `routes[a * REGIONS + b]` is the cheapest
/// path from a to b, -1 when unreachable. Water has no routes until
/// boats exist.
pub fn build(land: &[Region]) -> Vec<i64> {
    let mut routes = vec![-1i64; REGIONS * REGIONS];
    for a in 0..REGIONS {
        if land[a].kind == Kind::Water {
            continue;
        }
        let dist = dijkstra(land, a);
        let base = a * REGIONS;
        for b in 0..REGIONS {
            routes[base + b] = dist[b];
        }
    }
    routes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::WIDTH;

    /// A 25x20 map wired like the real one, then a 5x5 land patch in
    /// the middle: the perimeter touches water (coast), the interior
    /// does not.
    fn patch_land() -> Vec<Region> {
        let mut land: Vec<Region> = (0..REGIONS)
            .map(|_| Region {
                kind: Kind::Water,
                capacity: 0,
                neighbors: Vec::new(),
            })
            .collect();
        for i in 0..REGIONS {
            let x = i % WIDTH;
            let y = i / WIDTH;
            let s: i64 = if y % 2 == 0 { -1 } else { 1 };
            let mut nb = Vec::new();
            for (nx, ny) in [
                (x as i64 - 1, y as i64),
                (x as i64 + 1, y as i64),
                (x as i64, (y as i64) - 1),
                (x as i64, (y as i64) + 1),
                ((x as i64) + s, (y as i64) - 1),
                ((x as i64) + s, (y as i64) + 1),
            ] {
                if nx >= 0 && nx < WIDTH as i64 && ny >= 0 && ny < HEIGHT {
                    nb.push((ny * WIDTH as i64 + nx) as usize);
                }
            }
            nb.sort_unstable();
            land[i].neighbors = nb;
        }
        // The 5x5 patch around (x=12, y=10): grass first, then the
        // kinds the tests name.
        for y in 8..=12i64 {
            for x in 10..=14i64 {
                let i = (y * WIDTH as i64 + x) as usize;
                land[i].kind = Kind::Grass;
                land[i].capacity = 200;
            }
        }
        let at = |x: i64, y: i64| (y * WIDTH as i64 + x) as usize;
        land[at(12, 10)].kind = Kind::Mountain; // interior
        land[at(11, 10)].kind = Kind::Forest; // interior
        land[at(13, 10)].kind = Kind::Desert; // interior
        land[at(12, 9)].kind = Kind::Grass; // interior
        land[at(12, 11)].kind = Kind::Grass; // interior
        land
    }
    const HEIGHT: i64 = 20;

    #[test]
    fn the_cost_table_is_what_the_design_says() {
        let land = patch_land();
        let at = |x: i64, y: i64| (y * WIDTH as i64 + x) as usize;
        let routes = build(&land);
        let from = at(10, 10);
        // The path (10,10)->(11,10)->(12,10) enters a forest (2) then a
        // mountain (4): six in all.
        assert_eq!(routes[from * REGIONS + at(12, 10)], 6);
        // Direct one-step costs from the patch edge:
        // (11,10) forest interior from (10,10): cost 2.
        assert_eq!(routes[from * REGIONS + at(11, 10)], 2);
        // A perimeter region is a coast: entering costs 1.
        assert_eq!(routes[from * REGIONS + at(10, 9)], 1);
        // Water is unreachable.
        assert_eq!(routes[from * REGIONS + at(20, 10)], -1);
    }

    #[test]
    fn water_has_no_routes() {
        let land = patch_land();
        let routes = build(&land);
        let water = (5 * WIDTH as i64 + 5) as usize;
        for b in 0..REGIONS {
            assert_eq!(routes[water * REGIONS + b], -1, "water row must be empty");
        }
    }
}