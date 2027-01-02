// S5.2: split time — two copies from the same week, on two cores.
use nexterra_core::god::{GodAction, GOD_DROUGHT, GOD_PLAGUE};
use nexterra_core::world::World;

fn split_run(seed: u64, at: u64, total: u64, gods: Vec<GodAction>) -> (u64, u64) {
    let mut base = World::new(seed);
    for _ in 0..at {
        for _ in 0..52 {
            base.step();
        }
    }
    let mut a = base.clone();
    let mut b = base.clone();
    b.god_actions = gods;
    let (ha, a, hb, b) = std::thread::scope(|s| {
        let ta = s.spawn(move || {
            for _ in 0..(total - at) {
                for _ in 0..52 {
                    a.step();
                }
            }
            a
        });
        let tb = s.spawn(move || {
            for _ in 0..(total - at) {
                for _ in 0..52 {
                    b.step();
                }
            }
            b
        });
        let a = ta.join().unwrap();
        let b = tb.join().unwrap();
        (a.hash(), a, b.hash(), b)
    });
    let _ = (a, b);
    (ha, hb)
}

#[test]
fn without_an_action_both_copies_are_identical() {
    let (ha, hb) = split_run(1, 60, 120, Vec::new());
    assert_eq!(ha, hb);
}

#[test]
fn with_an_action_the_histories_diverge() {
    // A plague that kills adults, plus a drought: the histories must
    // part ways.
    let (ha, hb) = split_run(
        1,
        60,
        120,
        vec![
            GodAction { week: 60 * 52 + 100, kind: GOD_PLAGUE, region: -1, people: -1 },
            GodAction { week: 60 * 52 + 200, kind: GOD_DROUGHT, region: -1, people: -1 },
        ],
    );
    assert_ne!(ha, hb);
}

#[test]
fn the_split_is_deterministic() {
    let gods = vec![GodAction { week: 3200, kind: GOD_PLAGUE, region: -1, people: -1 }];
    let (ha1, hb1) = split_run(2, 60, 120, gods.clone());
    let (ha2, hb2) = split_run(2, 60, 120, gods);
    assert_eq!(ha1, ha2);
    assert_eq!(hb1, hb2);
}