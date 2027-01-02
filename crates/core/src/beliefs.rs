//! Beliefs and religions (stage 6).
//!
//! S6.1: an unusual event becomes a belief. Every people explains what
//! happened through its own dials and memories, so two peoples explain
//! the same event differently — and the belief records which dials
//! drove it, so the log can show why.
//!
//! S6.2: when a people's beliefs together grow strong enough, a
//! religion forms around the strongest explanation. Religions have
//! rules (a tabooed work, a feast week, a holy place), spread along
//! trade routes, split with their people, and fade in silence.
//!
//! Rule 2: no floats, no HashMap iteration, no system time; every
//! random pick comes from rng::draw.

use crate::dials::Dials;
use crate::rng::draw;

/// The explanations a people can give.
pub const BEL_NONE: i64 = 0;
/// The gods are angry; they want something.
pub const BEL_GOD_ANGRY: i64 = 1;
/// The gods are kind.
pub const BEL_GOD_KIND: i64 = 2;
/// Our leader did it.
pub const BEL_LEADER: i64 = 3;
/// Our people did it.
pub const BEL_OWN_PEOPLE: i64 = 4;
/// Strangers did it.
pub const BEL_STRANGERS: i64 = 5;
/// It simply happened.
pub const BEL_FATE: i64 = 6;

/// The number of explanations.
pub const BEL_N: i64 = 6;
/// A people keeps at most this many beliefs.
pub const MAX_BELIEFS: usize = 4;
/// Belief strength, together, that founds a religion.
pub const FAITH_FOUND: i64 = 1000;
/// Faith lost in a year without new beliefs.
pub const FAITH_FADE: i64 = 30;
/// Faith a spread gives a people that has none.
pub const FAITH_SEED: i64 = 100;

/// What a belief says the gods (or whoever) want.
pub const WANT_UNKNOWN: i64 = 0;
pub const WANT_FOOD: i64 = 1;
pub const WANT_SAFETY: i64 = 2;
pub const WANT_LAND: i64 = 3;

pub fn belief_name(kind: i64) -> &'static str {
    match kind {
        BEL_GOD_ANGRY => "the angry gods",
        BEL_GOD_KIND => "the kind gods",
        BEL_LEADER => "our leader",
        BEL_OWN_PEOPLE => "our people",
        BEL_STRANGERS => "the strangers",
        BEL_FATE => "fate",
        _ => "nothing",
    }
}

pub fn want_name(want: i64) -> &'static str {
    match want {
        WANT_FOOD => "food",
        WANT_SAFETY => "safety",
        WANT_LAND => "land",
        _ => "something unknown",
    }
}

/// One belief: who did it, why, what they want — and the event that
/// started it, so two peoples' beliefs about one event can be shown
/// side by side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Belief {
    /// One of the BEL_ codes.
    pub kind: i64,
    /// Who did it: a people index, -1 the gods, -2 strangers in general.
    pub actor: i64,
    /// One of the WANT_ codes.
    pub want: i64,
    /// The event that started it (event id, or -1).
    pub event_id: i64,
    /// The year it was believed.
    pub year: i64,
    /// How strongly it is held, 1 to 1000; it fades every year.
    pub strength: i64,
}

impl Belief {
    pub fn new(
        kind: i64,
        actor: i64,
        want: i64,
        event_id: i64,
        year: i64,
        strength: i64,
    ) -> Belief {
        Belief {
            kind,
            actor,
            want,
            event_id,
            year,
            strength,
        }
    }

    /// The sentence a people tells about this belief.
    pub fn sentence(&self, names: &[String], my_name: &str) -> String {
        let _ = names;
        match self.kind {
            BEL_GOD_ANGRY => format!(
                "{}: the gods are angry because of year {}. They want {}.",
                my_name,
                self.year,
                want_name(self.want)
            ),
            BEL_GOD_KIND => format!(
                "{}: the kind gods watch over us, as they did in year {}.",
                my_name, self.year
            ),
            BEL_LEADER => format!(
                "{}: our leader acted in year {}. It was meant to bring {}.",
                my_name,
                self.year,
                want_name(self.want)
            ),
            BEL_OWN_PEOPLE => format!(
                "{}: we did it ourselves in year {}. We wanted {}.",
                my_name,
                self.year,
                want_name(self.want)
            ),
            BEL_STRANGERS => format!(
                "{}: the strangers did it in year {}. They wanted {}.",
                my_name,
                self.year,
                want_name(self.want)
            ),
            _ => format!(
                "{}: it simply happened in year {}. No one to blame.",
                my_name, self.year
            ),
        }
    }
}

/// One people's belief bank: at most MAX_BELIEFS, strongest first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BeliefBank {
    pub items: Vec<Belief>,
}

impl BeliefBank {
    pub fn new() -> BeliefBank {
        BeliefBank { items: Vec::new() }
    }

