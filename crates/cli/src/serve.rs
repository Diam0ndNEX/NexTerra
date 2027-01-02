//! S2.9: the plain browser viewer. `nexterra serve` runs the world in
//! its own thread and serves one page with the standard library only.
//! The page asks for the land once, then fetches a small copy of the
//! changing numbers up to ten times a second.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use nexterra_core::land::{generate, Kind, REGIONS, WIDTH};
use nexterra_core::world::World;

/// The page, built into the program.
const VIEWER_HTML: &str = include_str!("../../../viewer/index.html");

/// What the pause and speed buttons set. The world thread reads it,
/// the HTTP thread writes it.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    pub paused: bool,
    pub speed: i64,
    /// S4.10: the year of the newest autosave, for the page to show.
    pub autosaved_year: i64,
}

/// One group, as the page sees it.
#[derive(Clone, Debug)]
pub struct GroupSnap {
    pub region: usize,
    pub people_id: usize,
    pub work: i64,
    pub people: i64,
    pub store: i64,
    pub hunger: i64,
    pub feelings: [i64; 5],
    pub choice_action: i64,
    pub choice_reason: i64,
    pub choice_reason_value: i64,
    /// S4.6/S4.10: this group is sick with the plague this year.
    pub infected: bool,
}

/// One leader, as the page sees it.
#[derive(Clone, Debug)]
pub struct LeaderSnap {
    pub stands: bool,
    pub name_idx: i64,
    pub age_years: i64,
    pub traits: [i64; 4],
}

/// One recent event, as the page sees it.
#[derive(Clone, Debug)]
pub struct EventSnap {
    pub id: i64,
    pub year: i64,
    pub place: i64,
    pub kind: i64,
    pub size: i64,
}

/// A small copy of the changing numbers. The world thread publishes it
/// once a week; the page reads it through the server.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub year: i64,
    pub tick: u64,
    pub people: i64,
    pub food: i64,
    pub wetness: i64,
    pub groups: Vec<GroupSnap>,
    pub dials: Vec<[i64; 8]>,
    pub dial_used: Vec<[i64; 8]>,
    pub leaders: Vec<LeaderSnap>,
    pub events: Vec<EventSnap>,
    pub ledger: [i64; 7],
    /// S4.3: which country owns each region (-1 = no country).
    pub country_of: Vec<i64>,
    /// S4.5/S4.8: each country as [capital, leader people].
    pub countries: Vec<[i64; 2]>,
    /// S4.9: wild food left in each region.
    pub wild: Vec<i64>,
    /// S4.9: cleared forest and farmland per region.
    pub cleared: Vec<bool>,
    pub farmed: Vec<bool>,
    pub wear: Vec<i64>,
    /// S4.5: the people names, for country and leader labels.
    pub names: Vec<String>,
    /// S3.10: peoples that survived a plague year.
    pub resistant: Vec<bool>,
    /// S4.10: the year of the newest autosave (0 = never).
    pub autosaved_year: i64,
}

/// The newest events the page keeps: twenty.
pub const RECENT_EVENTS: usize = 20;

/// Take a snapshot. A pure read: the fingerprint never sees it.
pub fn snapshot(w: &World) -> Snapshot {
    let mut groups = Vec::with_capacity(w.groups.len());
    for g in &w.groups {
        groups.push(GroupSnap {
            region: g.region,
            people_id: g.people_id,
            work: g.work.code(),
            people: g.band.people(),
            store: g.band.store,
            hunger: g.band.hunger,
            feelings: [
                g.feelings.hunger,
                g.feelings.fear,
                g.feelings.anger,
                g.feelings.hope,
                g.feelings.loyalty,
            ],
            choice_action: g.choice.action.code(),
            choice_reason: g.choice.reason,
            choice_reason_value: g.choice.reason_value,
            infected: g.band.infected,
        });
    }
    let mut dials = Vec::with_capacity(w.dials.len());
    let mut dial_used = Vec::with_capacity(w.dials.len());
    for d in &w.dials {
        dials.push(d.values());
        dial_used.push([
            d.save_food.used,
            d.move_early.used,
            d.protest.used,
            d.obey.used,
            d.trust_leader.used,
            d.trust_strangers.used,
            d.share_food.used,
            d.courage.used,
        ]);
    }
    let mut leaders = Vec::with_capacity(w.leaders.len());
    for l in &w.leaders {
        match l {
            None => leaders.push(LeaderSnap {
                stands: false,
                name_idx: -1,
                age_years: 0,
                traits: [0; 4],
            }),
            Some(l) => leaders.push(LeaderSnap {
                stands: true,
                name_idx: l.name_idx as i64,
                age_years: l.age_years as i64,
                traits: l.traits,
            }),
        }
    }
    let mut events: Vec<EventSnap> = w
        .events
        .events
        .iter()
        .rev()
        .take(RECENT_EVENTS)
        .map(|e| EventSnap {
            id: e.id,
            year: e.year,
            place: e.place,
            kind: e.kind,
            size: e.size,
        })
        .collect();
    events.reverse();
    Snapshot {
        year: w.year() as i64,
        tick: w.tick,
        people: w.people(),
        food: w.food(),
        wetness: w.wetness,
        groups,
        dials,
        dial_used,
        leaders,
        events,
        ledger: [
            w.ledger.start_people,
            w.ledger.births,
            w.ledger.deaths,
            w.ledger.start_food,
            w.ledger.gathered,
            w.ledger.eaten,
            w.ledger.spoiled,
        ],
        country_of: w.country_of.clone(),
        countries: w
            .countries
            .iter()
            .map(|c| [c.capital as i64, c.leader_people as i64])
            .collect(),
        wild: w.wild.clone(),
        cleared: w.cleared.clone(),
        farmed: w.farmed.clone(),
        wear: w.wear.clone(),
        names: w.names.clone(),
        resistant: w.plague_resistant.clone(),
        autosaved_year: 0,
    }
}

