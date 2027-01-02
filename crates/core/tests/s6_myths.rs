// S6.3: legends grow from memories, banks keep the twelve strongest,
// and a legend that is no longer true can start a war.
use nexterra_core::events::EV_LEGEND_WAR;
use nexterra_core::myths::{mutate, Myth, MythBank, MAX_MYTHS};
use nexterra_core::world::World;

fn years(w: &mut World, n: u64) {
    for _ in 0..n {
        for _ in 0..52 {
            w.step();
        }
    }
}

fn myth(kind: i64, place: usize, strength: i64) -> Myth {
    Myth {
        kind,
        origin_year: 10,
        recorded_year: 20,
        magnitude: 300,
        villain: -1,
        place,
        true_place: place,
        strength,
    }
}

#[test]
fn a_memory_passing_into_legend_grows() {
    // The telling grows: bigger numbers than what happened.
    let m = mutate(9, 2, 7, 10, 150, 5, &[4, 6], 3, 20);
    assert!(m.magnitude > 150, "the telling must grow: {}", m.magnitude);
    assert_eq!(m.true_place, 5);
    assert!(m.place == 5 || m.place == 4 || m.place == 6);
    // The same seed tells the same legend.
    let m2 = mutate(9, 2, 7, 10, 150, 5, &[4, 6], 3, 20);
    assert_eq!(m.magnitude, m2.magnitude);
    assert_eq!(m.villain, m2.villain);
    assert_eq!(m.place, m2.place);
}

#[test]
fn the_bank_keeps_the_twelve_strongest() {
    let mut bank = MythBank::new();
    for i in 0..15 {
        bank.remember(myth(1 + (i % 6), i as usize, 100 + i * 10));
    }
    assert!(bank.items.len() <= MAX_MYTHS);
    // Strongest first.
    for w in bank.items.windows(2) {
        assert!(w[0].strength >= w[1].strength);
    }
    // One legend per kind at one place: a stronger telling replaces.
    let mut bank2 = MythBank::new();
    let mut m = myth(3, 7, 200);
    bank2.remember(m);
    m.magnitude = 900;
    m.strength = 500;
    bank2.remember(m);
    assert_eq!(bank2.items.len(), 1);
    assert_eq!(bank2.items[0].magnitude, 900);
}

#[test]
fn legends_form_from_fading_memories() {
    let mut found = 0;
    for seed in [5u64, 7, 9] {
        let mut w = World::new(seed);
        years(&mut w, 600);
        for bank in w.myths.iter() {
            for m in &bank.items {
                assert!(m.strength >= 1 && m.strength <= 1000);
                assert!(m.magnitude >= 1 && m.magnitude <= 1000);
                found += 1;
            }
        }
    }
    assert!(found >= 1, "legends must form from fading memories");
}

#[test]
fn one_war_in_ten_worlds_is_caused_by_a_legend() {
    // The S6.3 done-when: at least one war in ten worlds is caused by
    // a legend that is no longer true.
    let mut worlds_with_legend_war = 0;
    for seed in 1..=10u64 {
        let mut w = World::new(seed);
        years(&mut w, 500);
        let legend_wars = w
            .events
            .events
            .iter()
            .filter(|e| e.kind == EV_LEGEND_WAR)
            .count();
        if legend_wars > 0 {
            worlds_with_legend_war += 1;
        }
    }
    assert!(
        worlds_with_legend_war >= 1,
        "no legend war in ten worlds; the done-when demands at least one"
    );
}
