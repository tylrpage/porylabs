//! Every part of a card word on the small boards (#287): each word of a card file, and each move, change
//! and need its description says, is left out alone, and some board's odds have to fall. What the plays
//! that only thin the deck explain doesn't count (`by_thinning.rs`).
//!
//! Boards come from the card files, then some made by hand (`by_hand`), with the odds worked out from the card
//! text. Where another text on the board says the same as the part, that one is left out both times
//! (`Besides`), so the odds with the part alone are compared with those with neither.
//!
//! A part no board shows is excused only by what is worked out here, never by its description: the rules
//! always give it (`always`), no card file's effect brings it about (`never_brought_about`), the
//! engine's own odds are the same with the effect taken out of the card file (`matters`), or a board's check
//! fails without it (`Sign::Noticed`). For a need the whole effect that asks for it is taken out: the boards
//! have it met already. Only one that nothing in the turn brings about (`decided_already`) is taken
//! out alone. Any other fails, or is in `LISTED`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

use super::board_filter::{ATTACHED_TO, Filter, again};
use super::can_attack::can_attack;
use super::described::in_play;
use super::described::{label, lasting_words, parts};
use super::every_word::{
    Board, Case, InPlayNow, MOST, PLAIN, card_of, defs, effects, on_threads, scripts, stack,
};
use super::inert::SOLROCK;
use super::*;
use crate::cards::{CardDef, CardEffect, Script};
use crate::engine::continuous::Source;
use crate::engine::{AttachAmong, Command, Condition, Effect, LookTo, Outcome, Pause, Pokemons};
use crate::game::action::{ConditionKind, Zone};
use crate::solver::by_thinning::without_thinning_or;
use crate::solver::describe::{NotKnown, PARTS_READ, Reader, Word, describe};
use crate::solver::forward::{Found, With, forward_with};
use crate::solver::odds_with_known_cards;
use crate::solver::{Expand, Place, Question, Thinning};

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
    /// The word's name (`label`).
    named: &'static str,
    part: Option<&'static str>,
    reader: Reader,
}

impl Left {
    fn new(print: &'static str, (named, word): (&'static str, Word), part: Option<&'static str>) -> Left {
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
            named,
            part,
            reader,
        }
    }
}

