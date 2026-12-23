//! Every part of a card word on the small boards (#287): each word of a card file, and each move, change
//! and need its description says, is left out alone, and some board's odds have to fall. What the plays
//! that only thin the deck explain doesn't count (`by_thinning.rs`).
//!
//! A part no board shows is excused only by what is worked out here, never by its description: the
//! engine's own odds are the same with the effect or the condition taken out of the card file
//! (`matters`), the rules always give it (`always`), a board's check fails without it (`Sign::Noticed`), or
//! the same card says it in another part too, and the odds fall with both left out (`beside`). Any other
//! fails, or is in `OPEN`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

use super::described::{label, lasting_words, parts};
use super::every_word::{Case, MOST, PLAIN, defs, on_threads};
use super::*;
use crate::cards::{CardDef, CardEffect, Script};
use crate::engine::continuous::Source;
use crate::engine::{Condition, Effect};
use crate::game::action::ConditionKind;
use crate::solver::by_thinning::without_thinning_or;
use crate::solver::describe::{PARTS_READ, Reader, Word};
use crate::solver::forward::{Found, With, forward_with};
use crate::solver::odds_with_known_cards;
use crate::solver::{Expand, Question, Thinning};

/// The card file with only what can run or hold before this turn's goal is checked.
fn of_this_turn(def: &CardDef) -> &'static CardDef {
    let mut def = def.clone();
    def.when_damaged = None;
    if let CardEffect::Pokemon(p) = &mut def.effect {
        p.attacks.clear();
    }
    Box::leak(Box::new(def))
}

/// What a test leaves out: a whole word, or one part of its description.
#[derive(Clone, Copy, Debug)]
struct Left {
    print: &'static str,
    word: Word,
    part: Option<&'static str>,
    reader: Reader,
}

impl Left {
    fn new(print: &'static str, word: Word, part: Option<&'static str>) -> Left {
        let reader = match part {
            None => Reader {
                hidden: Some(word),
                ..Reader::default()
            },
            Some(part) => Reader {
                without: vec![(word, part)].leak(),
                ..Reader::default()
            },
        };
        Left {
            print,
            word,
            part,
            reader,
        }
    }
}

/// Every word of this turn's text and every part of its description, by name, with the cards that have it.
fn every_part() -> BTreeMap<String, Vec<Left>> {
    let mut out: BTreeMap<String, Vec<Left>> = BTreeMap::new();
    for def in defs() {
        let this_turn = of_this_turn(def);
        let mut names: HashMap<Word, String> = HashMap::new();
        names.insert(Word::AttachedTo, "attached to".into());
        let costs = def
            .continuous
            .iter()
            .filter(|e| matches!(e.source, Source::Attack(_)));
        let words = parts(this_turn).into_iter().flat_map(|(_, _, w)| w);
        for (text, word) in words.chain(costs.flat_map(lasting_words)) {
            names.insert(word, label(&text));
            out.entry(label(&text))
                .or_default()
                .push(Left::new(def.print, word, None));
        }
        PARTS_READ.set(Some(Vec::new()));
        Reader::default().card(this_turn);
        for (word, part, kind) in PARTS_READ.take().unwrap() {
            let part = Some(&*part.leak());
            let named = format!("{} {kind}", names[&word]);
            out.entry(named)
                .or_default()
                .push(Left::new(def.print, word, part));
        }
    }
    out
}

const MOST_POSITIONS: u64 = 20_000;

fn asked<'a>(record: &'a crate::game::Record, goal: &'a Goal) -> Question<'a> {
    Question {
        cards: cards(),
        record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: PLAIN,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    }
}

/// The forward search's odds, if it is done soon: and whether it told apart cards it had counted as alike.
fn read_by(question: &Question, reader: Reader) -> Option<(f64, bool)> {
    let with = With {
        reader,
        ..With::default()
    };
    match forward_with(question, with, &|n| n > MOST_POSITIONS, &mut |_| {}).unwrap() {
        Found::Odds(o) if o.whole => Some((o.odds, !o.work.told_apart.is_empty())),
        _ => None,
    }
}

type Base = Mutex<HashMap<(usize, usize), Option<f64>>>;

/// How the forward search without the part shows it.
#[derive(Clone, Copy, PartialEq)]
enum Sign {
    /// Its odds are lower than with it, by more than thinning.
    Falls,
    /// Its odds are above the plain reference's, or cards it had counted as alike are told apart later:
    /// either fails the check of a board (`every_word::check`).
    Noticed,
}