fn kind_code(k: Kind) -> i64 {
    match k {
        Kind::Water => 0,
        Kind::Desert => 1,
        Kind::Grass => 2,
        Kind::Forest => 3,
        Kind::Mountain => 4,
    }
}

/// The land never changes for a seed: ask for it once.
pub fn json_land(seed: u64) -> String {
    let land = generate(seed);
    let mut out = String::from("{\"width\":");
    out.push_str(&WIDTH.to_string());
    out.push_str(",\"height\":");
    out.push_str(&(REGIONS / WIDTH).to_string());
    out.push_str(",\"regions\":[");
    for (i, r) in land.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"i\":{},\"kind\":{},\"capacity\":{},\"neighbors\":[",
            i,
            kind_code(r.kind),
            r.capacity
        ));
        for (j, &n) in r.neighbors.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&n.to_string());
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

/// The changing numbers, as plain JSON.
pub fn json_state(s: &Snapshot) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{{\"year\":{},\"tick\":{},\"people\":{},\"food\":{},\"wetness\":{},",
        s.year, s.tick, s.people, s.food, s.wetness
    ));
    out.push_str("\"groups\":[");
    for (i, g) in s.groups.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"region\":{},\"people_id\":{},\"work\":{},\"people\":{},\"store\":{},\"hunger\":{},\"feelings\":[",
            g.region, g.people_id, g.work, g.people, g.store, g.hunger
        ));
        for (j, f) in g.feelings.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&f.to_string());
        }
        out.push_str(&format!(
            "],\"choice\":{{\"action\":{},\"reason\":{},\"reason_value\":{},\"infected\":{}}}}}",
            g.choice_action, g.choice_reason, g.choice_reason_value, g.infected as i64
        ));
    }
    out.push_str("],\"dials\":[");
    for (i, d) in s.dials.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('[');
        for (j, v) in d.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&v.to_string());
        }
        out.push(']');
    }
    out.push_str("],\"dial_used\":[");
    for (i, d) in s.dial_used.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('[');
        for (j, v) in d.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&v.to_string());
        }
        out.push(']');
    }
    out.push_str("],\"leaders\":[");
    for (i, l) in s.leaders.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"stands\":{},\"name_idx\":{},\"age_years\":{},\"traits\":[",
            l.stands, l.name_idx, l.age_years
        ));
        for (j, t) in l.traits.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&t.to_string());
        }
        out.push_str("]}");
    }
    out.push_str("],\"events\":[");
    for (i, e) in s.events.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"id\":{},\"year\":{},\"place\":{},\"kind\":{},\"size\":{}}}",
            e.id, e.year, e.place, e.kind, e.size
        ));
    }
    out.push_str("],\"ledger\":[");
    for (i, v) in s.ledger.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    // S4.x: the atlas layers.
    out.push_str("],\"country_of\":[");
    for (i, v) in s.country_of.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    out.push_str("],\"countries\":[");
    for (i, c) in s.countries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("[{},{}]", c[0], c[1]));
    }
    out.push_str("],\"wild\":[");
    for (i, v) in s.wild.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    out.push_str("],\"cleared\":[");
    for (i, v) in s.cleared.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(if *v { "1" } else { "0" });
    }
    out.push_str("],\"farmed\":[");
    for (i, v) in s.farmed.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(if *v { "1" } else { "0" });
    }
    out.push_str("],\"wear\":[");
    for (i, v) in s.wear.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&v.to_string());
    }
    out.push_str("],\"names\":[");
    for (i, v) in s.names.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("\"{}\"", v));
    }
    out.push_str("],\"resistant\":[");
    for (i, v) in s.resistant.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(if *v { "1" } else { "0" });
    }
    out.push_str(&format!("],\"autosaved_year\":{}", s.autosaved_year));
    out.push_str("}");
    out
}

