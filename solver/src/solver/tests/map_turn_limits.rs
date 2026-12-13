//! The turn's Supporter and an Ability's by-name limit are pieces (ticket M6c 13, `docs/solver.md`,
//! "The map of ways", the limits of the turn): a way whose play is a Supporter needs "the
//! Supporter not played this turn", and an Ability with `only_one_per_turn_named` needs "no
//! Ability with that in its name used this turn"; once false, neither holds again this turn.
//! Each board is checked three ways (`map_active::checked`): never above the reference search,
//! never below the site's solver at any thinning level, and the dump naming the ways.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2, Active with no Energy
//! (it can't retreat); Riolu (MEG-76), Basic. Switch: "Switch your Active Pokémon with 1 of
//! your Benched Pokémon." Kieran (PRE-113), Supporter: "Choose 1: • Switch your Active Pokémon
//! with 1 of your Benched Pokémon. • During this turn, attacks used by your Pokémon do 30 more
//! damage …". Dawn (PFL-87), Supporter: "Search your deck for a Basic Pokémon, a Stage 1
//! Pokémon, and a Stage 2 Pokémon, reveal them, and put them into your hand. Then, shuffle
//! your deck." Pecharunt ex (SFA-39), Subjugating Chains: "Once during your turn, you may switch
//! 1 of your Benched Darkness Pokémon, except any Pecharunt ex, with your Active Pokémon. … You
//! can't use more than 1 Subjugating Chains Ability each turn." Pawniard (PR-SV-111) and
//! Poochyena (ASC-128), Basic Darkness, Retreat Cost 1. Lunatone (MEG-74), Lunar Cycle: "Once
//! during your turn, if you have Solrock in play, you may discard a Basic Fighting Energy card
//! from your hand in order to use this Ability. Draw 3 cards. You can't use more than 1 Lunar
//! Cycle Ability each turn." The rulebook: a player may play only 1 Supporter card during
//! their turn. Owner, 2026-12-02: with two Lunatone in play, still one Lunar Cycle a turn, and
//! benching another doesn't bring it back.

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::{LUNATONE, SOLROCK, SWITCH, contents};
use super::map_active::{checked, played, ways};
use super::map_draws::makuhita_stuck;
use super::*;
use crate::cards::testing::{BLANK_ITEM, as_you_saw_it, in_hand as hand_cards};
use crate::engine::{Command, Outcome, Pause, Pick, Session};
use crate::game::Id;
use crate::solver::Place;

const KIERAN: &str = "PRE-113";
const DAWN: &str = "PFL-87";
const PECHARUNT_EX: &str = "SFA-39";
const PAWNIARD: &str = "PR-SV-111";
const POOCHYENA: &str = "ASC-128";

fn active_is(s: &Session, print: &str) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(print)
}

fn benched(s: &Session, print: &str) -> Vec<Id> {
    s.state().players[0]
        .bench
        .iter()
        .filter(|pk| s.state().print_of(pk.stack[0]) == Some(print))
        .map(|pk| pk.stack[0])
        .collect()
}

/// The dump's line for the way named `way` (its first), with its status.
fn way_line<'a>(dump: &'a str, way: &str) -> &'a str {
    dump.lines()
        .find(|l| l.contains(&format!(" {way} → ")))
        .unwrap_or_else(|| panic!("no way {way}:\n{dump}"))
}

/// Going second at your first turn: Makuhita Active with no Energy, `bench` Benched, `hand` in
/// the hand with Hariyama. The decklist holds them once each (more where repeated), the rest
/// Hariyama, 6 of them prized.
fn board(bench: &[&'static str], hand: &[&'static str]) -> Session<'static> {
    let mut list: Vec<(&str, u32)> = vec![(MAKUHITA, 1)];
    for &p in bench.iter().chain(hand) {
        match list.iter_mut().find(|(q, _)| *q == p) {
            Some((_, n)) => *n += 1,
            None => list.push((p, 1)),
        }
    }
    let mut opening = vec![MAKUHITA];
    opening.extend_from_slice(bench);
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    your_turn_1_going_second(decklist(&list), &opening, bench.len(), &[HARIYAMA; 6], HARIYAMA)
}

