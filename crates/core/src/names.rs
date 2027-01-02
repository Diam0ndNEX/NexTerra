//! Generated tribe names: two or three syllables from fixed tables,
//! drawn from the world seed, so the same seed always names the same
//! tribes and different seeds name them differently.

use crate::rng::draw;

/// The stream number for name draws. Streams 1 to 3 belong to the land.
const NAME_STREAM: u64 = 900;

const STARTS: [&str; 12] = [
    "ka", "to", "mi", "ru", "sha", "de", "vi", "lo", "ta", "zu", "ne", "ga",
];
const MIDS: [&str; 10] = ["ra", "ni", "su", "ko", "da", "le", "ba", "ri", "mo", "se"];
const ENDS: [&str; 10] = ["na", "th", "el", "or", "as", "im", "ur", "en", "al", "os"];

/// The name of the people with the given index in a world of the seed.
pub fn tribe_name(seed: u64, index: usize) -> String {
    let mut out = String::new();
    let first = draw(seed, NAME_STREAM, index as u64, 0) % 12;
    push_part(&mut out, STARTS[first as usize]);
    // Two syllables most of the time, three sometimes.
    let mid = draw(seed, NAME_STREAM, index as u64, 1) % 10;
    push_part(&mut out, MIDS[mid as usize]);
    let three = draw(seed, NAME_STREAM, index as u64, 2) % 4 == 0;
    if three {
        let end = draw(seed, NAME_STREAM, index as u64, 3) % 10;
        push_part(&mut out, ENDS[end as usize]);
    }
    out
}

/// Append one table entry with its first letter capitalised.
fn push_part(out: &mut String, part: &str) {
    let mut chars = part.chars();
    if let Some(c) = chars.next() {
        out.push(c.to_ascii_uppercase());
    }
    out.push_str(chars.as_str());
}

/// S7.3: the name of a person: two syllables, drawn from the same
/// tables, so the same family and member always share a name.
pub fn person_name(seed: u64, family: usize, member: usize) -> String {
    let stream = family as u64 * 8 + member as u64;
    let mut out = String::new();
    let first = draw(seed, 901, stream, 0) % 12;
    push_part(&mut out, STARTS[first as usize]);
    let mid = draw(seed, 901, stream, 1) % 10;
    push_part(&mut out, MIDS[mid as usize]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_names_the_same_tribes() {
        assert_eq!(tribe_name(7, 0), tribe_name(7, 0));
        assert_eq!(tribe_name(7, 29), tribe_name(7, 29));
    }

    #[test]
    fn different_seeds_name_differently() {
        // Over 30 indices, at least one name must differ between seeds.
        let mut differs = false;
        for i in 0..30 {
            if tribe_name(1, i) != tribe_name(2, i) {
                differs = true;
                break;
            }
        }
        assert!(differs, "seeds 1 and 2 name every tribe alike");
    }

    #[test]
    fn names_have_no_spaces_and_are_not_empty() {
        for seed in [1, 2, 3, 4] {
            for i in 0..30 {
                let n = tribe_name(seed, i);
                assert!(!n.is_empty());
                assert!(!n.contains(' '), "name has a space: {n}");
                assert!(n.len() >= 4, "name too short: {n}");
            }
        }
    }
}