    /// Remember a belief: the bank keeps the strongest few. A stronger
    /// newcomer replaces the weakest; a weaker one is forgotten.
    pub fn remember(&mut self, b: Belief) {
        if b.strength <= 0 || b.strength > 1000 {
            return;
        }
        if self.items.len() < MAX_BELIEFS {
            self.insert_sorted(b);
            return;
        }
        if b.strength > self.items[MAX_BELIEFS - 1].strength {
            self.items.pop();
            self.insert_sorted(b);
        }
    }

    fn insert_sorted(&mut self, b: Belief) {
        let pos = self
            .items
            .iter()
            .position(|x| x.strength < b.strength)
            .unwrap_or(self.items.len());
        self.items.insert(pos, b);
    }

    /// Start of a new year: beliefs fade; the empty ones are forgotten.
    pub fn fade_year(&mut self) {
        let mut w = 0usize;
        for i in 0..self.items.len() {
            let mut b = self.items[i];
            b.strength -= 20;
            if b.strength > 0 {
                self.items[w] = b;
                w += 1;
            }
        }
        self.items.truncate(w);
    }

    /// The strength of everything a people believes, together.
    pub fn total(&self) -> i64 {
        self.items.iter().map(|b| b.strength).sum()
    }
}

/// A religion: one people's shared belief, with rules.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Religion {
    /// The explanation it grew from, one of the BEL_ codes.
    pub belief: i64,
    /// The generated name.
    pub name: String,
    /// How much the people holds it, 0 to 1000.
    pub faith: i64,
    /// The work the rules forbid: 0 none, 1 hunter, 2 gatherer, 3 farmer.
    pub taboo: i64,
    /// The week of the year of the feast, 0 to 51.
    pub feast: i64,
    /// The holy place.
    pub holy_place: usize,
    /// The year it was founded.
    pub founded_year: i64,
}

impl Religion {
    /// Found a religion from a people's strongest belief. The rules
    /// come from the seed, so the same world always founds the same
    /// religion.
    pub fn found(
        seed: u64,
        people: usize,
        belief: i64,
        name: String,
        faith: i64,
        year: i64,
    ) -> Religion {
        let taboo = 1 + (draw(seed, 63, people as u64, 0) % 3) as i64;
        let feast = (draw(seed, 63, people as u64, 1) % 52) as i64;
        let holy_place =
            (draw(seed, 63, people as u64, 2) % (crate::land::REGIONS as u64)) as usize;
        Religion {
            belief,
            name,
            faith: faith.clamp(1, 1000),
            taboo,
            feast,
            holy_place,
            founded_year: year,
        }
    }

    /// The rules in one line, for the log.
    pub fn rules_line(&self) -> String {
        let work = match self.taboo {
            1 => "hunting",
            2 => "gathering",
            3 => "farming",
            _ => "nothing",
        };
        format!(
            "{}: faith {}, no {} in the holy place {}, feast in week {}",
            self.name, self.faith, work, self.holy_place, self.feast
        )
    }
}

/// How one people explains one event, from its dials and its recent
/// deaths. The same event explained by two peoples with different
/// dials gives two different beliefs — that is the point.
///
/// `deaths` is the strength of the people's newest death memory;
/// `has_leader` says whether the people has a leader to credit;
/// `want_base` is what the event itself was about (food, safety or
/// land).
pub fn explain(
    dials: &Dials,
    deaths: i64,
    has_leader: bool,
    people: usize,
    ev_kind: i64,
    want_base: i64,
    event_id: i64,
    year: i64,
    strength: i64,
) -> Belief {
    let god_act = matches!(ev_kind, 19 | 20 | 21 | 22 | 23 | 24);
    let bad = matches!(ev_kind, 6 | 7 | 18 | 20 | 21); // famine, deaths, plague, drought, god-plague
    let (kind, actor, want) = if god_act {
        // A god act: the explanation follows trust and fear.
        if dials.trust_leader.value > 600 && has_leader {
            (BEL_LEADER, people as i64, want_base)
        } else if deaths > 300 {
            (BEL_GOD_ANGRY, -1, want_base)
        } else if bad {
            (BEL_GOD_ANGRY, -1, want_base)
        } else {
            (BEL_GOD_KIND, -1, WANT_UNKNOWN)
        }
    } else if deaths > 300 {
        // A great loss: someone is to blame.
        if dials.trust_strangers.value < 400 {
            (BEL_STRANGERS, -2, want_base)
        } else if dials.courage.value > 600 {
            (BEL_OWN_PEOPLE, people as i64, want_base)
        } else {
            (BEL_GOD_ANGRY, -1, want_base)
        }
    } else if dials.obey.value > 600 && dials.trust_leader.value > 600 && has_leader {
        (BEL_LEADER, people as i64, want_base)
    } else if dials.courage.value > 600 {
        (BEL_OWN_PEOPLE, people as i64, want_base)
    } else if dials.trust_strangers.value < 400 {
        (BEL_STRANGERS, -2, want_base)
    } else {
        (BEL_FATE, -1, WANT_UNKNOWN)
    };
    Belief::new(kind, actor, want, event_id, year, strength.clamp(100, 1000))
}
