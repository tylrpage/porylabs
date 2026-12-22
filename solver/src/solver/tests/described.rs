//! What each word does, described once (`describe.rs`, #266): each word's description hidden in
//! turn, and lines that need a reading the forward search didn't have. The seam is the forward
//! search's odds, against the plain search (every speed-up off, so it reads no description) or
//! odds worked out by hand from the card text.

use std::collections::{BTreeMap, BTreeSet};

use super::can_attack::{active, attach, benched};
use super::inert::{SOLROCK, contents, play_first};
use super::*;
use crate::cards::{self, CardDef, CardEffect, Script};
use crate::engine::{Effect, continuous::Source};
use crate::game::action::{ChangeKind, DeckPos};
use crate::solver::describe::{Reader, Word};
use crate::solver::forward::{Found, NotSupported, Odds, forward_reading};
use crate::solver::{Expand, Place, Question, Thinning, odds_within};

const SWITCH: &str = "MEG-130";
const GENESECT: &str = "SFA-40"; // ACE Nullifier: with a Tool, the opponent can't play ACE SPECs
const FLUTTER_MANE: &str = "PRE-43"; // Active: the opponent's Active has no Abilities
const PRECIOUS_TROLLEY: &str = "SSP-185"; // ACE SPEC Item: Basics from the deck to the Bench
const ENRICHING_ENERGY: &str = "SSP-191"; // provides {C}; attached from the hand: draw 4

fn question<'a>(record: &'a Record, goal: &'a Goal) -> Question<'a> {
    Question {
        cards: cards(),
        record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    }
}

/// The forward search's finished odds with this word hidden, if any.
fn searched(s: &Session, goal: &Goal, hidden: Option<Word>) -> Odds {
    let record = s.record().clone();
    match forward_reading(
        &question(&record, goal),
        Reader { hidden },
        &|_| false,
        &mut |_| {},
    )
    .unwrap()
    {
        Found::Odds(odds) => {
            assert!(odds.whole);
            assert!(odds.work.told_apart.is_empty(), "{:?}", odds.work.told_apart);
            odds
        }
        Found::AlreadyTrue => panic!("already true"),
    }
}

fn in_play(print: &str, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name(print)],
            prints: Vec::new(),
        },
        at_least: 1,
        place,
    }
}

// ---- each word hidden in turn --------------------------------------------------------------

/// The words of a script, those inside others too.
fn words_of(script: &Script) -> BTreeMap<String, Word> {
    fn walk(effect: &Effect, out: &mut BTreeMap<String, Word>) {
        match effect {
            Effect::ThisTurn(e) => {
                out.insert(format!("{:?}", e.kind), Word::of_continuous(e));
            }
            Effect::When { then, .. } => walk(then, out),
            Effect::FlipCoin { heads: Some(heads) } => walk(heads, out),
            Effect::Modes(modes) => modes.iter().flatten().for_each(|e| walk(e, out)),
            _ => {}
        }
        out.insert(format!("{effect:?}"), Word::of(effect));
    }
    let mut out = BTreeMap::new();
    script
        .costs
        .iter()
        .chain(&script.steps)
        .for_each(|e| walk(e, &mut out));
    out
}