/// The first board with that sign that one of these is left out.
fn shown(left: &[Left], cases: &[Case], sign: Sign, base: &Base) -> Option<String> {
    for l in left {
        for (i, case) in cases.iter().enumerate() {
            if !case.cards.iter().any(|(p, _)| *p == l.print) {
                continue;
            }
            let s = case.board.build();
            let record = s.record();
            for (j, goal) in case.goals.iter().enumerate() {
                let q = asked(record, goal);
                let known = base.lock().unwrap().get(&(i, j)).copied();
                let read = known.unwrap_or_else(|| {
                    let read = read_by(&q, Reader::default()).map(|(odds, _)| odds);
                    base.lock().unwrap().insert((i, j), read);
                    read
                });
                let Some(read) = read else { continue };
                if sign == Sign::Falls && read == 0.0 {
                    continue;
                }
                let Some((odds, apart)) = read_by(&q, l.reader) else {
                    continue;
                };
                let signs = match sign {
                    Sign::Falls => {
                        odds < read - 1e-9
                            && without_thinning_or(&q, PLAIN, MOST, &[])
                                .is_ok_and(|(_, least)| odds < least - 1e-9)
                    }
                    Sign::Noticed => {
                        apart || (odds > read + 1e-9 && plain(&q).is_some_and(|most| odds > most + 1e-9))
                    }
                };
                if signs {
                    let goal = serde_json::to_string(goal).unwrap();
                    return Some(format!("{}, {goal}: {odds}, not {read}", case.name()));
                }
            }
        }
    }
    None
}

/// The card file with this left out of what the engine runs: the effects that say it, or a condition,
/// which then always holds. `None`: the engine has nothing to leave out on its own.
fn removed(l: Left) -> Option<&'static CardDef> {
    let mut def = of_this_turn(crate::cards::of(l.print).unwrap()).clone();
    let mut any = false;
    let says = |e: &Effect| {
        Word::of(e) == l.word
            && l.part
                .is_none_or(|part| Reader::default().own_parts(e).iter().any(|p| p == part))
    };
    let is = |c: &Condition| Word::of_condition(c) == l.word;
    let is_need = l.part.is_some_and(|p| p.starts_with("Need("));
    fn walk(
        e: Effect,
        says: &dyn Fn(&Effect) -> bool,
        is: &dyn Fn(&Condition) -> bool,
        l: Left,
        any: &mut bool,
    ) -> Option<Effect> {
        let of_both = l.part.is_some_and(|p| p.contains("whose: Opponents"));
        if says(&e) {
            *any = true;
            return match e {
                Effect::Draw {
                    count,
                    instead,
                    each_player: true,
                } if of_both => Some(Effect::Draw {
                    count,
                    instead,
                    each_player: false,
                }),
                // The card can still be played: what it does instead changes nothing of the player's.
                _ => Some(crate::cards::dsl::opponents_active_is_now(
                    ConditionKind::Poisoned,
                )),
            };
        }
        Some(match e {
            Effect::When { condition, then } => {
                let then = walk(*then, says, is, l, any)?;
                if is(&condition) {
                    *any = true;
                    return Some(then);
                }
                Effect::When {
                    condition,
                    then: Box::new(then),
                }
            }
            Effect::Draw {
                count: _,
                instead: Some((c, n)),
                each_player,
            } if is(&c) => {
                *any = true;
                Effect::Draw {
                    count: n,
                    instead: None,
                    each_player,
                }
            }
            Effect::FlipCoin { heads: Some(heads) } => Effect::FlipCoin {
                heads: walk(*heads, says, is, l, any).map(Box::new),
            },
            Effect::Modes(modes) => Effect::Modes(
                modes
                    .into_iter()
                    .map(|m| m.into_iter().filter_map(|e| walk(e, says, is, l, any)).collect())
                    .collect(),
            ),
            Effect::ThisTurn(e) if Word::of_continuous(&e) == l.word => {
                *any = true;
                return None;
            }
            other => other,
        })
    }
    let mut script = |s: &mut Script| {
        for list in [&mut s.costs, &mut s.steps] {
            *list = std::mem::take(list)
                .into_iter()
                .filter_map(|e| walk(e, &says, &is, l, &mut any))
                .collect();
        }
        let n = s.conditions.len();
        s.conditions.retain(|c| !is(c));
        any |= s.conditions.len() < n;
    };
    match &mut def.effect {
        CardEffect::Item(s) | CardEffect::Supporter(s) => script(s),
        CardEffect::Pokemon(p) => {
            if let Some(a) = &mut p.ability {
                script(&mut a.script)
            }
        }
        CardEffect::Energy(e) => {
            if let Some(t) = &mut e.on_attach {
                script(&mut t.script);
            }
        }
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    if let Some(s) = &mut def.stadium_use {
        script(s);
    }
    if let Some(t) = &mut def.when_benched {
        script(&mut t.script);
    }
    if l.word == Word::AttachedTo
        && let CardEffect::Energy(e) = &mut def.effect
        && let Some(t) = &mut e.on_attach
    {
        t.onto = None;
        any = true;
    }
    def.continuous.retain_mut(|e| {
        if e.when.as_ref().is_some_and(is) {
            e.when = None;
            any = true;
        }
        if Word::of_continuous(e) != l.word {
            return true;
        }
        any = true;
        if is_need {
            e.condition = None;
            e.holder_is = None;
            e.target.filter = None;
            e.target.is = None;
        }
        is_need
    });
    any.then(|| &*Box::leak(Box::new(def)))
}