/// Kieran from the hand played in its damage mode: the turn's Supporter is spent.
fn kieran_for_damage(s: &mut Session) {
    let card = hand_cards(s, KIERAN)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let Pause::Choice(c) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    s.answer(&[c.options[1].clone()]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
}

#[test]
fn with_a_supporter_played_kierans_way_is_dead_for_the_turn_and_switch_is_the_line() {
    let mut s = board(&[RIOLU], &[KIERAN, KIERAN, SWITCH]);
    kieran_for_damage(&mut s);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Switch"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
    assert!(
        answer
            .dump
            .contains("the Supporter not played this turn: doesn't hold, never again this turn"),
        "{}",
        answer.dump
    );
    assert!(
        way_line(&answer.dump, "Kieran, mode 1").contains("dead for the turn"),
        "{}",
        answer.dump
    );
}

#[test]
fn with_a_supporter_played_and_no_switch_kieran_gives_no_line() {
    let mut s = board(&[RIOLU], &[KIERAN, KIERAN]);
    kieran_for_damage(&mut s);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!((answer.floor, answer.ceiling), (0.0, 0.0), "{}", answer.dump);
    assert_eq!(answer.no_way.as_deref(), Some("Riolu in the Active Spot"));
    assert!(
        way_line(&answer.dump, "Kieran, mode 1").contains("dead for the turn"),
        "{}",
        answer.dump
    );
}

/// Riolu in the deck, Dawn and Kieran in the hand (and `more`): Dawn played first would take
/// Riolu, and Kieran would switch it up, but both are Supporters. The rest of the 60 is Basic
/// Fighting Energy, 6 of them prized face down, so Dawn's Stage 1 and Stage 2 searches have
/// nothing to take, and Dawn, the player's first look at their deck, finds Riolu unless it is
/// one of the 6 prizes among the 52 unseen cards.
fn dawn_and_kieran(more: &[&'static str]) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 1), (RIOLU, 1), (DAWN, 1), (KIERAN, 1)];
    let mut hand = vec![MAKUHITA, DAWN, KIERAN];
    for &card in more {
        list.push((card, 1));
        hand.push(card);
    }
    while hand.len() < 7 {
        hand.push(FIGHTING);
    }
    let mut deck = contents(&list);
    let used: u32 = deck.iter().map(|(_, n)| n).sum();
    deck.push((FIGHTING.into(), 60 - used));
    let s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    as_you_saw_it(&s, 0)
}

#[test]
fn two_supporter_ways_to_different_pieces_conflict_over_the_turns_supporter() {
    // Dawn is a way to Riolu in the hand (then benched), Kieran a way to Riolu in the Active
    // Spot; each needs the turn's Supporter. After Dawn, Kieran's way is dead for the turn, so
    // the read there never follows it (nor proposes it to the engine): Switch finishes it.
    let s = dawn_and_kieran(&[SWITCH]);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert!((answer.floor - 46.0 / 52.0).abs() < 1e-9, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Dawn", "bench", "Switch"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
    assert!(!answer.dump.contains("refused by the engine"), "{}", answer.dump);
    assert!(
        !answer.dump.contains("Kieran, mode 1 after Dawn"),
        "{}",
        answer.dump
    );
}

#[test]
fn with_no_switch_the_two_supporters_give_no_line() {
    // Kieran needs Riolu on the Bench, which only Dawn can bring: the two Supporters are never
    // played together, so no line, rather than a line the engine refuses.
    let s = dawn_and_kieran(&[]);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!((answer.floor, answer.ceiling), (0.0, 0.0), "{}", answer.dump);
    assert!(answer.line.is_empty());
    assert!(!answer.dump.contains("refused by the engine"), "{}", answer.dump);
    assert!(answer.dump.contains("by w"), "{}", answer.dump);
    assert!(
        answer
            .dump
            .contains("Dawn: past a chance step, the map read again"),
        "{}",
        answer.dump
    );
}

#[test]
fn after_one_subjugating_chains_the_other_pecharunt_exs_way_is_dead_for_the_turn() {
    // Two Pecharunt ex Benched: the first's Subjugating Chains switched Poochyena up. Pawniard
    // could be switched up by the second's, which hasn't used its Ability, but the by-name
    // limit is spent for the turn. Poochyena can't retreat (no Energy): 0%.
    let mut s = board(&[PECHARUNT_EX, PECHARUNT_EX, PAWNIARD, POOCHYENA], &[]);
    let first = benched(&s, PECHARUNT_EX)[0];
    s.submit(Command::UseAbility { pokemon: first }).unwrap();
    let poochyena = benched(&s, POOCHYENA)[0];
    while let Pause::Choice(_) = s.pause() {
        s.answer(&[Pick::Card(poochyena)]).unwrap();
    }
    assert!(active_is(&s, POOCHYENA));
    let answer = checked(&s, &in_play(PAWNIARD, Place::Active));
    assert_eq!((answer.floor, answer.ceiling), (0.0, 0.0), "{}", answer.dump);
    assert!(
        answer.dump.contains(
            "no Ability with \"Subjugating Chains\" in its name used this turn: doesn't hold, never again this turn"
        ),
        "{}",
        answer.dump
    );
    assert!(
        way_line(&answer.dump, "Pecharunt ex's Subjugating Chains").contains("dead for the turn"),
        "{}",
        answer.dump
    );
}

#[test]
fn after_one_lunar_cycle_the_other_lunatones_way_is_dead_for_the_turn() {
    // Lunatone and Solrock benched, Lunar Cycle used (no Switch among the 3 drawn); the other
    // Lunatone benched too, its Ability unused. Its Lunar Cycle would draw toward Switch, but
    // the by-name limit is spent: with no other draw or search, 0%.
    let mut s = makuhita_stuck(
        &[
            (LUNATONE, 2),
            (SOLROCK, 1),
            (FIGHTING, 3),
            (SWITCH, 2),
            (BLANK_ITEM, 4),
        ],
        &[LUNATONE, LUNATONE, SOLROCK, FIGHTING, FIGHTING],
        BLANK_ITEM,
    );
    for print in [LUNATONE, SOLROCK, LUNATONE] {
        s.submit(Command::PlayBasic {
            card: hand_cards(&s, print)[0],
        })
        .unwrap();
    }
    let first = benched(&s, LUNATONE)[0];
    s.submit(Command::UseAbility { pokemon: first }).unwrap();
    if let Pause::Choice(_) = s.pause() {
        s.answer(&[Pick::Card(hand_cards(&s, FIGHTING)[0])]).unwrap();
    }
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let (outcome, _) = chance
        .outcomes()
        .into_iter()
        .find(|(o, _)| matches!(o, Outcome::Cards(c) if !c.iter().any(|p| p == SWITCH)))
        .unwrap();
    s.call(outcome).unwrap();
    assert!(!hand_cards(&s, FIGHTING).is_empty());
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!((answer.floor, answer.ceiling), (0.0, 0.0), "{}", answer.dump);
    assert!(
        answer.dump.contains(
            "no Ability with \"Lunar Cycle\" in its name used this turn: doesn't hold, never again this turn"
        ),
        "{}",
        answer.dump
    );
    assert!(
        way_line(&answer.dump, "Lunatone's Lunar Cycle (a draw)").contains("dead for the turn"),
        "{}",
        answer.dump
    );
}
