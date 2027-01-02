//! Routes: the cheapest path between every pair of regions.
//!
//! Moving INTO a region costs what that region's land makes of it:
//! grass 1, forest 2, desert 2, mountain 4, and any land region
//! touching water (a coast) costs 1 whatever its kind. Water cannot be
//! crossed in S3.2; boats come in S3.2b.

use crate::land::{Kind, Region, REGIONS};

/// The cost of a boat crossing between two coast regions. High: boats
/// are slower than walking and depend on the water.
pub const BOAT_COST: i64 = 6;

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
/// every region, -1 when unreachable. `boat_adj` adds the boat
/// crossings when boats are known.
fn dijkstra(land: &[Region], src: usize, boat_adj: Option<&Vec<Vec<usize>>>) -> Vec<i64> {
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
        if let Some(adj) = boat_adj {
            for &j in &adj[i] {
                let nd = d + BOAT_COST;
                if dist[j] < 0 || nd < dist[j] {
                    dist[j] = nd;
                    heap.push(std::cmp::Reverse((nd, j)));
                }
            }
        }
    }
    dist
}

/// True when region j is a coast: land that touches water.
fn is_coast(land: &[Region], j: usize) -> bool {
    land[j].kind != Kind::Water
        && land[j]
            .neighbors
            .iter()
            .any(|&k| land[k].kind == Kind::Water)
}

/// True when coasts a and b are within three water regions of each
/// other: adjacent coasts count (gap 0), and so do coasts separated by
/// one, two or three water regions. Four or more water regions are too
/// far to paddle.
pub fn boat_linked(land: &[Region], a: usize, b: usize) -> bool {
    if a == b {
        return false;
    }
    if land[a].neighbors.contains(&b) {
        return true; // gap 0
    }
    // Breadth-first over water regions from a's water neighbours. A
    // water region at depth d holds d water regions between a and
    // whatever it touches; depth 3 is the last one that counts.
    let mut depth = vec![-1i64; REGIONS];
    let mut queue: Vec<usize> = Vec::new();
    for &w0 in &land[a].neighbors {
        if land[w0].kind == Kind::Water && depth[w0] < 0 {
            depth[w0] = 1;
            queue.push(w0);
        }
    }
    let mut head = 0;
    while head < queue.len() {
        let i = queue[head];
        head += 1;
        for &j in &land[i].neighbors {
            if land[j].kind == Kind::Water {
                if depth[j] < 0 && depth[i] < 3 {
                    depth[j] = depth[i] + 1;
                    queue.push(j);
                }
            } else if j == b {
                return true; // b touches a water region d <= 3 from a
            }
        }
    }
    false
}

/// The boat graph: for every coast region, the coast regions it can
/// reach by water of at most three regions.
pub fn boat_adjacency(land: &[Region]) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); REGIONS];
    let coast: Vec<usize> = (0..REGIONS).filter(|&i| is_coast(land, i)).collect();
    for (x, &a) in coast.iter().enumerate() {
        for &b in &coast[x + 1..] {
            if boat_linked(land, a, b) {
                adj[a].push(b);
                adj[b].push(a);
            }
        }
    }
    adj
}

/// The full route matrix: `routes[a * REGIONS + b]` is the cheapest
/// path from a to b, -1 when unreachable. Water has no routes until
/// boats exist; with boats, coast regions within three water regions
/// of each other gain a high-cost crossing.
pub fn build(land: &[Region], boats: bool) -> Vec<i64> {
    let boat_adj = if boats {
        Some(boat_adjacency(land))
    } else {
        None
    };
    let mut routes = vec![-1i64; REGIONS * REGIONS];
    for a in 0..REGIONS {
        if land[a].kind == Kind::Water {
            continue;
        }
        let dist = dijkstra(land, a, boat_adj.as_ref());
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
    const HEIGHT: i64 = 20;

    /// A 25x20 map wired like the real one, all water.
    fn wired_water() -> Vec<Region> {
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
        land
    }

    /// A 5x5 land patch in the middle: the perimeter touches water
    /// (coast), the interior does not.
    fn patch_land() -> Vec<Region> {
        let mut land = wired_water();
        let at = |x: i64, y: i64| (y * WIDTH as i64 + x) as usize;
        for y in 8..=12i64 {
            for x in 10..=14i64 {
                let i = at(x, y);
                land[i].kind = Kind::Grass;
                land[i].capacity = 200;
            }
        }
        land[at(12, 10)].kind = Kind::Mountain; // interior
        land[at(11, 10)].kind = Kind::Forest; // interior
        land[at(13, 10)].kind = Kind::Desert; // interior
        land
    }

    /// Two single-region islands in a row, separated by `gap` water
    /// regions.
    fn channel_land(gap: usize) -> Vec<Region> {
        let mut land = wired_water();
        let at = |x: i64, y: i64| (y * WIDTH as i64 + x) as usize;
        let a = at(5, 10);
        let b = at(6 + gap as i64, 10);
        land[a].kind = Kind::Grass;
        land[a].capacity = 200;
        land[b].kind = Kind::Grass;
        land[b].capacity = 200;
        land
    }

    #[test]
    fn the_cost_table_is_what_the_design_says() {
        let land = patch_land();
        let at = |x: i64, y: i64| (y * WIDTH as i64 + x) as usize;
        let routes = build(&land, false);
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
        let routes = build(&land, false);
        let water = (5 * WIDTH as i64 + 5) as usize;
        for b in 0..REGIONS {
            assert_eq!(routes[water * REGIONS + b], -1, "water row must be empty");
        }
    }

    #[test]
    fn boats_link_coasts_up_to_three_water_regions() {
        let at = |x: i64, y: i64| (y * WIDTH as i64 + x) as usize;
        for gap in 1..=3usize {
            let land = channel_land(gap);
            assert!(
                boat_linked(&land, at(5, 10), at(6 + gap as i64, 10)),
                "gap {gap} should be linkable"
            );
        }
        let land = channel_land(4);
        assert!(
            !boat_linked(&land, at(5, 10), at(10, 10)),
            "gap 4 is too far to paddle"
        );
    }

    #[test]
    fn boats_make_water_crossings_possible_and_costly() {
        let at = |x: i64, y: i64| (y * WIDTH as i64 + x) as usize;
        let land = channel_land(2);
        let a = at(5, 10);
        let b = at(8, 10);
        let without = build(&land, false);
        let with = build(&land, true);
        assert_eq!(without[a * REGIONS + b], -1, "no boats, no crossing");
        // The crossing is one boat step at the high cost.
        assert_eq!(with[a * REGIONS + b], BOAT_COST);
        // Boats never make anything worse.
        for i in 0..REGIONS {
            for j in 0..REGIONS {
                if without[i * REGIONS + j] >= 0 {
                    assert!(with[i * REGIONS + j] <= without[i * REGIONS + j]);
                }
            }
        }
    }
}