/// Each part of a card: its name, whether it can run before this turn's goal is checked, and
/// its words. Read from the card file here, apart from the solver's own reading.
fn parts(def: &CardDef) -> Vec<(Option<String>, bool, BTreeMap<String, Word>)> {
    let card = cards().of_print(def.print).unwrap();
    let mut text: BTreeMap<String, Word> = BTreeMap::new();
    let mut out = Vec::new();
    match &def.effect {
        CardEffect::Item(s) | CardEffect::Supporter(s) => text.extend(words_of(s)),
        CardEffect::Energy(e) => text.extend(e.on_attach.iter().flat_map(|t| words_of(&t.script))),
        CardEffect::Pokemon(p) => {
            text.extend(p.ability.iter().flat_map(|a| words_of(&a.script)));
            for (attack, script) in &p.attacks {
                out.push((Some(attack.to_string()), false, words_of(script)));
            }
        }
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    text.extend(def.stadium_use.iter().flat_map(words_of));
    text.extend(def.when_benched.iter().flat_map(|t| words_of(&t.script)));
    for e in &def.continuous {
        let word = (format!("{:?}", e.kind), Word::of_continuous(e));
        match e.source {
            Source::Attack(attack) => out.push((Some(attack.into()), false, BTreeMap::from([word]))),
            _ => text.extend([word]),
        }
    }
    out.extend(
        def.when_damaged
            .iter()
            .map(|t| (None, false, words_of(&t.script))),
    );
    let ability = card.abilities.first().map(|a| a.name.clone());
    out.push((ability, true, text));
    out
}

/// Your turn 2 going second, the prizes known: Riolu Active (Retreat Cost 2), with a Fighting
/// Energy when `charged`, and Makuhita on the Bench since last turn; the turn's attachment and
/// Supporter unused. In hand: the card, a Hariyama and 2 Fighting Energy (1 when `charged`); in
/// the discard pile Solrock, a Fighting Energy and Poké Pad. The deck's 6: Solrock, Poké Pad,
/// Fighting Energy, 3 Mega Lucario ex.
fn small_board(card: &'static str, charged: bool) -> Session<'static> {
    let mut list = vec![
        (RIOLU, 1),
        (MAKUHITA, 1),
        (POKE_PAD, 2),
        (FIGHTING, 4),
        (SOLROCK, 2),
        (HARIYAMA, 7),
        (MEGA_LUCARIO_EX, 3),
    ];
    match list.iter_mut().find(|(p, _)| *p == card) {
        Some((_, n)) => *n += 1,
        None => list.push((card, 1)),
    }
    let hand = [RIOLU, MAKUHITA, POKE_PAD, FIGHTING, SOLROCK, card, HARIYAMA];
    let mut s = your_turn_1_going_second(contents(&list), &hand, 1, &[HARIYAMA; 6], FIGHTING);
    play_first(&mut s, POKE_PAD);
    if charged {
        let riolu = active(&s);
        attach(&mut s, FIGHTING, riolu);
    }
    next_turn(&mut s, FIGHTING);
    let first = |print| crate::cards::testing::in_hand(&s, print)[0];
    with_in_discard(&s, &[first(SOLROCK), first(FIGHTING)])
}

/// The plain search's odds, reading no description; `None` past the cap, or already true.
fn plain(s: &Session, goal: &Goal) -> Option<f64> {
    let record = s.record();
    let plain = SpeedUps {
        // Exact by what the engine does, not by a description: the same position twice.
        transpositions: true,
        ..SpeedUps::NONE
    };
    let end = record.main_line_end();
    let found = odds_within(cards(), record, end, goal, Horizon::ThisTurn, plain, 20_000);
    match found {
        Ok((GoalOdds::Odds { odds }, _)) => Some(odds),
        Ok((GoalOdds::AlreadyTrue, _)) | Err(super::super::SolveError::TooBig) => None,
        Err(e) => panic!("{e:?}"),
    }
}

/// Every card file's card on the small board: with nothing hidden, and with each of its words
/// hidden in turn. The parts that use the hidden word are named, those and no
/// other new ones; the odds never pass the plain search's, nor the search's own with it read.
#[test]
fn a_word_with_no_description_leaves_out_the_parts_that_use_it_and_names_them() {
    let goals = [
        (false, in_hand(SOLROCK, 1)),
        (false, in_play(MAKUHITA, Place::Active)),
        (false, in_play(SOLROCK, Place::InPlay)),
        (
            true,
            Goal::EnergyAttached {
                pokemon: name(MAKUHITA),
                energy: None,
                at_least: 2,
            },
        ),
    ];
    let (mut compared, mut lower) = (0, BTreeSet::new());
    let mut thinned = BTreeSet::new();
    for def in cards::defs() {
        let boards = [false, true].map(|charged| small_board(def.print, charged));
        let words: BTreeMap<String, Word> = parts(&def).into_iter().flat_map(|(_, _, w)| w).collect();
        let distinct: Vec<(&String, Word)> = {
            let mut seen = Vec::new();
            let new = |(_, w): &(&String, Word)| {
                !seen.contains(w) && {
                    seen.push(*w);
                    true
                }
            };
            words.iter().map(|(text, w)| (text, *w)).filter(new).collect()
        };
        for (charged, goal) in &goals {
            let s = &boards[*charged as usize];
            let Some(most) = plain(s, goal) else { continue };
            compared += 1;
            let read = searched(s, goal, None);
            assert!(
                read.odds <= most + 1e-9,
                "{}: {} over {most}",
                def.name,
                read.odds
            );
            if read.odds < most - 1e-9 {
                thinned.insert(def.name);
            }
            for (text, word) in &distinct {
                let hidden = searched(s, goal, Some(*word));
                let case = format!("{}, {goal:?}, without {text}", def.name);
                assert!(hidden.odds <= most + 1e-9, "{case}: {} over {most}", hidden.odds);
                assert!(
                    hidden.odds <= read.odds + 1e-9,
                    "{case}: {} over {}",
                    hidden.odds,
                    read.odds
                );
                if hidden.odds < read.odds - 1e-9 {
                    lower.insert(text.split([' ', '(']).next().unwrap().to_string());
                }
                let named = |odds: &Odds| -> BTreeSet<(Option<String>, bool)> {
                    let of_card = |n: &&NotSupported| n.card == def.print;
                    let why = |n: &&NotSupported| n.what.contains("hidden");
                    odds.not_supported
                        .iter()
                        .filter(|n| of_card(n) && why(n))
                        .map(|n| (n.part.clone(), n.this_turn))
                        .collect()
                };
                let uses: BTreeSet<_> = parts(&def)
                    .into_iter()
                    .filter(|(_, _, words)| words.values().any(|w| w == word))
                    .map(|(part, this_turn, _)| (part, this_turn))
                    .collect();
                assert_eq!(named(&hidden), uses, "{case}");
                assert!(named(&read).is_empty(), "{case}");
            }
        }
    }
    // The one kind of play left out: attaching an Energy and evolving Makuhita only so that 2
    // cards fewer are shuffled in before the draw.
    assert_eq!(thinned, BTreeSet::from(["Draw 4 Supporter", "Judge"]));
    println!("{compared} compared; odds fall without: {lower:?}");
    assert!(compared > 400, "{compared}");
    for word in [
        "Draw",
        "Search",
        "SwitchActive",
        "Attach",
        "MoveAttached",
        "Modifier",
    ] {
        assert!(
            lower.iter().any(|l| l == word),
            "{word}: hiding it changed nothing, {lower:?}"
        );
    }
}

/// Riolu Active (Retreat Cost 2) with a Fighting Energy since last turn, Makuhita on the Bench,
/// Enriching Energy in hand: attached, its {C} pays the rest and Riolu retreats, certain. With
/// "draw" hidden its text isn't supported and is named, and the Energy still pays.
#[test]
fn the_rest_of_a_card_counts_when_its_text_is_left_out() {
    let deck = contents(&[
        (RIOLU, 1),
        (MAKUHITA, 1),
        (FIGHTING, 1),
        (POKE_PAD, 1),
        (ENRICHING_ENERGY, 1),
        (HARIYAMA, 15),
    ]);
    let hand = [
        RIOLU,
        MAKUHITA,
        FIGHTING,
        POKE_PAD,
        ENRICHING_ENERGY,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    let goal = in_play(MAKUHITA, Place::Active);
    let read = searched(&s, &goal, None);
    assert_eq!((read.odds, read.not_supported), (1.0, Vec::new()));
    let draw = Word::of(&crate::cards::dsl::draw(1));
    let hidden = searched(&s, &goal, Some(draw));
    assert_eq!(hidden.odds, 1.0);
    let named: Vec<_> = hidden
        .not_supported
        .iter()
        .map(|n| (n.card.as_str(), n.this_turn))
        .collect();
    assert_eq!(named, [(ENRICHING_ENERGY, true)]);
}

/// A part whose effect isn't known is named with nothing hidden: the Unclassified Item's text.
#[test]
fn a_part_not_known_is_named() {
    let s = small_board(UNCLASSIFIED_ITEM, false);
    let odds = searched(&s, &in_hand(SOLROCK, 1), None);
    let named: Vec<_> = odds
        .not_supported
        .iter()
        .map(|n| (n.card.as_str(), n.this_turn))
        .collect();
    assert_eq!(named, [(UNCLASSIFIED_ITEM, true)]);
}

// ---- readings the forward search didn't have ------------------------------------------------

/// The opponent's Active Genesect has a Tool: no ACE SPEC can be played. Riolu is Active,
/// Flutter Mane on the Bench, Switch and Precious Trolley (ACE SPEC) in hand. Flutter Mane in the
/// Active Spot takes Genesect's Ability away, so Precious Trolley puts Solrock into play:
/// certain, the prizes holding none.
#[test]
fn an_ability_that_takes_away_the_one_in_the_way_helps() {
    let deck = |list: &[(&str, u32)]| contents(list);
    let mut s = against(
        1,
        Side {
            deck: deck(&[
                (RIOLU, 1),
                (FLUTTER_MANE, 1),
                (SWITCH, 1),
                (PRECIOUS_TROLLEY, 1),
                (POKE_PAD, 1),
                (SOLROCK, 1),
                (HARIYAMA, 14),
            ]),
            hand: &[
                RIOLU,
                FLUTTER_MANE,
                SWITCH,
                PRECIOUS_TROLLEY,
                POKE_PAD,
                HARIYAMA,
                HARIYAMA,
            ],
            bench: 1,
            prizes: &[HARIYAMA; 6],
            draw: HARIYAMA,
        },
        Side {
            deck: deck(&[(GENESECT, 1), (GUARD_TOOL, 1), (HARIYAMA, 18)]),
            hand: &[
                GENESECT, GUARD_TOOL, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA,
            ],
            bench: 0,
            prizes: &[HARIYAMA; 6],
            draw: HARIYAMA,
        },
    );
    play_first(&mut s, POKE_PAD);
    let s = with_on_active(&s, 1, &[GUARD_TOOL]);
    assert_eq!(s.state().print_of(benched(&s, 0)), Some(FLUTTER_MANE));
    let odds = searched(&s, &in_play(SOLROCK, Place::InPlay), None);
    assert_eq!(odds.odds, 1.0);
}

/// The last Fighting Energy is known to be on the bottom of the deck, under 5 blank
/// Supporters. The Draw 2 Pokémon's Ability alone draws 2 of those. The Item Search Item finds no
/// Item, nothing it finds is wanted, and it shuffles: 2 of the 6, one of them the Energy, 1/3.
#[test]
fn a_shuffle_brings_a_card_known_to_be_on_the_bottom_within_a_draws_reach() {
    let deck = contents(&[
        (DRAW_2_POKEMON, 1),
        (ITEM_SEARCH_ITEM, 2),
        (FIGHTING, 1),
        (BLANK_SUPPORTER, 15),
    ]);
    let hand = [
        DRAW_2_POKEMON,
        ITEM_SEARCH_ITEM,
        ITEM_SEARCH_ITEM,
        FIGHTING,
        BLANK_SUPPORTER,
        BLANK_SUPPORTER,
        BLANK_SUPPORTER,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[BLANK_SUPPORTER; 6], BLANK_SUPPORTER);
    play_first(&mut s, ITEM_SEARCH_ITEM);
    let energy = crate::cards::testing::in_hand(&s, FIGHTING);
    let s = with_changes(
        &s,
        vec![ChangeKind::ToDeck {
            cards: energy,
            pos: DeckPos::Bottom,
        }],
    );
    let odds = searched(&s, &in_hand(FIGHTING, 1), None);
    assert!((odds.odds - 1.0 / 3.0).abs() < 1e-9, "{}", odds.odds);
}