/// One request, answered. Pure enough to test: the listener stays thin.
pub fn handle(
    method: &str,
    path: &str,
    body: &str,
    land: &str,
    snap: &Snapshot,
    control: &mut Control,
) -> (u16, &'static str, String) {
    let clean = path.split('?').next().unwrap_or("/");
    match (method, clean) {
        ("GET", "/") | ("GET", "/index.html") => (200, "text/html", VIEWER_HTML.to_string()),
        ("GET", "/land") => (200, "application/json", land.to_string()),
        ("GET", "/state") => (200, "application/json", json_state(snap)),
        ("POST", "/control") => {
            let mut paused = None;
            let mut speed = None;
            if let Some(i) = body.find("\"paused\"") {
                let rest = body[i + 8..].trim_start();
                let rest = rest.strip_prefix(':').unwrap_or(rest).trim_start();
                paused = Some(rest.starts_with("true"));
            }
            if let Some(i) = body.find("\"speed\"") {
                let rest = body[i + 7..].trim_start();
                let rest = rest.strip_prefix(':').unwrap_or(rest).trim_start();
                let num: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '-')
                    .collect();
                speed = num.parse().ok();
            }
            if let Some(p) = paused {
                control.paused = p;
            }
            if let Some(sp) = speed {
                if sp >= 1 && sp <= 8 {
                    control.speed = sp;
                }
            }
            (200, "application/json", "{\"ok\":true}".to_string())
        }
        _ => (404, "text/plain", "not found".to_string()),
    }
}

fn respond(s: &mut TcpStream, status: u16, ctype: &str, body: &str) {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.0 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason,
        ctype,
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body.as_bytes());
}

fn find_seq(buf: &[u8], seq: &[u8]) -> Option<usize> {
    buf.windows(seq.len()).position(|w| w == seq)
}

fn serve_conn(mut s: TcpStream, land: &str, snap: &Arc<Mutex<Snapshot>>, ctrl: &Arc<Mutex<Control>>) {
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        match s.read(&mut tmp) {
            Ok(0) => break None,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_seq(&buf, b"\r\n\r\n") {
                    break Some(pos + 4);
                }
                if buf.len() > 262144 {
                    break None;
                }
            }
            Err(_) => break None,
        }
    };
    let header_end = match header_end {
        Some(e) => e,
        None => {
            let _ = s.flush();
            return;
        }
    };
    let text = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = text.split("\r\n");
    let request = lines.next().unwrap_or("");
    let mut parts = request.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    for l in lines {
        if l.len() > 16 && l[..14].eq_ignore_ascii_case("content-length") {
            content_length = l[15..].trim().parse().unwrap_or(0);
        }
    }
    // The body, if any: part may already sit in the buffer.
    let mut body = String::new();
    if buf.len() > header_end {
        body.push_str(&String::from_utf8_lossy(&buf[header_end..]));
    }
    while body.len() < content_length {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                body.push_str(&String::from_utf8_lossy(&tmp[..n]));
            }
            Err(_) => break,
        }
    }
    let snap_read = snap.lock().unwrap().clone();
    let mut control = ctrl.lock().unwrap();
    let (status, ctype, out) = handle(&method, &path, &body, land, &snap_read, &mut control);
    drop(control);
    respond(&mut s, status, ctype, &out);
}

