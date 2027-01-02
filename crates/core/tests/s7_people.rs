// S7.1-S7.4: the people on demand: the same click gives the same
// person, families live on once seen, a century of a family matches
// the event log, and the save round-trips the people.
use nexterra_core::save::{load, save};
use nexterra_core::world::World;

fn run_watch(w: &mut World, years: u64) {
    for _ in 1..=years {
        for _ in 0..52 {
            w.step();
        }
        let now = w.year() as i64;
        for g in w.groups.iter() {
            let (ch, ad, ol) = (g.band.children, g.band.adults, g.band.old);
            w.people.see(w.seed, g.people_id, g.region, now, ch, ad, ol);
        }
    }
}

// S7.3: the same seed and the same click give the same person.
#[test]
fn the_same_click_gives_the_same_person() {
    let mut a = World::new(3);
    let mut b = World::new(3);
    run_watch(&mut a, 60);
    run_watch(&mut b, 60);
    assert!(!a.people.families.is_empty(), "families should form");
    assert_eq!(a.people.families.len(), b.people.families.len());
    for i in 0..a.people.families.len() {
        let f = &a.people.families[i];
        let g = &b.people.families[i];
        assert_eq!(f.id, g.id);
        assert_eq!(f.people_id, g.people_id);
        assert_eq!(f.region, g.region);
        assert_eq!(f.members, g.members);
        for &m in f.members.iter() {
            let p = &a.people.persons[m];
            let q = &b.people.persons[m];
            assert_eq!(p.name, q.name, "names must be deterministic");
            assert_eq!(p.birth_year, q.birth_year);
            assert_eq!(p.role, q.role);
            assert_eq!(p.alive, q.alive);
        }
    }
}

// S7.3: once seen, a family lives on: it is still there after a century.
#[test]
fn a_family_lives_on_once_seen() {
    let mut w = World::new(3);
    run_watch(&mut w, 40);
    let n_fam = w.people.families.len();
    let n_per = w.people.persons.len();
    assert!(n_fam > 0 && n_per > 0);
    // Keep watching: families may grow, but never vanish.
    for _ in 0..6 {
        for _ in 0..52 {
            w.step();
        }
        let now = w.year() as i64;
        for g in w.groups.iter() {
            let (ch, ad, ol) = (g.band.children, g.band.adults, g.band.old);
            w.people.see(w.seed, g.people_id, g.region, now, ch, ad, ol);
        }
    }
    assert!(
        w.people.families.len() >= n_fam,
        "families must not vanish once seen"
    );
    assert!(w.people.persons.len() >= n_per, "people must not vanish");
    // Every person belongs to a family that exists.
    for p in w.people.persons.iter() {
        assert!(p.family < w.people.families.len());
        assert!(w.people.families[p.family].members.contains(&p.id));
    }
}

// S7 done-when: follow one family through a city for a century, and
// it matches the event log: every death names the event that took them.
#[test]
fn a_century_of_a_family_matches_the_event_log() {
    let mut w = World::new(3);
    run_watch(&mut w, 200);
    let dead: Vec<&nexterra_core::persons::Person> = w
        .people
        .persons
        .iter()
        .filter(|p| !p.alive)
        .collect();
    assert!(!dead.is_empty(), "deaths should happen over 200 years");
    for p in dead {
        let e = w
            .events
            .events
            .iter()
            .find(|e| e.id == p.death_event)
            .unwrap_or_else(|| panic!("death of {} names no event", p.name));
        assert_eq!(e.year, p.death_year, "the death year must match");
        assert_eq!(e.place as usize, p.region, "the region must match");
        // The event must be one that can take a life.
        use nexterra_core::events::{
            EV_CONQUEST, EV_DEATH_SPIKE, EV_FAMINE, EV_LEGEND_WAR, EV_PLAGUE, EV_WAR,
        };
        assert!(
            matches!(
                e.kind,
                EV_WAR | EV_CONQUEST | EV_FAMINE | EV_PLAGUE | EV_DEATH_SPIKE | EV_LEGEND_WAR
            ),
            "event {} of kind {} cannot take a life",
            e.id,
            e.kind
        );
    }
    // And the living must have no death recorded.
    for p in w.people.persons.iter() {
        if p.alive {
            assert_eq!(p.death_year, -1);
            assert_eq!(p.death_event, -1);
        }
    }
}

// S7.3: the save round-trips the people, their families, and the
// founding year of every country.
#[test]
fn the_save_round_trips_the_people() {
    let dir = std::env::temp_dir().join("nexterra_s7_people");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("world.save");
    let mut w = World::new(5);
    run_watch(&mut w, 120);
    assert!(!w.people.families.is_empty());
    assert!(!w.countries.is_empty(), "countries should exist by year 120");
    save(&w, &path).expect("save");
    let w2 = load(&path).expect("load");
    assert_eq!(w2.people.families.len(), w.people.families.len());
    assert_eq!(w2.people.persons.len(), w.people.persons.len());
    for i in 0..w.people.persons.len() {
        let p = &w.people.persons[i];
        let q = &w2.people.persons[i];
        assert_eq!(p.id, q.id);
        assert_eq!(p.name, q.name);
        assert_eq!(p.people_id, q.people_id);
        assert_eq!(p.region, q.region);
        assert_eq!(p.family, q.family);
        assert_eq!(p.birth_year, q.birth_year);
        assert_eq!(p.role, q.role);
        assert_eq!(p.alive, q.alive);
        assert_eq!(p.death_year, q.death_year);
        assert_eq!(p.death_event, q.death_event);
    }
    for i in 0..w.people.families.len() {
        assert_eq!(w.people.families[i].members, w2.people.families[i].members);
    }
    assert_eq!(w.countries.len(), w2.countries.len());
    for i in 0..w.countries.len() {
        assert_eq!(w.countries[i].founded, w2.countries[i].founded);
    }
    let _ = std::fs::remove_file(&path);
}