fn plain(q: &Question) -> Option<f64> {
    match odds_with_known_cards(q, PLAIN, 3_000) {
        Ok((GoalOdds::Odds { odds }, _)) => Some(odds),
        Ok((GoalOdds::AlreadyTrue, _)) => Some(1.0),
        Err(_) => None,
    }
}

/// The odds without the plays that only thin the deck, by the engine alone.
fn unthinned(q: &Question) -> Option<f64> {
    without_thinning_or(q, PLAIN, 20 * MOST, &[])
        .ok()
        .map(|(_, least)| least)
}

/// A board where the engine's own odds differ without it, by more than thinning.
fn matters(left: &[Left], cases: &[Case], seen: &mut (u32, u32)) -> Option<String> {
    for l in left {
        let Some(def) = removed(*l) else {
            return Some(format!("the engine runs nothing of {} to leave out", l.print));
        };
        for case in cases
            .iter()
            .filter(|c| c.cards.iter().any(|(p, _)| *p == l.print))
        {
            let s = case.board.build();
            let record = s.record();
            for goal in &case.goals {
                let q = asked(record, goal);
                let without =
                    |of: &dyn Fn(&Question) -> Option<f64>| crate::cards::with_instead(def, || of(&q));
                let (Some(a), Some(b)) = (plain(&q), without(&plain)) else {
                    seen.1 += 1;
                    continue;
                };
                seen.0 += 1;
                if (a - b).abs() > 1e-9 {
                    let (a, b) = (unthinned(&q), without(&unthinned));
                    if a.is_none() || b.is_none() || (a.unwrap() - b.unwrap()).abs() > 1e-9 {
                        return Some(format!(
                            "{}, {}: {a:?}, removed {b:?}",
                            case.name(),
                            serde_json::to_string(goal).unwrap()
                        ));
                    }
                }
            }
        }
    }
    None
}

/// Another part of the same card without which this one is needed.
fn beside(left: &[Left], parts: &BTreeMap<String, Vec<Left>>, cases: &[Case]) -> Option<String> {
    for l in left {
        let others: Vec<(&String, &Left)> = parts
            .iter()
            .flat_map(|(name, all)| all.iter().map(move |o| (name, o)))
            .filter(|(_, o)| o.print == l.print && o.part.is_some() && (o.word, o.part) != (l.word, l.part))
            .collect();
        for (name, other) in others {
            let both = Reader {
                without: vec![(l.word, l.part?), (other.word, other.part?)].leak(),
                ..Reader::default()
            };
            for case in cases
                .iter()
                .filter(|c| c.cards.iter().any(|(p, _)| *p == l.print))
            {
                let s = case.board.build();
                for goal in &case.goals {
                    let q = asked(s.record(), goal);
                    let (Some((one, _)), Some((two, _))) = (read_by(&q, other.reader), read_by(&q, both))
                    else {
                        continue;
                    };
                    if two < one - 1e-9 && plain(&q).is_none_or(|most| one <= most + 1e-9) {
                        return Some(format!(
                            "with {name}: {}, {}: {one}, both {two}",
                            case.name(),
                            serde_json::to_string(goal).unwrap()
                        ));
                    }
                }
            }
        }
    }
    None
}

/// A need the rules always meet: a player with no Pokémon in play has lost.
fn always(name: &str) -> bool {
    name.ends_with(" needs any Pokémon in play")
}

