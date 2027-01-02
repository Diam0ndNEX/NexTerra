// S6.1/S6.2: beliefs differ by dials, religions grow, and the save
// round-trips beliefs, religions and legends.
use nexterra_core::beliefs::explain;
use nexterra_core::dials::Dials;
use nexterra_core::events::EV_FAMINE;
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn years(w: &mut World, n: u64) {
    for _ in 0..n {
        for _ in 0..52 {
            w.step();
        }
    }
}

#[test]
fn two_peoples_explain_one_event_differently() {
    // The S6.1 done-when, at the unit level: the same event, two
    // peoples with different dials, two different explanations.
    let mut afraid = Dials::new(1);
    afraid.trust_strangers.value = 100;
    afraid.courage.value = 100;
    let mut brave = Dials::new(1);
    brave.trust_strangers.value = 800;
    brave.courage.value = 800;
    let a = explain(&afraid, 500, false, 0, EV_FAMINE, 1, 7, 100, 600);
    let b = explain(&brave, 500, false, 0, EV_FAMINE, 1, 7, 100, 600);
    assert_ne!(
        a.kind, b.kind,
        "the same event must be explained differently"
    );
    // And the explanation names an actor and a want.
    assert!(a.actor >= -2 && b.actor >= -2);
    assert!(a.want >= 0 && a.want <= 3);
}

#[test]
fn beliefs_form_and_stay_deterministic() {
    let mut a = World::new(5);
    let mut b = World::new(5);
    years(&mut a, 300);
    years(&mut b, 300);
    // Someone believes something after 300 years of hardship.
    let total: usize = a.beliefs.iter().map(|bank| bank.items.len()).sum();
    assert!(total > 0, "beliefs must form from unusual events");
    // Two identical worlds hold the same beliefs.
    for (x, y) in a.beliefs.iter().zip(b.beliefs.iter()) {
        assert_eq!(x.items.len(), y.items.len());
        for (bx, by) in x.items.iter().zip(y.items.iter()) {
            assert_eq!(bx.kind, by.kind);
            assert_eq!(bx.actor, by.actor);
            assert_eq!(bx.want, by.want);
            assert_eq!(bx.year, by.year);
            assert_eq!(bx.strength, by.strength);
            assert_eq!(bx.event_id, by.event_id);
        }
    }
}

#[test]
fn religions_grow_from_shared_beliefs() {
    // Across three seeds and 600 years, at least one religion forms.
    let mut found = 0;
    for seed in [5u64, 7, 9] {
        let mut w = World::new(seed);
        years(&mut w, 600);
        for r in w.religions.iter() {
            if let Some(r) = r {
                assert!(r.faith >= 1);
                assert!(r.taboo >= 1 && r.taboo <= 3);
                assert!(r.feast >= 0 && r.feast <= 51);
                found += 1;
            }
        }
    }
    assert!(found >= 1, "a religion must grow from shared beliefs");
}

#[test]
fn save_roundtrips_beliefs_religions_and_legends() {
    let mut w = World::new(5);
    years(&mut w, 250);
    let dir = std::env::temp_dir().join("nexterra_s6_roundtrip.txt");
    save(&w, &dir).expect("save");
    let l = load(&dir).expect("load");
    assert_eq!(w.hash(), l.hash(), "the loaded world must be identical");
    assert_eq!(w.beliefs.len(), l.beliefs.len());
    assert_eq!(w.religions.len(), l.religions.len());
    assert_eq!(w.myths.len(), l.myths.len());
    for (x, y) in w.beliefs.iter().zip(l.beliefs.iter()) {
        assert_eq!(x.items.len(), y.items.len());
    }
    for (x, y) in w.myths.iter().zip(l.myths.iter()) {
        assert_eq!(x.items.len(), y.items.len());
    }
    let _ = std::fs::remove_file(&dir);
}
