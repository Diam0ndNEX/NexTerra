//! S3.3: goods — six goods, one ledger each, fixed deposits in the
//! ground, extraction by work, hearth burn from stocks.

use nexterra_core::goods::{self, GOODS};
use nexterra_core::land::Kind;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("nexterra_s3_3_{name}.nex"));
    p
}

#[test]
fn every_region_holds_its_fixed_deposit() {
    let w = World::new(1);
    for i in 0..nexterra_core::land::REGIONS {
        let r = &w.land[i];
        let coastal = r.kind != Kind::Water
            && r.neighbors.iter().any(|&k| w.land[k].kind == Kind::Water);
        let expect = goods::deposit_of(r.kind, coastal);
        assert_eq!(w.deposits[i], expect, "region {i} deposit");
        assert_eq!(w.stocks[i], [0i64; goods::N], "region {i} starts empty");
    }
    // The ledger starts with the sum of all deposits.
    let mut total = [0i64; goods::N];
    for d in w.deposits.iter() {
        for g in 0..goods::N {
            total[g] += d[g];
        }
    }
    assert_eq!(w.ledger.good_start, total);
    // Forests exist on a real map and hold wood; mountains exist and
    // hold stone.
    assert!(w.land.iter().any(|r| r.kind == Kind::Forest));
    assert!(w.land.iter().any(|r| r.kind == Kind::Mountain));
    assert!(total[goods::WOOD] > 0);
    assert!(total[goods::STONE] > 0);
    assert_eq!(GOODS.len(), 6);
}

#[test]
fn work_extracts_and_the_ledger_counts() {
    let mut w = World::new(1);
    let wood_before = w.ledger.good_produced[goods::WOOD];
    for _ in 0..52 {
        w.step();
    }
    // A year of hunters and gatherers has extracted wood.
    assert!(w.ledger.good_produced[goods::WOOD] > wood_before);
    // The books balance: deposits plus stocks equals the start minus
    // what spent, for every good.
    assert!(w.balanced(), "books unbalanced after a year of goods");
    // Salt is extracted only on coasts; on a real map some coast home
    // exists or none does, but the invariant holds either way.
    assert!(w.ledger.good_produced[goods::SALT] >= 0);
}

#[test]
fn hearths_burn_wood_from_stocks() {
    let mut w = World::new(2);
    for _ in 0..52 * 3 {
        w.step();
    }
    // Three years of hearths have burned wood, and the books still
    // balance.
    assert!(w.ledger.good_consumed[goods::WOOD] > 0);
    assert!(w.balanced(), "books unbalanced after hearth burn");
    // Wood stocks never go negative anywhere.
    for s in w.stocks.iter() {
        assert!(s[goods::WOOD] >= 0);
    }
}

#[test]
fn deposits_and_stocks_survive_a_save_roundtrip() {
    let p = scratch("roundtrip");
    let mut a = World::new(3);
    for _ in 0..52 {
        a.step();
    }
    save(&a, &p).unwrap();
    let b = load(&p).unwrap();
    assert_eq!(a.deposits, b.deposits);
    assert_eq!(a.stocks, b.stocks);
    assert_eq!(a, b);
    assert!(b.balanced());
    std::fs::remove_file(&p).ok();
}

#[test]
fn five_hundred_twenty_weeks_stay_balanced() {
    let mut w = World::new(4);
    for _ in 0..520 {
        w.step();
    }
    assert!(w.balanced(), "books unbalanced after 520 weeks");
}