/// Every word of this turn's text and every part of its description, by name, with the cards that have it.
fn every_part() -> Parts {
    let mut out = Parts::new();
    for def in defs() {
        let this_turn = of_this_turn(def);
        let mut names: HashMap<Word, &'static str> = HashMap::new();
        names.insert(Word::AttachedTo, ATTACHED_TO);
        let costs = def
            .continuous
            .iter()
            .filter(|e| matches!(e.source, Source::Attack(_)));
        let words = parts(this_turn).into_iter().flat_map(|(_, _, w)| w);
        for (text, word) in words.chain(costs.flat_map(lasting_words)) {
            let named: &'static str = label(&text).leak();
            names.insert(word, named);
            out.entry(named.into())
                .or_default()
                .push(Left::new(def.print, (named, word), None));
        }
        PARTS_READ.set(Some(Vec::new()));
        Reader::default().card(this_turn);
        for (word, part, kind) in PARTS_READ.take().unwrap() {
            let part = Some(&*part.leak());
            let named = names[&word];
            out.entry(format!("{named} {kind}"))
                .or_default()
                .push(Left::new(def.print, (named, word), part));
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

/// What the search with every part read says of each question asked so far (`read_by`).
type Base = Mutex<HashMap<(usize, usize), Option<(f64, bool)>>>;

/// How the forward search without the part shows it.
#[derive(Clone, Copy, PartialEq)]
enum Sign {
    /// Its odds are lower than with it, by more than thinning.
    Falls,
    /// Its odds are above the plain reference's, or cards it had counted as alike are told apart later:
    /// either fails the check of a board (`every_word::check`), which passes with the part read.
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
                    let read = read_by(&q, Reader::default());
                    base.lock().unwrap().insert((i, j), read);
                    read
                });
                let Some((read, read_apart)) = read else { continue };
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
                        // Above the reference both ways, or told apart both ways, says nothing of the part.
                        let above = |odds: f64| plain(&q).is_some_and(|most| odds > most + 1e-9);
                        let fails = apart || (odds > read + 1e-9 && above(odds));
                        fails && !read_apart && !above(read)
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
            Effect::Modes { modes, may } => {
                let mut at = may;
                let mut kept = Vec::new();
                for mode in modes {
                    let left: Vec<_> = mode.into_iter().map(|e| walk(e, says, is, l, any)).collect();
                    if let Some(step) = may {
                        // Without the step that may be left there is no choice, nor what follows from it.
                        left[step].as_ref()?;
                        at = Some(left[..step].iter().flatten().count());
                    }
                    kept.push(left.into_iter().flatten().collect());
                }
                Effect::Modes { modes: kept, may: at }
            }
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

/// For a word that is known but for a Knock Out it may bring: the issue that reads one.
fn waits(left: &[Left]) -> &'static str {
    let but_for_a_knock_out = |n: Option<NotKnown>| n.is_some_and(|n| !n.wholly);
    let so = left.iter().any(|l| {
        let def = crate::cards::of(l.print).unwrap();
        let mut steps = scripts(def).into_iter().flat_map(|(_, s)| effects(s));
        let mut lasting = def.continuous.iter();
        steps.any(|e| Word::of(e) == l.word && but_for_a_knock_out(describe(e).not_known))
            || lasting.any(|e| {
                Word::of_continuous(e) == l.word
                    && but_for_a_knock_out(Reader::default().continuous(e).not_known)
            })
    });
    if so {
        "; a Knock Out it may bring waits for #285"
    } else {
        ""
    }
}

/// The card file without all that asks for a need: the whole effect, or every text with the condition.
fn without_what_asks(l: Left) -> Option<&'static CardDef> {
    if !matches!(l.word, Word::Condition(_)) {
        return removed(Left::new(l.print, (l.named, l.word), None));
    }
    let is = |c: &Condition| Word::of_condition(c) == l.word;
    let mut def = of_this_turn(crate::cards::of(l.print).unwrap()).clone();
    let blank = |s: &mut Script| {
        s.conditions.clear();
        s.costs.clear();
        // The card can still be played, for nothing of the player's.
        s.steps = vec![crate::cards::dsl::opponents_active_is_now(
            ConditionKind::Poisoned,
        )];
    };
    match &mut def.effect {
        CardEffect::Item(s) | CardEffect::Supporter(s) => blank(s),
        CardEffect::Pokemon(p) => p.ability.iter_mut().for_each(|a| blank(&mut a.script)),
        CardEffect::Energy(e) => e.on_attach.iter_mut().for_each(|t| blank(&mut t.script)),
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    def.stadium_use.iter_mut().for_each(&blank);
    def.when_benched.iter_mut().for_each(|t| blank(&mut t.script));
    def.continuous.retain(|e| !e.when.as_ref().is_some_and(is));
    Some(Box::leak(Box::new(def)))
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
fn matters(
    left: &[Left],
    cases: &[&Case],
    made: &dyn Fn(Left) -> Option<&'static CardDef>,
    seen: &mut (u32, u32),
) -> Option<String> {
    for l in left {
        let Some(def) = made(*l) else {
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
                    |ask: &dyn Fn(&Question) -> Option<f64>| crate::cards::with_instead(def, || ask(&q));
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

/// A need the rules always meet: a player with no Pokémon in play has lost, and a Pokémon whose own Ability
/// it is, which passes, is in play as it is used.
fn always(name: &str, left: &[Left]) -> Option<String> {
    if name.ends_with(" needs any Pokémon in play") {
        return Some("a player with no Pokémon in play has lost".into());
    }
    let itself = |l: &Left| {
        let CardEffect::Pokemon(p) = &crate::cards::of(l.print).unwrap().effect else {
            return false;
        };
        let steps = p.ability.iter().flat_map(|a| &a.script.steps);
        steps.filter(|e| Word::of(e) == l.word).any(|e| match e {
            Effect::Attach { to, .. }
            | Effect::Look {
                to: LookTo::Pokemon(to),
                ..
            } => {
                matches!(to.among, AttachAmong::Of(Pokemons { only: None, .. }))
                    && to.filter.passes(card_of(l.print))
            }
            _ => false,
        })
    };
    (name.ends_with(" needs a Pokémon that passes in play") && left.iter().all(itself))
        .then(|| "the Pokémon whose Ability it is passes".into())
}

/// Whether the effect may put a Pokémon onto the opponent's Bench, so that there are more. No catch-all, and
/// each field named: a new effect, or a new field of one (whose deck it searches), says which it is.
fn adds_to_their_bench(e: &Effect) -> bool {
    /// Cards that leave play for a Bench may be the opponent's; every other place is off it.
    fn a_bench(to: &Zone) -> bool {
        match to {
            Zone::Bench => true,
            Zone::Hand
            | Zone::Deck
            | Zone::DeckTop
            | Zone::DeckBottom
            | Zone::Active
            | Zone::Discard
            | Zone::Prizes
            | Zone::LostZone
            | Zone::Stadium
            | Zone::Pending
            | Zone::Stack { on: _ }
            | Zone::Attached { on: _ } => false,
        }
    }
    match e {
        // The player's own cards, onto their own Bench if any.
        Effect::Discard {
            from: _,
            count: _,
            filter: _,
        }
        | Effect::Search {
            from: _,
            filter: _,
            count: _,
            to: _,
            reveal: _,
        }
        | Effect::Look {
            count: _,
            filter: _,
            take: _,
            to: _,
            reveal: _,
            rest: _,
        }
        | Effect::DrawUntil { hand_size: _ }
        | Effect::DrawFor { count: _, each: _ }
        | Effect::EvolveSkippingStage1
        | Effect::EvolveFromDeck { filter: _ }
        | Effect::Attach {
            from: _,
            filter: _,
            count: _,
            to: _,
            different_types: _,
            to_hand: _,
            reveal: _,
        }
        | Effect::Devolve { filter: _ }
        | Effect::ShuffleDeck
        | Effect::BenchThis => false,
        // One comes to the Bench as another leaves it.
        Effect::SwitchActive {
            whose: _,
            filter: _,
            active: _,
        } => false,
        // Into the hand or the deck, never onto the Bench.
        Effect::Draw {
            count: _,
            instead: _,
            each_player: _,
        }
        | Effect::ShuffleHandIntoDeck { each_player: _ }
        | Effect::HandToDeckBottom { whose: _ }
        | Effect::OpponentDraws { count: _ } => false,
        Effect::Leave { what: _, to } => a_bench(to),
        // They move no card.
        Effect::SpecialCondition {
            whose: _,
            condition: _,
        }
        | Effect::Lockout(_)
        | Effect::ThisTurn(_)
        | Effect::Lasting(_)
        | Effect::SelfDamage { amount: _ }
        | Effect::AttackDamage { per: _, count: _ }
        | Effect::Damage {
            per: _,
            count: _,
            to: _,
        }
        | Effect::Counters {
            per: _,
            count: _,
            on: _,
        }
        | Effect::MoveCounters {
            count: _,
            from: _,
            one_source: _,
            to: _,
        }
        | Effect::Unclassified => false,
        // Those inside are asked on their own (`effects`).
        Effect::When {
            condition: _,
            then: _,
        }
        | Effect::FlipCoin { heads: _ }
        | Effect::Modes { modes: _, may: _ } => false,
    }
}

/// A need that no card file's effect can bring about in the player's turn.
fn never_brought_about(name: &str) -> Option<String> {
    let mut all = defs().flat_map(scripts).flat_map(|(_, s)| effects(s));
    (name.ends_with(" needs Bench(Opponents)") && !all.any(adds_to_their_bench))
        .then(|| "no effect puts a Pokémon onto the opponent's Bench".into())
}

/// A need that nothing in the player's turn brings about but the play itself or a Knock Out (#285): the
/// Prize cards left, what an earlier turn decided, and what an earlier step of the same play did.
fn decided_already(name: &str) -> bool {
    [
        " needs Prizes",
        " needs what an earlier turn decided",
        " needs Earlier(",
    ]
    .iter()
    .any(|need| name.contains(need))
}

/// What else is left out on a board by hand, so that the part is the only one that says it.
#[derive(Clone, Copy)]
enum Besides {
    Nothing,
    /// Every other move and change of the same card: they make the play worth it too.
    TheRest,
    /// This part of another card: it wants the same Pokémon.
    Of(&'static str, &'static str),
}

/// A board made by hand for a part the boards from the card files don't show.
struct ByHand {
    part: &'static str,
    print: &'static str,
    besides: Besides,
    /// Dudunsparce was the Active: it has retreated for its 3 Energy, drawn 3 of the cards that do nothing and
    /// gone into the deck. The retreat, still to be made, would want any Pokémon to bring in.
    after_the_retreat: bool,
    board: Board,
    goal: Goal,
    /// The odds worked out from the card text.
    odds: f64,
}

const ENERGY_SWITCH: &str = "MEG-115"; // a Basic Energy from 1 of your Pokémon to another
const WONDROUS_PATCH: &str = "PFL-94"; // Basic Psychic Energy, discard pile to a Benched Psychic Pokémon
const PSYCHIC: &str = "MEE-5";
const LIGHTNING: &str = "MEE-4";
const ABRA: &str = "MEG-54"; // Basic, Psychic, Retreat Cost 1
const NIGHT_STRETCHER: &str = "ASC-196"; // a Pokémon or a Basic Energy, discard pile to the hand
const SALVATORE: &str = "TEF-160"; // evolves a Pokémon from the deck, into a card with no Ability
const LUCARIO: &str = "30C-83"; // from Riolu, Fighting, no Ability
const DUNSPARCE: &str = "JTG-120";
const DUDUNSPARCE: &str = "PRE-80"; // draws 3, then goes into the deck with all its cards
const CYCLONE: &str = "PRE-128"; // 1 of your Pokémon and all attached cards into your hand
const KILOWATTREL: &str = "ASC-72"; // discards a Basic Lightning Energy from it: draws until 6
const EELEKTRIK: &str = "ASC-60"; // a Basic Lightning Energy, discard pile to a Benched Pokémon
const EXPLORERS_GUIDANCE: &str = "PRE-107"; // of the top 6, 2 to the hand, the others discarded
const METAGROSS_EX: &str = "DRI-145"; // Basic Psychic Energy, deck to a Psychic or Metal Pokémon
const LILLIE: &str = "ASC-192"; // the hand into the deck, then draws 8 (6 Prize cards left)
const JUDGE: &str = "POR-76"; // each player's hand into their deck, then draws 4
const CARMINE: &str = "PRE-103"; // discards the hand, then draws 5
const SWITCH: &str = "30C-127";
const BOSS_S_ORDERS: &str = "ASC-183"; // 1 of the opponent's Benched Pokémon becomes their Active
const FLUTTER_MANE: &str = "PRE-43"; // Active: the opponent's Active has no Abilities
const SHINX: &str = "POR-26";
const LUXIO: &str = "POR-27"; // evolves early while the opponent's Active is a Pokémon ex
const LUXRAY: &str = "POR-28";
const NIGHTTIME_MINE: &str = "ASC-197"; // Stadium: a Tera Pokémon's attacks cost {C} more
const WATCHTOWER: &str = "ASC-210"; // Stadium: Colorless Pokémon have no Abilities
const GENESECT: &str = "SFA-40"; // with a Tool, the opponent can't play ACE SPECs
const BLOWTORCH: &str = "PFL-86"; // a Fire Energy of the hand: discards a Tool of the opponent's
const FIRE: &str = "MEE-2";
const TOOL_SCRAPPER: &str = "ASC-212";
const PRECIOUS_TROLLEY: &str = "SSP-185"; // ACE SPEC: Basics from the deck to the Bench
const GREAT_TUSK: &str = "PRE-55"; // Basic, Ancient, Retreat Cost 3
const BOOSTER_CAPSULE: &str = "TEF-140"; // an Ancient Pokémon with it has no Special Conditions
const MIRAIDON_EX: &str = "TEF-122"; // Basic
const FESTIVAL_GROUNDS: &str = "PRE-108"; // a Pokémon with Energy has no Special Conditions

fn by_hand() -> Vec<ByHand> {
    // Each a Pokémon's top card and what is attached, the Active first; the deck is `deck` and `fillers`
    // cards that do nothing. The turn's draw, one of those, is in the hand too.
    let board = |pokemon: &[(&'static str, &[&'static str])],
                 hand: &[&'static str],
                 deck: &[&'static str],
                 fillers: usize| Board {
        pokemon: pokemon
            .iter()
            .map(|(top, attached)| InPlayNow {
                stack: stack(top),
                attached: attached.to_vec(),
            })
            .collect(),
        hand: hand.to_vec(),
        deck: [deck, &vec![FILLER_STAGE_2; fillers]].concat(),
        ..Board::default()
    };
    let energy = |on: Option<&str>, at_least| Goal::EnergyAttached {
        pokemon: on.map(name),
        energy: Vec::new(),
        at_least,
    };
    let any_attach = crate::cards::testing::ANY_ENERGY_ATTACH_ITEM;
    let attach = crate::cards::testing::ENERGY_ATTACH_ITEM;
    let dudunsparce: &[(&'static str, &[&'static str])] =
        &[(RIOLU, &[]), (DUDUNSPARCE, &[]), (DRAW_2_POKEMON, &[])];
    vec![
        // Riolu and Abra are both among the 2 the Supporter draws of the 6. Wondrous Patch puts the Energy on
        // Abra, and Energy Switch moves it to Riolu. Wondrous Patch wants Abra as well.
        ByHand {
            part: "Attach from AnotherPokemon needs any Pokémon in play, several",
            print: ENERGY_SWITCH,
            besides: Besides::Of(WONDROUS_PATCH, "Attach needs a Pokémon that passes on the Bench"),
            after_the_retreat: true,
            board: Board {
                discard: vec![PSYCHIC],
                ..board(
                    &[(SOLROCK, &[])],
                    &[BENCH_DRAW_SUPPORTER, WONDROUS_PATCH, ENERGY_SWITCH],
                    &[RIOLU, ABRA],
                    5,
                )
            },
            goal: energy(Some(RIOLU), 1),
            odds: 1.0 / 15.0,
        },
        // Solrock or Dunsparce, one of the 2 drawn of the 5, is the one Benched Pokémon the Energy can go to.
        ByHand {
            part: "Attach needs any Pokémon on the Bench",
            print: any_attach,
            besides: Besides::Nothing,
            after_the_retreat: true,
            board: board(
                &[(RIOLU, &[])],
                &[BENCH_DRAW_SUPPORTER, any_attach],
                &[SOLROCK],
                5,
            ),
            goal: energy(None, 1),
            odds: 7.0 / 10.0,
        },
        // Hariyama, Asleep, is devolved: Makuhita is awake and retreats, and its Energy is taken back.
        ByHand {
            part: "Devolve changes SpecialConditions",
            print: DEVOLVE_ITEM,
            besides: Besides::Nothing,
            after_the_retreat: false,
            board: Board {
                asleep: true,
                ..board(
                    &[(HARIYAMA, &[FIGHTING; 3]), (RIOLU, &[]), (SOLROCK, &[])],
                    &[DEVOLVE_ITEM, NIGHT_STRETCHER],
                    &[],
                    6,
                )
            },
            goal: in_hand(FIGHTING, 1),
            odds: 1.0,
        },
        // Lucario is drawn, 5 of the 15 pairs. Or Riolu is, without it, 4 of them: Salvatore puts Lucario on
        // it from the deck, and the Devolve Item takes it off, into the hand.
        ByHand {
            part: "Devolve needs a Pokémon that passes in play",
            print: DEVOLVE_ITEM,
            besides: Besides::Nothing,
            after_the_retreat: false,
            board: board(
                &[(DRAW_2_POKEMON, &[])],
                &[SALVATORE, DEVOLVE_ITEM],
                &[RIOLU, LUCARIO],
                4,
            ),
            goal: in_hand(LUCARIO, 1),
            odds: 9.0 / 15.0,
        },
        // The Energy goes onto Dudunsparce, which draws 3 of the 5 and goes into the deck with it and
        // Dunsparce: 2 of those 5 are drawn.
        ByHand {
            part: "Leave moves Attached(Any) → Deck (Yours, This)",
            print: DUDUNSPARCE,
            besides: Besides::Nothing,
            after_the_retreat: false,
            board: Board {
                discard: vec![FIGHTING],
                ..board(dudunsparce, &[any_attach], &[], 5)
            },
            goal: in_hand(FIGHTING, 1),
            odds: 2.0 / 5.0,
        },
        // Dudunsparce draws 3 of the 5 over Solrock, on the bottom, and its shuffle leaves it among 5.
        ByHand {
            part: "Leave moves PlaceInDeck(Either) → Deck (Yours, All)",
            print: DUDUNSPARCE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: Board {
                bottom: vec![SOLROCK],
                ..board(dudunsparce, &[], &[], 5)
            },
            goal: in_hand(SOLROCK, 1),
            odds: 2.0 / 5.0,
        },
        // The same for the Dunsparce under it: among the 4 there are then.
        ByHand {
            part: "Leave moves Stack → Deck (Yours, This)",
            print: DUDUNSPARCE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: board(dudunsparce, &[], &[], 5),
            goal: in_hand(DUNSPARCE, 1),
            odds: 2.0 / 4.0,
        },
        ByHand {
            part: "Leave moves Stack → Hand (Yours, Chosen)",
            print: CYCLONE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: board(&[(RIOLU, &[]), (DUDUNSPARCE, &[])], &[CYCLONE], &[], 5),
            goal: in_hand(DUNSPARCE, 1),
            odds: 1.0,
        },
        // Eelektrik takes the Energy the cost discards.
        ByHand {
            part: "Leave moves Attached(Any) → Discard (Yours, Chosen)",
            print: KILOWATTREL,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: board(
                &[(RIOLU, &[]), (KILOWATTREL, &[LIGHTNING]), (EELEKTRIK, &[])],
                &[],
                &[],
                8,
            ),
            goal: energy(Some(EELEKTRIK), 1),
            odds: 1.0,
        },
        // The Energy is among the 4 of the 6 that are discarded.
        ByHand {
            part: "Look moves Deck → Discard (Yours, Drawn)",
            print: EXPLORERS_GUIDANCE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: board(
                &[(MAKUHITA, &[]), (RIOLU, &[])],
                &[EXPLORERS_GUIDANCE, attach],
                &[FIGHTING],
                5,
            ),
            goal: energy(Some(RIOLU), 1),
            odds: 1.0,
        },
        // Of the two Energy shuffled in, one is among the 8 drawn of the 15, for the turn's attachment, and
        // one stays in the deck for X-Boot: 8 x 7 of the 105 pairs.
        ByHand {
            part: "ShuffleHandIntoDeck moves Hand → Deck (Yours, All)",
            print: LILLIE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: board(
                &[(RIOLU, &[]), (METAGROSS_EX, &[])],
                &[LILLIE, PSYCHIC, PSYCHIC],
                &[],
                12,
            ),
            goal: energy(None, 2),
            odds: 56.0 / 105.0,
        },
        // With 4 drawn it is better to attach one first: the other stays among the 10 left of 14.
        ByHand {
            part: "ShuffleHandIntoDeck moves Hand → Deck (Both, All)",
            print: JUDGE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: board(
                &[(RIOLU, &[]), (METAGROSS_EX, &[])],
                &[JUDGE, PSYCHIC, PSYCHIC],
                &[],
                12,
            ),
            goal: energy(None, 2),
            odds: 10.0 / 14.0,
        },
        // Academy at Night puts Solrock on top. Carmine discards the hand and draws it and 4 of the other 10.
        ByHand {
            part: "Search moves Hand → PlaceInDeck(Top) (Yours, Chosen)",
            print: ACADEMY_AT_NIGHT,
            besides: Besides::Nothing,
            after_the_retreat: false,
            board: board(
                &[(RIOLU, &[])],
                &[SOLROCK, CARMINE, ACADEMY_AT_NIGHT],
                &[BOSS_S_ORDERS],
                9,
            ),
            goal: Goal::And {
                parts: vec![in_hand(SOLROCK, 1), in_hand(BOSS_S_ORDERS, 1)],
            },
            odds: 4.0 / 10.0,
        },
        // Solrock, on the bottom, is found among the cards of the deck and put on top: the 2 drawn have it.
        ByHand {
            part: "Search moves PlaceInDeck(Either) → Deck (Yours, All)",
            print: CIPHERMANIACS_CODEBREAKING,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: Board {
                bottom: vec![SOLROCK],
                ..board(&[(DRAW_2_POKEMON, &[])], &[CIPHERMANIACS_CODEBREAKING], &[], 5)
            },
            goal: in_hand(SOLROCK, 1),
            odds: 1.0,
        },
        // Solrock, on the bottom, is one of 13 once the hand's card is shuffled in: 8 are drawn, then 2.
        ByHand {
            part: "ShuffleHandIntoDeck moves PlaceInDeck(Either) → Deck (Yours, All)",
            print: LILLIE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: Board {
                bottom: vec![SOLROCK],
                ..board(&[(DRAW_2_POKEMON, &[])], &[LILLIE], &[], 11)
            },
            goal: in_hand(SOLROCK, 1),
            odds: 10.0 / 13.0,
        },
        ByHand {
            part: "ShuffleHandIntoDeck moves PlaceInDeck(Either) → Deck (Both, All)",
            print: JUDGE,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: Board {
                bottom: vec![SOLROCK],
                ..board(&[(DRAW_2_POKEMON, &[])], &[JUDGE], &[], 11)
            },
            goal: in_hand(SOLROCK, 1),
            odds: 6.0 / 13.0,
        },
        ByHand {
            part: "SwitchActive moves Active → Bench (Yours, All)",
            print: SWITCH,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: board(&[(RIOLU, &[]), (MAKUHITA, &[])], &[SWITCH], &[], 5),
            goal: in_play(MAKUHITA, Place::Active),
            odds: 1.0,
        },
        // Luxio, played this turn, evolves again once Boss's Orders brings in the opponent's Pokémon ex.
        ByHand {
            part: "if OpponentsActive needs the opponent's Active",
            print: LUXIO,
            besides: Besides::Nothing,
            after_the_retreat: false,
            board: Board {
                their_bench: Some(MIRAIDON_EX),
                ..board(
                    &[(RIOLU, &[]), (SHINX, &[])],
                    &[LUXIO, LUXRAY, BOSS_S_ORDERS],
                    &[],
                    5,
                )
            },
            goal: in_play(LUXRAY, Place::InPlay),
            odds: 1.0,
        },
        ByHand {
            part: "SwitchActive moves Bench → Active (Opponents, Chosen)",
            print: BOSS_S_ORDERS,
            besides: Besides::Nothing,
            after_the_retreat: false,
            board: Board {
                their_bench: Some(MIRAIDON_EX),
                ..board(
                    &[(RIOLU, &[]), (SHINX, &[])],
                    &[LUXIO, LUXRAY, BOSS_S_ORDERS],
                    &[],
                    5,
                )
            },
            goal: in_play(LUXRAY, Place::InPlay),
            odds: 1.0,
        },
        // Genesect has no Tool any more, so an ACE SPEC can be played.
        ByHand {
            part: "Leave moves Attached(Any) → Discard (Opponents, Chosen)",
            print: BLOWTORCH,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: Board {
                theirs: Some(GENESECT),
                ..board(
                    &[(RIOLU, &[])],
                    &[BLOWTORCH, FIRE, PRECIOUS_TROLLEY],
                    &[SOLROCK],
                    5,
                )
            },
            goal: in_play(SOLROCK, Place::InPlay),
            odds: 1.0,
        },
        // Flutter Mane takes the Ability of the Active, which draws 2 of the 6 once it is on the Bench.
        ByHand {
            part: "SwitchActive moves Active → Bench (Opponents, All)",
            print: BOSS_S_ORDERS,
            besides: Besides::TheRest,
            after_the_retreat: false,
            board: Board {
                theirs: Some(FLUTTER_MANE),
                ..board(&[(DRAW_2_POKEMON, &[])], &[BOSS_S_ORDERS], &[SOLROCK], 5)
            },
            goal: in_hand(SOLROCK, 1),
            odds: 2.0 / 6.0,
        },
    ]
}

impl ByHand {
    fn start(&self) -> Session<'static> {
        if !self.after_the_retreat {
            return self.board.build();
        }
        let mut board = self.board.clone();
        let active = InPlayNow {
            stack: stack(DUDUNSPARCE),
            attached: vec![FIGHTING; 3],
        };
        board.pokemon.insert(0, active);
        let mut s = board.build();
        let me = &s.state().players[0];
        let (pokemon, to) = (me.active.as_ref().unwrap().stack[0], me.bench[0].stack[0]);
        s.submit(Command::Retreat { to }).unwrap();
        answer_only_choices(&mut s);
        s.submit(Command::UseAbility { pokemon }).unwrap();
        s.call(Outcome::Cards(prints(&[FILLER_STAGE_2; 3]))).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].bench.is_empty());
        s
    }

    /// The forward search's odds, those without the part alone, those with what is left out besides, and
    /// those with neither.
    fn odds(&self, parts: &Parts) -> [f64; 4] {
        let of = |named: &str, print: &str| {
            let all = parts.get(named).unwrap_or_else(|| panic!("no part {named}"));
            let l = all.iter().find(|l| l.print == print);
            let l = l.unwrap_or_else(|| panic!("{print} has no {named}"));
            (l.word, l.part.unwrap())
        };
        let own = of(self.part, self.print);
        let besides: Vec<(Word, &'static str)> = match self.besides {
            Besides::Nothing => Vec::new(),
            Besides::TheRest => {
                let all = parts.values().flatten().filter(|l| l.print == self.print);
                let all = all.filter_map(|l| Some((l.word, l.part?)));
                all.filter(|(word, part)| (*word, *part) != own && !part.starts_with("Need("))
                    .collect()
            }
            Besides::Of(print, named) => vec![of(named, print)],
        };
        let both = [&besides[..], &[own]].concat();
        let s = self.start();
        [Vec::new(), vec![own], besides, both].map(|without| {
            let reader = Reader {
                without: without.leak(),
                ..Reader::default()
            };
            let (odds, apart) = read_by(&asked(s.record(), &self.goal), reader).unwrap();
            assert!(!reader.without.is_empty() || !apart, "{}", self.part);
            odds
        })
    }
}

/// Each board by hand has the odds of the card text and of the plain reference, and they fall without the
/// part.
#[test]
fn a_board_by_hand_shows_its_part() {
    let parts = every_part();
    let mut wrong = Vec::new();
    for case in by_hand() {
        let [odds, alone, besides, without] = case.odds(&parts);
        let s = case.start();
        let most = plain(&asked(s.record(), &case.goal));
        println!(
            "{}: {odds}, without it {alone}; with the others left out {besides}, without it {without}",
            case.part
        );
        let right = super::close(odds, case.odds) && most.is_none_or(|most| super::close(odds, most));
        if !right || without > besides - 1e-9 || besides > odds + 1e-9 {
            wrong.push(case.part);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Listed for the owner, each with why no board's odds fall without it, though the engine's change with the
/// effect. Each has a board (`listed_boards`).
const LISTED: [(&str, &str); 5] = [
    (
        "AttackCost needs a Pokémon that passes in play",
        "only a Stadium that makes attacks dearer has one: it is wanted gone, whichever Pokémon it is for",
    ),
    (
        "NoAbilities needs a Pokémon that passes in play",
        "only a Stadium that takes Abilities away has one: it is wanted gone, whichever Pokémon it is for",
    ),
    (
        "NoAceSpec needs a card on this Pokémon",
        "the opponent's Pokémon is in the way, and its Tool is taken, whether or not its need is read",
    ),
    (
        "NoSpecialConditions needs a Pokémon that passes in play",
        "it is the Active: one that comes in or evolves has no Special Condition",
    ),
    (
        "NoSpecialConditions needs a card on this Pokémon",
        "it helps only when who is Active matters, and every Energy is wanted then",
    ),
];

/// A board for each of `LISTED` where the line has to deal with the need, and its odds by hand.
fn listed_boards() -> [(Board, Goal, f64); 5] {
    let on = |top, attached: &[&'static str]| InPlayNow {
        stack: stack(top),
        attached: attached.to_vec(),
    };
    let board = |pokemon: Vec<InPlayNow>, hand: &[&'static str], deck: &[&'static str]| Board {
        pokemon,
        hand: hand.to_vec(),
        deck: [deck, &[FILLER_STAGE_2; 5]].concat(),
        ..Board::default()
    };
    let attack = &card_of(TERA_POKEMON).attacks[0].name;
    let makuhita_active = || in_play(MAKUHITA, Place::Active);
    [
        // Nighttime Mine makes the Tera Pokémon's attack cost {C} more, until another Stadium is played.
        (
            Board {
                stadium: Some(NIGHTTIME_MINE),
                ..board(
                    vec![on(TERA_POKEMON, &[FIGHTING])],
                    &[PLAIN_STADIUM, FIGHTING],
                    &[],
                )
            },
            can_attack(TERA_POKEMON, attack),
            1.0,
        ),
        // The same for Dudunsparce, Colorless, whose Ability is back: it draws 3 of the 6.
        (
            Board {
                stadium: Some(WATCHTOWER),
                ..board(
                    vec![on(RIOLU, &[]), on(DUDUNSPARCE, &[])],
                    &[PLAIN_STADIUM],
                    &[SOLROCK],
                )
            },
            in_hand(SOLROCK, 1),
            3.0 / 6.0,
        ),
        // Genesect has no Tool any more, so an ACE SPEC can be played.
        (
            Board {
                theirs: Some(GENESECT),
                ..board(
                    vec![on(RIOLU, &[])],
                    &[TOOL_SCRAPPER, PRECIOUS_TROLLEY],
                    &[SOLROCK],
                )
            },
            in_play(SOLROCK, Place::InPlay),
            1.0,
        ),
        // Great Tusk, Ancient and Asleep, recovers and retreats for its 3 Energy.
        (
            Board {
                asleep: true,
                ..board(
                    vec![on(GREAT_TUSK, &[FIGHTING; 3]), on(MAKUHITA, &[])],
                    &[BOOSTER_CAPSULE],
                    &[],
                )
            },
            makuhita_active(),
            1.0,
        ),
        // Abra, Asleep, recovers once it has the Energy, which is drawn 2 times in 6, and retreats for it.
        (
            Board {
                asleep: true,
                ..board(
                    vec![on(ABRA, &[]), on(MAKUHITA, &[]), on(DRAW_2_POKEMON, &[])],
                    &[FESTIVAL_GROUNDS],
                    &[FIGHTING],
                )
            },
            makuhita_active(),
            2.0 / 6.0,
        ),
    ]
}

/// The search finds each line, with the need read or not.
#[test]
fn a_listed_part_changes_no_odds_and_they_are_right() {
    let parts = every_part();
    for ((name, _), (board, goal, by_hand)) in LISTED.iter().zip(listed_boards()) {
        let s = board.build();
        let q = asked(s.record(), &goal);
        let most = plain(&q).unwrap();
        assert!(super::close(most, by_hand), "{name}: {most}");
        let here = |l: &&Left| {
            let theirs = [board.theirs, board.stadium];
            board.hand.contains(&l.print) || theirs.contains(&Some(l.print))
        };
        let need = parts[*name].iter().find(here).unwrap();
        for reader in [Reader::default(), need.reader] {
            let (odds, _) = read_by(&q, reader).unwrap();
            assert!(super::close(odds, by_hand), "{name}: {odds}");
        }
    }
}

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

/// Which of the parts the full run asks about: all, or with `SHARE=0/2` and `SHARE=1/2` a half each, to run
/// side by side.
fn share() -> (usize, usize) {
    let Ok(share) = std::env::var("SHARE") else {
        return (0, 1);
    };
    let (nth, of) = share.split_once('/').expect("SHARE=0/2");
    (nth.parse().unwrap(), of.parse().unwrap())
}

/// Every word and every part of its description by name, with the cards that have it.
type Parts = BTreeMap<String, Vec<Left>>;

/// The parts a filter picks, and those whose excuse rests on every card file: a change to any may end it.
fn picked(filter: &Filter, parts: &Parts) -> Result<Parts, String> {
    let words = parts.iter().map(|(name, of)| (name.as_str(), of[0].named));
    let picked = filter.parts(&words.collect())?;
    let again = |name: &str| !picked.contains(name) && never_brought_about(name).is_some();
    let again: Vec<&String> = parts.keys().filter(|name| again(name)).collect();
    println!(
        "{} words and parts picked of {}, and {} always checked again, {again:?}: {} left out",
        picked.len(),
        parts.len(),
        again.len(),
        parts.len() - picked.len() - again.len()
    );
    let asked = |name: &String| picked.contains(name.as_str()) || again.contains(&name);
    let of_them = parts.iter().filter(|(name, _)| asked(name));
    Ok(of_them.map(|(name, of)| (name.clone(), of.clone())).collect())
}

/// The boards the parts are judged on, whichever parts are asked.
struct Boards {
    singles: Vec<Case>,
    to_draw: Vec<Case>,
    pairs: Vec<Case>,
    three: Vec<Case>,
}

/// Every word and every part of its description, or those a filter picks. Prints which board shows it, or
/// why none can, and the time.
#[test]
#[ignore = "the full run, by hand (about 15 minutes)"]
fn the_odds_fall_without_each_part_of_each_word() {
    let began = std::time::Instant::now();
    let parts = every_part();
    let asked = match Filter::of_this_run() {
        None => parts.clone(),
        Some(filter) => picked(&filter, &parts).unwrap_or_else(|why| panic!("{why}")),
    };
    let (nth, of) = share();
    let left: Vec<(String, Vec<Left>)> = asked.into_iter().skip(nth).step_by(of).collect();
    println!("{} words and parts of {}", left.len(), parts.len());
    let mine: BTreeSet<String> = left.iter().map(|(name, _)| name.clone()).collect();
    let boards = Boards {
        singles: super::every_word::cases(),
        to_draw: super::every_word::to_draw(),
        pairs: super::every_pair::all_cases(),
        three: super::every_pair::three_cards(),
    };
    let (_, open) = verdicts(left, &parts, &boards);
    println!("{} s in all", began.elapsed().as_secs());
    let open: BTreeSet<&str> = open.iter().map(String::as_str).collect();
    let listed = LISTED.iter().map(|(name, _)| *name);
    let listed: BTreeSet<&str> = listed.filter(|name| mine.contains(*name)).collect();
    let wrong: Vec<&str> = open.symmetric_difference(&listed).copied().collect();
    assert!(
        wrong.is_empty(),
        "not shown and with no reason, or listed and shown: {wrong:#?}\n{}",
        again("the_odds_fall_without_each", "WORD", wrong.iter().copied())
    );
}

/// How each part is shown or excused, and the parts that are neither.
fn verdicts(mut left: Vec<(String, Vec<Left>)>, parts: &Parts, boards: &Boards) -> (Told, Vec<String>) {
    let Boards {
        singles,
        to_draw,
        pairs,
        three,
    } = boards;
    let mut told = Told::new();
    let show = |what: &str, cases: &[Case], left: &mut Vec<_>| {
        let base = Base::default();
        settle(what, left, &|_, of| shown(of, cases, Sign::Falls, &base))
    };
    told.extend(show("shown by one card", singles, &mut left));
    told.extend(show("shown by one card and a card to draw", to_draw, &mut left));
    let hand = by_hand();
    let on_a_board_by_hand = |part: &str, is: &dyn Fn([f64; 4]) -> Option<String>| {
        let case = hand.iter().find(|case| case.part == part)?;
        is(case.odds(parts)).map(|how| format!("{}: {how}", case.print))
    };
    told.extend(settle("shown by a board made by hand", &mut left, &|part, _| {
        on_a_board_by_hand(part, &|[odds, alone, ..]| {
            (alone < odds - 1e-9).then(|| format!("{alone}, not {odds}"))
        })
    }));
    told.extend(settle(
        "said by another text on the board too, and shown with that left out",
        &mut left,
        &|part, _| {
            on_a_board_by_hand(part, &|[_, _, besides, without]| {
                (without < besides - 1e-9).then(|| format!("{without}, not {besides}"))
            })
        },
    ));
    told.extend(settle("always so", &mut left, &always));
    told.extend(settle("nothing brings it about", &mut left, &|name, _| {
        never_brought_about(name)
    }));
    told.extend(show("shown by three cards", three, &mut left));
    told.extend(show("shown by two cards", pairs, &mut left));
    let some_pairs: Vec<&Case> = pairs.iter().step_by(PAIRS_OF_THE_ENGINE).collect();
    // The odds the same on every board, and one at least that was asked.
    let same = |of: &[Left], made: &dyn Fn(Left) -> Option<&'static CardDef>| {
        let mut seen = (0, 0);
        let boards = [singles, to_draw, three].map(|cases| cases.iter().collect());
        let boards = boards.into_iter().chain([some_pairs.clone()]);
        let differs = boards
            .into_iter()
            .find_map(|cases: Vec<&Case>| matters(of, &cases, made, &mut seen));
        (differs.is_none() && seen.0 > 0)
            .then(|| format!("{} questions, {} more too big{}", seen.0, seen.1, waits(of)))
    };
    // Of a need: a board has it met already, so that it always holds says nothing.
    told.extend(settle(
        "the engine's odds are the same without the effect",
        &mut left,
        &|name, of| match name.contains(" needs ") {
            true => same(of, &without_what_asks),
            false => same(of, &removed),
        },
    ));
    told.extend(settle(
        "nothing in the turn brings it about, and the engine's odds are the same without it",
        &mut left,
        &|name, of| decided_already(name).then(|| same(of, &removed)).flatten(),
    ));
    for (what, cases) in [
        ("a check of one card fails without it", singles),
        ("a check of one card and a card to draw fails without it", to_draw),
    ] {
        let base = Base::default();
        told.extend(settle(what, &mut left, &|_, of| {
            shown(of, cases, Sign::Noticed, &base)
        }));
    }
    (told, left.into_iter().map(|(name, _)| name).collect())
}

/// A part has the verdict it has with every other asked beside it: its boards and its excuse don't depend
/// on what the filter leaves out. Two words, on some boards of one card.
#[test]
fn a_part_has_the_same_verdict_filtered_and_not() {
    let parts = every_part();
    let boards = Boards {
        singles: super::every_word::cases_of(ENERGY_SWITCH)
            .into_iter()
            .step_by(12)
            .collect(),
        to_draw: Vec::new(),
        pairs: Vec::new(),
        three: Vec::new(),
    };
    let ask = |word: &str| {
        let filter = Filter::new(None, Some(word), None).unwrap();
        verdicts(
            picked(&filter, &parts).unwrap().into_iter().collect(),
            &parts,
            &boards,
        )
    };
    let words = ["Attach from AnotherPokemon", "if OpponentsActive"];
    let (all, all_open) = ask(&words.join(";"));
    assert!(all.len() > 3 && !all_open.is_empty(), "{all:#?} {all_open:#?}");
    let mut told = Told::new();
    let mut open = BTreeSet::new();
    for word in words {
        let (its, its_open) = ask(word);
        // Asked again whatever the word is.
        assert!(its.keys().any(|part| part.ends_with(" needs Bench(Opponents)")));
        told.extend(its);
        open.extend(its_open);
    }
    assert_eq!(told, all);
    assert_eq!(open, all_open.into_iter().collect());
}
