// S5.3: the story finder.
use nexterra_core::stories::{find_stories, story_name, STORY_N, STORY_RISE_FALL};
use nexterra_core::world::World;

fn world_at(seed: u64, years: u64) -> World {
    let mut w = World::new(seed);
    for _ in 0..years {
        for _ in 0..52 {
            w.step();
        }
    }
    w
}

#[test]
fn stories_have_shape() {
    let w = world_at(1, 300);
    let found = find_stories(&w);
    assert!(!found.is_empty(), "a 300-year world should tell stories");
    for s in &found {
        assert!((1..=STORY_N).contains(&s.kind));
        assert_eq!(s.sentences.len(), 2);
        assert!(!s.sentences[0].is_empty());
        assert!(!s.sentences[1].is_empty());
        // A story names a kind.
        let name = story_name(s.kind);
        assert!(!name.is_empty());
    }
}

#[test]
fn stories_are_sorted_and_unique_per_place() {
    let w = world_at(1, 400);
    let found = find_stories(&w);
    // Sorted by score, descending.
    for pair in found.windows(2) {
        assert!(pair[0].score >= pair[1].score);
    }
    // One story per kind at each place.
    for i in 0..found.len() {
        for j in i + 1..found.len() {
            if found[i].kind == found[j].kind && found[i].place == found[j].place {
                panic!("two stories of the same kind at place {}", found[i].place);
            }
        }
    }
}

#[test]
fn the_top_ten_are_the_strongest() {
    let w = world_at(3, 500);
    let found = find_stories(&w);
    let top: Vec<i64> = found.iter().take(10).map(|s| s.score).collect();
    for pair in top.windows(2) {
        assert!(pair[0] >= pair[1]);
    }
    // The kinds are the six the stage names.
    let kinds: Vec<i64> = found.iter().map(|s| s.kind).collect();
    assert!(kinds.iter().all(|k| (1..=STORY_N).contains(k)));
    let _ = STORY_RISE_FALL;
}

#[test]
fn a_short_world_tells_few_or_no_stories() {
    let w = world_at(7, 40);
    let found = find_stories(&w);
    // No assertion on the count: early years are quiet. What matters
    // is that the finder never panics on a young world.
    let _ = found.len();
}