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
//! engine's own odds are the same with the effect or the condition taken out of the card file (`matters`),
//! for the player whose card it is at least (`only_for_the_opponent`), or a board's check fails without it
//! (`Sign::Noticed`). Any other fails, or is in `LISTED`. That the engine's odds are the same is only as good
//! as the boards: they have what a condition asks for already, so a condition the player's cards can
//! bring about gets a board by hand, where they have to.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

use super::described::in_play;
use super::described::{label, lasting_words, parts};
use super::every_word::{
    Board, Case, InPlayNow, MOST, PLAIN, Spot, card_of, defs, effects, on_threads, scripts, stack,
};
use super::inert::SOLROCK;
use super::*;
use crate::cards::{CardDef, CardEffect, Script};
use crate::engine::continuous::Source;
use crate::engine::{AttachAmong, Command, Condition, Effect, LookTo, Outcome, Pause, Pokemons};
use crate::game::action::ConditionKind;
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
    cases: &[Case],
    of: &dyn Fn(&Case) -> bool,
    seen: &mut (u32, u32),
) -> Option<String> {
    for l in left {
        let Some(def) = removed(*l) else {
            return Some(format!("the engine runs nothing of {} to leave out", l.print));
        };
        for case in cases
            .iter()
            .filter(|c| of(c) && c.cards.iter().any(|(p, _)| *p == l.print))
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

/// Whether the effect may put a Pokémon onto the opponent's Bench, so that there are more. No catch-all: a
/// new effect says which it is.
fn adds_to_their_bench(e: &Effect) -> bool {
    match e {
        // The player's own cards, onto their own Bench if any.
        Effect::Discard { .. }
        | Effect::Search { .. }
        | Effect::Look { .. }
        | Effect::Draw { .. }
        | Effect::DrawUntil { .. }
        | Effect::DrawFor { .. }
        | Effect::EvolveSkippingStage1
        | Effect::EvolveFromDeck { .. }
        | Effect::Attach { .. }
        | Effect::Devolve { .. }
        | Effect::ShuffleDeck => false,
        // One comes to the Bench as another leaves it.
        Effect::SwitchActive { .. } => false,
        // Never onto the Bench.
        Effect::ShuffleHandIntoDeck { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::Leave { .. } => false,
        // They move no card.
        Effect::SpecialCondition { .. }
        | Effect::Lockout(_)
        | Effect::ThisTurn(_)
        | Effect::Lasting(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Damage { .. }
        | Effect::Counters { .. }
        | Effect::MoveCounters { .. }
        | Effect::Unclassified => false,
        // Those inside are asked on their own (`effects`).
        Effect::When { .. } | Effect::FlipCoin { .. } | Effect::Modes(_) => false,
    }
}

/// A need that no card file's effect can bring about in the player's turn.
fn never_brought_about(name: &str) -> Option<String> {
    let mut all = defs().flat_map(scripts).flat_map(|(_, s)| effects(s));
    (name.ends_with(" needs Bench(Opponents)") && !all.any(adds_to_their_bench))
        .then(|| "no effect puts a Pokémon onto the opponent's Bench".into())
}

/// A need of an effect that does nothing for the player whose card it is: with the whole effect taken out,
/// the engine's odds are the same on every board where the card is the player's. What it needs is only
/// ever put there by the opponent.
fn only_for_the_opponent(name: &str, left: &[Left], cases: [&[Case]; 3]) -> Option<String> {
    if !name.contains(" needs ") {
        return None;
    }
    let whole: Vec<Left> = left.iter().map(|l| Left::new(l.print, l.word, None)).collect();
    let mut seen = (0, 0);
    for l in whole {
        let own = |c: &Case| {
            let mut placed = c.cards.iter();
            placed.all(|(p, route)| *p != l.print || route.0 != Spot::Opponents)
        };
        for cases in cases {
            if matters(&[l], cases, &own, &mut seen).is_some() {
                return None;
            }
        }
    }
    Some(format!(
        "on the player's side: {} questions, {} more too big",
        seen.0, seen.1
    ))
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
const SWITCH: &str = "30C-127";
const BOSS_S_ORDERS: &str = "ASC-183"; // 1 of the opponent's Benched Pokémon becomes their Active
const FLUTTER_MANE: &str = "PRE-43"; // Active: the opponent's Active has no Abilities
const SHINX: &str = "POR-26";
const LUXIO: &str = "POR-27"; // evolves early while the opponent's Active is a Pokémon ex
const LUXRAY: &str = "POR-28";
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
            part: "Leave moves PlaceInDeck → Deck (Yours, All)",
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
        // Solrock, on the bottom, is one of 13 once the hand's card is shuffled in: 8 are drawn, then 2.
        ByHand {
            part: "ShuffleHandIntoDeck moves PlaceInDeck → Deck (Yours, All)",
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
            part: "ShuffleHandIntoDeck moves PlaceInDeck → Deck (Both, All)",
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

    /// The forward search's odds, those with what is left out besides, and those without the part too.
    fn odds(&self, parts: &BTreeMap<String, Vec<Left>>) -> [f64; 3] {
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
        [Vec::new(), besides, both].map(|without| {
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
        let [odds, besides, without] = case.odds(&parts);
        let s = case.start();
        let most = plain(&asked(s.record(), &case.goal));
        println!(
            "{}: {odds}, {besides}, without {without}; plain {most:?}",
            case.part
        );
        let right = super::close(odds, case.odds) && most.is_none_or(|most| super::close(odds, most));
        if !right || without > besides - 1e-9 || besides > odds + 1e-9 {
            wrong.push(case.part);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Listed for the owner: no board can show these, though the engine's odds change without them.
const LISTED: [(&str, &str); 1] = [(
    "NoSpecialConditions needs a card on this Pokémon",
    "it helps only when who is Active matters, and every Energy is wanted then",
)];

/// Abra, Asleep, wakes up with an Energy attached under Festival Grounds and retreats for it: Fighting Energy
/// is drawn, 2 of 6. The line needs the Energy, and the search finds it whether or not the Stadium's
/// text is read to: the retreat wants it as well.
#[test]
fn an_energy_a_stadium_asks_for_is_wanted_by_the_retreat_too() {
    let of = |top| InPlayNow {
        stack: vec![top],
        attached: Vec::new(),
    };
    let board = Board {
        pokemon: [ABRA, MAKUHITA, DRAW_2_POKEMON].map(of).to_vec(),
        asleep: true,
        hand: vec![FESTIVAL_GROUNDS],
        deck: [&[FIGHTING][..], &[FILLER_STAGE_2; 5]].concat(),
        ..Board::default()
    };
    let goal = in_play(MAKUHITA, Place::Active);
    let s = board.build();
    let q = asked(s.record(), &goal);
    assert!(super::close(plain(&q).unwrap(), 2.0 / 6.0));
    let need = every_part()[LISTED[0].0][0];
    for reader in [Reader::default(), need.reader] {
        let (odds, _) = read_by(&q, reader).unwrap();
        assert!(super::close(odds, 2.0 / 6.0), "{odds}");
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

/// Every word and every part of its description. Prints which board shows it, or why none can, and the time.
#[test]
#[ignore = "the full run, by hand (about 15 minutes)"]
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
    let hand = by_hand();
    settle("shown by a board made by hand", &mut left, &|part, _| {
        hand.iter().find(|case| case.part == part).and_then(|case| {
            let [_, besides, without] = case.odds(&parts);
            (without < besides - 1e-9).then(|| format!("{}: {without}, not {besides}", case.print))
        })
    });
    settle("always so", &mut left, &always);
    settle("nothing brings it about", &mut left, &|name, _| {
        never_brought_about(name)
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
            let differs = boards
                .iter()
                .find_map(|cases| matters(of, cases, &|_| true, &mut seen));
            differs
                .is_none()
                .then(|| format!("{} questions, {} more too big{}", seen.0, seen.1, waits(of)))
        },
    );
    settle(
        "nothing for the player whose card it is",
        &mut left,
        &|name, of| only_for_the_opponent(name, of, [&singles, &to_draw, &some_pairs]),
    );
    show("shown by three cards", &three, &mut left);
    show("shown by two cards", &pairs, &mut left);
    for (what, cases) in [
        ("a check of one card fails without it", &singles),
        (
            "a check of one card and a card to draw fails without it",
            &to_draw,
        ),
    ] {
        let base = Base::default();
        settle(what, &mut left, &|_, of| shown(of, cases, Sign::Noticed, &base));
    }
    println!("{} s in all", began.elapsed().as_secs());
    let open: BTreeSet<&str> = left.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        open,
        LISTED.iter().map(|(name, _)| *name).collect(),
        "not shown and with no reason, or listed and shown"
    );
}