/// Run the world and the server. Blocks until the process is killed.
pub fn run(seed: u64, port: u16, lan: bool) {
    let control = Arc::new(Mutex::new(Control { paused: false, speed: 1, autosaved_year: 0 }));
    let start = World::new(seed);
    let snap: Arc<Mutex<Snapshot>> = Arc::new(Mutex::new(snapshot(&start)));
    let land = json_land(seed);

    // The world thread: steps the world and publishes a snapshot weekly.
    let wctrl = control.clone();
    let wsnap = snap.clone();
    let mut last_auto = std::time::Instant::now();
    thread::spawn(move || {
        let mut w = World::new(seed);
        loop {
            let (paused, speed) = {
                let c = wctrl.lock().unwrap();
                (c.paused, c.speed)
            };
            if paused {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            // A hundredth of a second of world per slice: speed 1 is
            // about 500 ticks a second, speed 8 about 4000.
            let batch = (500i64 * speed / 10).max(1) as usize;
            for _ in 0..batch {
                w.step();
            }
            if w.tick % 4 == 0 {
                let mut s = snapshot(&w);
                s.autosaved_year = wctrl.lock().unwrap().autosaved_year;
                *wsnap.lock().unwrap() = s;
            }
            // S4.10: autosave every five minutes: a new file, then a rename.
            if last_auto.elapsed() >= Duration::from_secs(300) {
                if std::fs::create_dir_all("saves").is_ok() {
                    let tmp = std::path::Path::new("saves/seed.autosave.tmp");
                    let fin_path = format!("saves/seed{}.autosave", seed);
                    let fin = std::path::Path::new(&fin_path);
                    if nexterra_core::save::save(&w, tmp).is_ok() {
                        let _ = std::fs::rename(tmp, fin);
                        wctrl.lock().unwrap().autosaved_year = w.year() as i64;
                    }
                }
                last_auto = std::time::Instant::now();
            }
            thread::sleep(Duration::from_millis(100));
        }
    });

    let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
    let listener = match TcpListener::bind((host, port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot bind {host}:{port}: {e}");
            std::process::exit(2);
        }
    };
    eprintln!("nexterra viewer on http://{host}:{port} (seed {seed})");
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let c = control.clone();
                let sn = snap.clone();
                let land = land.clone();
                thread::spawn(move || serve_conn(s, &land, &sn, &c));
            }
            Err(_) => break,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn test_world() -> World {
        let mut w = World::new(1);
        for _ in 0..52 {
            w.step();
        }
        w
    }

    #[test]
    fn the_snapshot_is_a_pure_read() {
        let mut w = test_world();
        let h1 = w.hash();
        let s1 = snapshot(&w);
        let s2 = snapshot(&w);
        // Reading never changes the world, so the fingerprint stands.
        assert_eq!(w.hash(), h1);
        assert_eq!(s1.year, s2.year);
        assert_eq!(s1.groups.len(), s2.groups.len());
        // Stepping after a snapshot moves the world on.
        w.step();
        assert_ne!(snapshot(&w).tick, s1.tick);
    }

    #[test]
    fn the_page_is_served() {
        let w = test_world();
        let s = snapshot(&w);
        let land = json_land(1);
        let mut control = Control { paused: false, speed: 1, autosaved_year: 0 };
        let (status, ctype, body) = handle("GET", "/", "", &land, &s, &mut control);
        assert_eq!(status, 200);
        assert_eq!(ctype, "text/html");
        assert!(body.contains("<!DOCTYPE html>"));
        let (status, _, _) = handle("GET", "/nope", "", &land, &s, &mut control);
        assert_eq!(status, 404);
    }

    #[test]
    fn the_land_and_state_are_json() {
        let w = test_world();
        let land = json_land(1);
        assert!(land.contains("\"regions\":["));
        assert!(land.contains("\"neighbors\":["));
        let s = snapshot(&w);
        let state = json_state(&s);
        assert!(state.contains(&format!("\"year\":{}", s.year)));
        assert!(state.contains("\"groups\":["));
        assert!(state.contains("\"events\":["));
        assert!(state.contains("\"ledger\":["));
        assert!(state.contains("\"feelings\":["));
        assert!(state.contains("\"choice\":{"));
    }

    #[test]
    fn the_control_endpoint_parses_plainly() {
        let w = test_world();
        let s = snapshot(&w);
        let land = json_land(1);
        let mut control = Control { paused: false, speed: 1, autosaved_year: 0 };
        let (status, _, _) = handle(
            "POST",
            "/control",
            "{\"paused\":true,\"speed\":4}",
            &land,
            &s,
            &mut control,
        );
        assert_eq!(status, 200);
        assert!(control.paused);
        assert_eq!(control.speed, 4);
        handle(
            "POST",
            "/control",
            "{\"paused\":false,\"speed\":2}",
            &land,
            &s,
            &mut control,
        );
        assert!(!control.paused);
        assert_eq!(control.speed, 2);
        // A speed outside 1..8 is ignored.
        handle("POST", "/control", "{\"speed\":99}", &land, &s, &mut control);
        assert_eq!(control.speed, 2);
    }

    /// S4: the snapshot carries every field the atlas paints with.
    #[test]
    fn the_atlas_fields_are_published() {
        let w = test_world();
        let s = snapshot(&w);
        assert_eq!(s.country_of.len(), REGIONS);
        assert_eq!(s.wild.len(), REGIONS);
        assert_eq!(s.cleared.len(), REGIONS);
        assert_eq!(s.farmed.len(), REGIONS);
        assert_eq!(s.wear.len(), REGIONS);
        assert!(!s.names.is_empty());
        assert_eq!(s.resistant.len(), s.dials.len());
        let j = json_state(&s);
        assert!(j.contains("\"country_of\""));
        assert!(j.contains("\"countries\""));
        assert!(j.contains("\"autosaved_year\""));
        assert!(j.contains("\"infected\""));
        assert!(j.contains("\"resistant\""));
    }
}
