//! S3.6: trade — groups with a surplus of a good send it along routes
//! to places that lack it, and the gains raise trust_strangers.

use nexterra_core::goods;
use nexterra_core::land::{Kind, REGIONS};
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn run(w: &mut World, weeks: usize) {
    for _ in 0..weeks {
        w.step();
    }
}

/// A coast is land that touches water, the rule the routes use.
fn is_coast(w: &World, j: usize) -> bool {
    w.land[j].kind != Kind::Water
        && w.land[j].neighbors.iter().any(|&k| w.land[k].kind == Kind::Water)
}

/// The people of the largest group working in region i, the same rule
/// the trade beat uses.
fn largest_group_people(w: &World, region: usize) -> Option<usize> {
    let mut best_n = -1i64;
    let mut best_p = usize::MAX;
    for g in &w.groups {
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

/// The standing of a good: what the deposits and the stocks hold.
fn standing_of(w: &World, g: usize) -> i64 {
    let mut s = 0i64;
    for d in w.deposits.iter() {
        s += d[g];
    }
    for st in w.stocks.iter() {
        s += st[g];
    }
    s
}

/// The forcing below changes stock totals; the ledger counts the
/// difference as less consumed, so balanced() stays true.
fn rebalance_around(w: &mut World, before: &[i64]) {
    for (idx, g) in (1..goods::N).enumerate() {
        let delta = standing_of(w, g) - before[idx];
        w.ledger.good_consumed[g] -= delta;
    }
}

/// Run until some region holds a salt surplus, force it to 500, and
/// make one reachable inland region the only one that lacks salt.
/// Natural trade keeps every lack filled to the want, so the lack is
/// forced. Runs to the trade beat. Returns (source, target).
fn trade_setup(w: &mut World) -> (usize, usize) {
    run(w, 300);
    // Sources: the regions that hold salt, most first.
    let mut order: Vec<usize> = (0..REGIONS)
        .filter(|&i| w.stocks[i][goods::SALT] > 0)
        .collect();
    order.sort_by(|&a, &b| {
        w.stocks[b][goods::SALT]
            .cmp(&w.stocks[a][goods::SALT])
            .then(a.cmp(&b))
    });
    for &i in &order {
        // The target: any reachable inland region.
        let mut best_j = usize::MAX;
        let mut best_c = i64::MAX;
        for j in 0..REGIONS {
            if j == i || is_coast(w, j) {
                continue;
            }
            let c = w.routes[i * REGIONS + j];
            if c > 0 && c <= 80 && c < best_c {
                best_c = c;
                best_j = j;
            }
        }
        if best_j == usize::MAX {
            continue;
        }
        let j = best_j;
        let before: Vec<i64> = (1..goods::N).map(|g| standing_of(w, g)).collect();
        // Force the surplus and the lack, and make j the only region
        // that lacks the good.
        w.stocks[i][goods::SALT] = 500;
        w.stocks[j][goods::SALT] = 0;
        for k in 0..REGIONS {
            if k != i && k != j && w.stocks[k][goods::SALT] < 30 {
                w.stocks[k][goods::SALT] = 30;
            }
        }
        rebalance_around(w, &before);
        // Run to the trade beat: the beat runs inside the step whose
        // tick is 2 mod 4.
        while w.tick % 4 != 2 {
            w.step();
        }
        w.step();
        return (i, j);
    }
    panic!("no reachable inland region to trade with");
}

#[test]
fn salt_surplus_reaches_an_inland_lack() {
    let mut w = World::new(2);
    let (i, j) = trade_setup(&mut w);
    // The inland lack was filled to exactly what it wanted, no more.
    assert_eq!(
        w.stocks[j][goods::SALT], 30,
        "the lack was filled to the want"
    );
    // Trade moves goods, it does not create them: the books balance.
    assert!(w.balanced(), "the books stay balanced");
    let _ = i;
}

#[test]
fn gains_raise_trust_strangers() {
    // A fresh world: no step has run, so no extraction or decay muddies
    // the beat. Force one surplus and one lack, run the trade beat
    // directly, and read the exact amounts.
    let mut w = World::new(3);
    // A source: a region with a group that can reach an inland region
    // within the travel budget.
    let mut src = usize::MAX;
    let mut dst = usize::MAX;
    'outer: for gi in 0..w.groups.len() {
        let i = w.groups[gi].region;
        for j in 0..REGIONS {
            if j == i || is_coast(&w, j) {
                continue;
            }
            let c = w.routes[i * REGIONS + j];
            if c > 0 && c <= 80 {
                src = i;
                dst = j;
                break 'outer;
            }
        }
    }
    assert_ne!(src, usize::MAX, "an inland region should be reachable");
    // Every region keeps its reserve; only src holds a surplus and only
    // dst lacks the good.
    let before_standing: Vec<i64> = (1..goods::N).map(|g| standing_of(&w, g)).collect();
    for k in 0..REGIONS {
        w.stocks[k][goods::WOOD] = 300;
        w.stocks[k][goods::SALT] = 30;
    }
    w.stocks[src][goods::SALT] = 500;
    w.stocks[dst][goods::SALT] = 0;
    rebalance_around(&mut w, &before_standing);
    let oi = largest_group_people(&w, src);
    let oj = largest_group_people(&w, dst);
    let before_o = oi.map(|p| w.dials[p].trust_strangers.value);
    let before_j = oj.map(|p| w.dials[p].trust_strangers.value);
    w.trade_step();
    // The shipment: the want was filled exactly, and the source paid it.
    assert_eq!(w.stocks[dst][goods::SALT], 30);
    assert_eq!(w.stocks[src][goods::SALT], 470);
    // The gain (30 / 8 = 3 points, within the yearly budget) raised
    // trust_strangers on both sides.
    if let (Some(p), Some(b)) = (oi, before_o) {
        assert!(
            w.dials[p].trust_strangers.value > b,
            "the sender's trust should rise"
        );
    }
    if let (Some(p), Some(b)) = (oj, before_j) {
        assert!(
            w.dials[p].trust_strangers.value > b,
            "the receiver's trust should rise"
        );
    }
    assert!(w.balanced(), "the books stay balanced");
}

#[test]
fn trade_survives_a_save_roundtrip() {
    let mut a = World::new(4);
    run(&mut a, 400);
    let path = std::env::temp_dir().join("s3_trade_roundtrip.nt");
    save(&a, &path).expect("save");
    let mut b = load(&path).expect("load");
    assert_eq!(a.stocks, b.stocks, "stocks survive the roundtrip");
    for p in 0..a.dials.len() {
        assert_eq!(
            a.dials[p].trust_strangers.value,
            b.dials[p].trust_strangers.value,
            "trust survives the roundtrip"
        );
    }
    // And the worlds continue identically.
    run(&mut a, 50);
    run(&mut b, 50);
    assert_eq!(a.hash(), b.hash(), "the loaded world continues identically");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn no_surplus_means_no_trade() {
    // A fresh world holds no stock at all: nothing is a surplus, so
    // nothing moves.
    let mut w = World::new(5);
    let before = w.stocks.clone();
    w.trade_step();
    assert_eq!(w.stocks, before, "no surplus, no shipment");
    // At the reserve there is still no surplus, and nothing moves.
    for k in 0..REGIONS {
        w.stocks[k][goods::WOOD] = 300;
        w.stocks[k][goods::SALT] = 150;
    }
    let at_reserve = w.stocks.clone();
    w.trade_step();
    assert_eq!(w.stocks, at_reserve, "the reserve is not a surplus");
}