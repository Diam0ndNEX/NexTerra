// Diagnostic: what does a 500-year world actually contain?
use nexterra_core::events::{
    EV_BREAKAWAY, EV_CONQUEST, EV_DEATH_SPIKE, EV_FAMINE, EV_GROUP_DEATH, EV_PLAGUE,
    EV_PEOPLE_JOIN, EV_PEOPLE_SPLIT, EV_REPORT, EV_UNION, EV_WAR,
};
use nexterra_core::world::World;

#[test]
fn s5_event_census() {
    let mut w = World::new(1);
    for _ in 0..500 {
        for _ in 0..52 {
            w.step();
        }
    }
    let evs = &w.events.events;
    let count = |k: i64| evs.iter().filter(|e| e.kind == k).count();
    println!("TOTAL {}", evs.len());
    println!("WAR {}", count(EV_WAR));
    println!("CONQUEST {}", count(EV_CONQUEST));
    println!("UNION {}", count(EV_UNION));
    println!("BREAKAWAY {}", count(EV_BREAKAWAY));
    println!("JOIN {}", count(EV_PEOPLE_JOIN));
    println!("SPLIT {}", count(EV_PEOPLE_SPLIT));
    println!("GROUP_DEATH {}", count(EV_GROUP_DEATH));
    println!("FAMINE {}", count(EV_FAMINE));
    println!("DEATH_SPIKE {}", count(EV_DEATH_SPIKE));
    println!("PLAGUE {}", count(EV_PLAGUE));
    println!("REPORT {}", count(EV_REPORT));
    let hist = |name: &str, kind: i64| {
        let mut ge10 = 0;
        let mut ge20 = 0;
        let mut ge50 = 0;
        let mut ge100 = 0;
        let mut big = 0i64;
        for e in evs.iter().filter(|e| e.kind == kind) {
            if e.size >= 10 {
                ge10 += 1;
            }
            if e.size >= 20 {
                ge20 += 1;
            }
            if e.size >= 50 {
                ge50 += 1;
            }
            if e.size >= 100 {
                ge100 += 1;
            }
            if e.size > big {
                big = e.size;
            }
        }
        println!(
            "{}: >=10 {} >=20 {} >=50 {} >=100 {} max {}",
            name, ge10, ge20, ge50, ge100, big
        );
    };
    hist("WAR", EV_WAR);
    hist("GROUP_DEATH", EV_GROUP_DEATH);
    hist("FAMINE", EV_FAMINE);
    hist("DEATH_SPIKE", EV_DEATH_SPIKE);
    hist("JOIN", EV_PEOPLE_JOIN);
    hist("SPLIT", EV_PEOPLE_SPLIT);
    hist("UNION", EV_UNION);
    hist("BREAKAWAY", EV_BREAKAWAY);
    // place -1 share
    let neg = evs.iter().filter(|e| e.place < 0).count();
    println!("PLACE_NEG {}", neg);
}