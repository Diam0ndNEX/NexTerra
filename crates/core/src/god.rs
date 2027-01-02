//! S5.1: god actions. Each action is saved with its week, so seed plus
//! actions always give the same history. The world applies them at the
//! week boundary, before the normal beats, and records each one as an
//! event. Actions with a target of -1 pick their own target
//! deterministically from the seed.

/// Rain: the sky gives water.
pub const GOD_RAIN: i64 = 1;
/// Drought: the sky withholds water.
pub const GOD_DROUGHT: i64 = 2;
/// Plague: sickness comes to a crowded place.
pub const GOD_PLAGUE: i64 = 3;
/// Genius: one people suddenly understands.
pub const GOD_GENIUS: i64 = 4;
/// Prophet: one people hears a voice.
pub const GOD_PROPHET: i64 = 5;
/// Sign: everyone sees something in the sky.
pub const GOD_SIGN: i64 = 6;

/// How many kinds of god action there are.
pub const GOD_N: i64 = 6;

/// One god action, saved with its week. `region` and `people` are world
/// indices, or -1 when the action picks its own target.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GodAction {
    pub week: u64,
    pub kind: i64,
    pub region: i64,
    pub people: i64,
}

/// The name a user types.
pub fn name_from_kind(kind: i64) -> &'static str {
    match kind {
        GOD_RAIN => "rain",
        GOD_DROUGHT => "drought",
        GOD_PLAGUE => "plague",
        GOD_GENIUS => "genius",
        GOD_PROPHET => "prophet",
        GOD_SIGN => "sign",
        _ => "?",
    }
}

/// The kind behind a name, for the command line.
pub fn kind_from_name(name: &str) -> Option<i64> {
    match name {
        "rain" => Some(GOD_RAIN),
        "drought" => Some(GOD_DROUGHT),
        "plague" => Some(GOD_PLAGUE),
        "genius" => Some(GOD_GENIUS),
        "prophet" => Some(GOD_PROPHET),
        "sign" => Some(GOD_SIGN),
        _ => None,
    }
}