/// Shown by no board of one, two or three cards, though the engine's odds change without it (2026-12-23).
/// The last two steps haven't been run for these: some may have their reason there (#287).
const OPEN: [&str; 21] = [
    "Attach from AnotherPokemon needs any Pokémon in play, several",
    "Attach from Deck needs a Pokémon that passes in play",
    "Attach needs any Pokémon on the Bench",
    "Devolve changes SpecialConditions",
    "Devolve needs a Pokémon that passes in play",
    "DrawFor needs Bench(Opponents)",
    "Leave moves Attached(Any) → Deck (Yours, This)",
    "Leave moves Attached(Any) → Discard (Opponents, Chosen)",
    "Leave moves Attached(Any) → Discard (Yours, Chosen)",
    "Leave moves PlaceInDeck → Deck (Yours, All)",
    "Leave moves Stack → Deck (Yours, This)",
    "Leave moves Stack → Hand (Yours, Chosen)",
    "Look moves Deck → Discard (Yours, Drawn)",
    "Look needs a Pokémon that passes in play",
    "NoAceSpec needs a card on this Pokémon",
    "NoSpecialConditions needs a card on this Pokémon",
    "ShuffleHandIntoDeck moves Hand → Deck (Both, All)",
    "ShuffleHandIntoDeck moves Hand → Deck (Yours, All)",
    "ShuffleHandIntoDeck moves PlaceInDeck → Deck (Both, All)",
    "ShuffleHandIntoDeck moves PlaceInDeck → Deck (Yours, All)",
    "SwitchActive moves Active → Bench (Yours, All)",
];

/// One pair of cards in this many is asked of the engine.
const PAIRS_OF_THE_ENGINE: usize = 6;

/// Which part, and how it is shown or why it isn't.
type Told = BTreeMap<String, String>;

/// Does `ask` for each part still left, and takes out those with an answer.
fn settle(
    what: &str,
    left: &mut Vec<(String, Vec<Left>)>,
    ask: &(dyn Fn(&str, &[Left]) -> Option<String> + Sync),
) -> Told {
    let began = std::time::Instant::now();
    let told: Mutex<Told> = Mutex::default();
    on_threads(left, &|(name, of)| {
        if let Some(how) = ask(name, of) {
            told.lock().unwrap().insert(name.clone(), how);
        }
    });
    let told = told.into_inner().unwrap();
    left.retain(|(name, _)| !told.contains_key(name));
    println!(
        "== {what}: {} of them, {} s",
        told.len(),
        began.elapsed().as_secs()
    );
    for (name, how) in &told {
        println!("{name}: {how}");
    }
    told
}

/// Some parts, each shown by the boards of one card; the rest by hand, below.
#[test]
fn the_odds_fall_without_a_part_of_a_word() {
    let mut left: Vec<_> = every_part().into_iter().step_by(PART).collect();
    let asked = left.len();
    let cases: Vec<Case> = super::every_word::cases().into_iter().step_by(3).collect();
    let base = Base::default();
    let told = settle("shown", &mut left, &|_, of| {
        shown(&of[..1], &cases, Sign::Falls, &base)
    });
    assert!(told.len() * 3 > asked, "{} of {asked}", told.len());
}

/// One part in this many, in the suite.
const PART: usize = 12;

/// Every word and every part of its description. Prints which board shows it, or why none can, and the time.
#[test]
#[ignore = "the full run, by hand (over 15 minutes)"]
fn the_odds_fall_without_each_part_of_each_word() {
    let began = std::time::Instant::now();
    let parts = every_part();
    let mut left: Vec<(String, Vec<Left>)> = parts.clone().into_iter().collect();
    println!("{} words and parts", left.len());
    let singles = super::every_word::cases();
    let to_draw = super::every_word::to_draw();
    let pairs = super::every_pair::all_cases();
    let three = super::every_pair::three_cards();
    let show = |what: &str, cases: &[Case], left: &mut Vec<_>| {
        let base = Base::default();
        settle(what, left, &|_, of| shown(of, cases, Sign::Falls, &base));
    };
    show("shown by one card", &singles, &mut left);
    show("shown by one card and a card to draw", &to_draw, &mut left);
    settle("always so", &mut left, &|name, _| {
        always(name).then(|| "a player with no Pokémon in play has lost".to_string())
    });
    let some_pairs: Vec<Case> = super::every_pair::all_cases()
        .into_iter()
        .step_by(PAIRS_OF_THE_ENGINE)
        .collect();
    settle(
        "the engine's odds are the same without it",
        &mut left,
        &|_, of| {
            let mut seen = (0, 0);
            let boards = [&singles, &to_draw, &three, &some_pairs];
            let differs = boards.iter().find_map(|cases| matters(of, cases, &mut seen));
            differs
                .is_none()
                .then(|| format!("{} questions, {} more too big", seen.0, seen.1))
        },
    );
    show("shown by three cards", &three, &mut left);
    show("shown by two cards", &pairs, &mut left);
    let base = Base::default();
    settle("a check of one card fails without it", &mut left, &|_, of| {
        shown(of, &singles, Sign::Noticed, &base)
    });
    settle("said by another part of the card too", &mut left, &|_, of| {
        [&singles, &to_draw]
            .iter()
            .find_map(|cases| beside(of, &parts, cases))
    });
    println!("{} s in all", began.elapsed().as_secs());
    let open: BTreeSet<&str> = left.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        open,
        BTreeSet::from(OPEN),
        "not shown and with no reason, or listed and shown"
    );
}
