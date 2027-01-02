//! S3.4 knowledge: about forty discoveries in a text file, each with
//! needs — earlier discoveries, land, people. Every people holds a
//! skill from 0 to 1000 per discovery. It grows with use and contact
//! and shrinks when few people practise it. A skill that reaches its
//! top is a discovery made.

/// The land need of a discovery.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LandReq {
    None,
    Forest,
    Mountain,
    Grass,
    Desert,
    Coast,
    /// The home sits on a land mass of fewer than thirty regions.
    Island,
}

/// The work that practises a discovery.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorkReq {
    None,
    Hunter,
    Gatherer,
    /// S3.5: the discovery belongs to farmers.
    Farmer,
    Both,
}

/// One discovery, exactly as the text file defines it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Discovery {
    pub id: usize,
    pub name: String,
    pub prereqs: Vec<usize>,
    pub land: LandReq,
    pub work: WorkReq,
    pub min_people: i64,
}

/// The number of discoveries. The file holds exactly this many.
pub const N: usize = 40;
/// The id of the fire discovery: the first of the tree, no needs.
pub const FIRE: usize = 0;
/// The id of the stone tools discovery: needs fire.
pub const STONE_TOOLS: usize = 1;
/// The id of the boats discovery: island peoples' way across water.
/// S3.2b gave island peoples boats as a plain rule; the knowledge
/// system now owns the discovery, and this is its first entry.
pub const BOATS: usize = 17;
/// The id of the planting discovery: the entry to farming (S3.5).
pub const PLANTING: usize = 22;
/// The ids of the farming upgrades: each one any people farming a
/// region has made raises that region's capacity by five more, up to
/// twenty in all (S3.5).
pub const IRRIGATION: usize = 23;
pub const GRAIN_STORE: usize = 24;
pub const PLOUGH: usize = 25;

/// Skill rates per week.
pub const USE_RATE: i32 = 3;
pub const CONTACT_RATE: i32 = 5;
pub const DECAY_RATE: i32 = 2;
/// Fewer adults than this and a people no longer practises anything:
/// its skills shrink.
pub const PRACTICE_MIN: i64 = 5;

const TEXT: &str = include_str!("../data/discoveries.txt");

/// Parse the discovery file. A malformed line panics: the file is part
/// of the program, and a malformed line is a mistake made at build
/// time, not at run time.
pub fn table() -> Vec<Discovery> {
    let mut out = Vec::new();
    for line in TEXT.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('|').collect();
        assert_eq!(f.len(), 6, "malformed discovery line: {line}");
        let id: usize = f[0].parse().expect("discovery id");
        let prereqs: Vec<usize> = if f[2].is_empty() {
            Vec::new()
        } else {
            f[2].split(',')
                .map(|p| p.parse().expect("prerequisite id"))
                .collect()
        };
        let land = match f[3] {
            "none" => LandReq::None,
            "forest" => LandReq::Forest,
            "mountain" => LandReq::Mountain,
            "grass" => LandReq::Grass,
            "desert" => LandReq::Desert,
            "coast" => LandReq::Coast,
            "island" => LandReq::Island,
            other => panic!("unknown land need {other} in {line}"),
        };
        let work = match f[4] {
            "h" => WorkReq::Hunter,
            "g" => WorkReq::Gatherer,
            "f" => WorkReq::Farmer,
            "b" => WorkReq::Both,
            other => panic!("unknown work {other} in {line}"),
        };
        let min_people: i64 = f[5].parse().expect("min_people");
        out.push(Discovery {
            id,
            name: f[1].to_string(),
            prereqs,
            land,
            work,
            min_people,
        });
    }
    assert_eq!(
        out.len(),
        N,
        "the discovery file must hold exactly {N} lines"
    );
    out
}

/// One skills line for the save file: every skill of one people.
pub fn line(v: &[i16; N]) -> String {
    let mut s = String::with_capacity(N * 5);
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&x.to_string());
    }
    s.push('\n');
    s
}

/// One made line for the save file: every made flag of one people.
pub fn made_line(v: &[bool; N]) -> String {
    let mut s = String::with_capacity(N * 2);
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push(if *x { '1' } else { '0' });
    }
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_parses_into_a_clean_tree() {
        let t = table();
        assert_eq!(t.len(), N);
        for d in t.iter() {
            assert_eq!(d.id, t.iter().position(|x| x.id == d.id).unwrap());
            assert!(!d.name.is_empty());
            for &p in &d.prereqs {
                assert!(p < d.id, "{} needs {} which comes later", d.name, p);
            }
        }
        assert_eq!(t[BOATS].name, "boats");
        assert_eq!(t[BOATS].land, LandReq::Island);
    }
}
