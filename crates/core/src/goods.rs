//! Goods: the six goods of stage 3, one ledger each, and the fixed
//! deposits every region holds.
//!
//! Index 0 (food) keeps the stage-1 food ledger: food grows as wild
//! capacity and lives in band stores. The other five are region goods:
//! fixed deposits in the ground, extracted into regional stocks by the
//! work done there, and spent from those stocks. Nothing appears or
//! vanishes without the ledger counting it.

use crate::land::Kind;

/// The six goods, by index.
pub const GOODS: [&str; 6] = ["food", "wood", "stone", "salt", "metal", "luxuries"];
pub const WOOD: usize = 1;
pub const STONE: usize = 2;
pub const SALT: usize = 3;
pub const METAL: usize = 4;
pub const LUXURIES: usize = 5;

/// The number of goods.
pub const N: usize = 6;

/// The fixed deposit of a region, by its kind. Forests hold wood,
/// mountains stone, metal and rare luxuries, any coast holds salt, and
/// open ground and water hold nothing but wild food.
pub fn deposit_of(kind: Kind, coastal: bool) -> [i64; N] {
    let mut d = [0i64; N];
    match kind {
        Kind::Forest => d[WOOD] = 4000,
        Kind::Mountain => {
            d[STONE] = 4000;
            d[METAL] = 800;
            d[LUXURIES] = 200;
        }
        _ => {}
    }
    if coastal && kind != Kind::Water {
        d[SALT] = 1500;
    }
    d
}

/// One goods line for the save file: six numbers, food first.
pub fn line(v: &[i64; N]) -> String {
    format!(
        "{} {} {} {} {} {}\n",
        v[0], v[1], v[2], v[3], v[4], v[5]
    )
}