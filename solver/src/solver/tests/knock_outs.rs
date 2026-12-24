//! A line stops where the player takes a Prize card (#289, `docs/forward-search.md`, "Known but
//! for a Knock Out"), until a Knock Out is read with everything it does (#285). The seam is the
//! forward search's finished odds, with the bound and without it, against odds worked out by hand.
//!
//! **The board.** Lively Stadium gives each Basic Pokémon 30 more HP. The opponent's Active
//! Makuhita (80 HP) has 9 damage counters, so it is Knocked Out once another Stadium takes Lively
//! Stadium's place. Surfing Beach does, and once in a turn it switches the Active Water Pokémon
//! with a Benched one.

use super::bound::finished;
use super::described::in_play;
use super::every_word::{Board, InPlayNow};
use super::inert::{SOLROCK, contents};
use super::*;
use crate::cards::testing::{self, with_changes};
use crate::engine::{ChanceKind, Command, Outcome, Pause};
use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};
use crate::solver::Place;
use crate::solver::forward::Odds;

const LIVELY_STADIUM: &str = "SSP-180";
const SURFING_BEACH: &str = "MEG-129";
const TIMEPIECE: &str = "MEG-128"; // devolves an evolved Psychic Pokémon, the cards into the hand
const SWITCH: &str = "30C-127";
const ABRA: &str = "MEG-54"; // 50 HP
const KADABRA: &str = "MEG-55"; // 80 HP
const ALAKAZAM: &str = "MEG-56"; // 140 HP
const MUNKIDORI: &str = "ASC-99"; // with Darkness: moves up to 3 damage counters to the opponent's
const DARKNESS: &str = "MEE-7";
const WATER: [&str; 2] = ["SCR-39", "JTG-35"]; // Froakie and Lotad: Basic, no Ability

fn pokemon(stack: &[&'static str]) -> InPlayNow {
    InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    }
}

/// Lively Stadium in play, a Water Pokémon Active with no Energy, another Benched, Surfing Beach in
/// hand.
fn beach() -> Board {
    Board {
        pokemon: vec![pokemon(&[WATER[0]]), pokemon(&[WATER[1]])],
        stadium: Some(LIVELY_STADIUM),
        hand: vec![SURFING_BEACH],
        deck: vec![FILLER_STAGE_2; 8],
        ..Board::default()
    }
}

/// This many damage counters on this player's Active.
fn hurt(s: &Session, player: usize, count: u32) -> Session<'static> {
    let pokemon = s.state().players[player].active.as_ref().unwrap().stack[0];
    with_changes(s, vec![ChangeKind::Counters { pokemon, count }])
}

/// The finished odds, the same with the bound and without. The exhaustive search that goes on past a Prize
/// card taken finds more only where the answer names a play that ended a line.
fn odds(s: &Session, goal: &Goal) -> Odds {
    let [with, _] = finished(s, goal);
    assert!(with.work.told_apart.is_empty(), "{:?}", with.work.told_apart);
    let past = number(
        odds_with(
            cards(),
            s.record(),
            s.record().main_line_end(),
            goal,
            Horizon::ThisTurn,
            SpeedUps::ALL,
        )
        .unwrap()
        .0,
    );
    assert_eq!(
        with.odds < past - 1e-9,
        !with.ended_by_prizes.is_empty(),
        "{}, {past} past a Prize card taken, {:?}",
        with.odds,
        with.ended_by_prizes
    );
    with
}

fn second_active() -> Goal {
    in_play(WATER[1], Place::Active)
}

/// Playing Surfing Beach is all the goal asks: the Prize card taken for the Knock Out ends the line
/// with the goal met.
#[test]
fn the_goal_is_checked_where_a_prize_card_is_taken() {
    let s = hurt(&beach().build(), 1, 9);
    let found = odds(&s, &in_play(SURFING_BEACH, Place::InPlay));
    assert_eq!(found.odds, 1.0);
    assert!(found.ended_by_prizes.is_empty(), "{:?}", found.ended_by_prizes);
}

/// Surfing Beach has to be used after it is played, and the Prize card was taken by then: the only
/// line left is Draw 2's, which finds Switch among 8 cards in 2/8. With 5 counters nothing is
/// Knocked Out.
#[test]
fn no_play_is_made_after_a_prize_card_is_taken() {
    let board = Board {
        pokemon: [beach().pokemon, vec![pokemon(&[DRAW_2_POKEMON])]].concat(),
        deck: [&[SWITCH][..], &[FILLER_STAGE_2; 7]].concat(),
        ..beach()
    };
    let s = board.build();
    let found = odds(&hurt(&s, 1, 9), &second_active());
    assert!(close(found.odds, 2.0 / 8.0), "{}", found.odds);
    assert_eq!(found.ended_by_prizes, ["play Surfing Beach"]);
    let found = odds(&hurt(&s, 1, 5), &second_active());
    assert_eq!(found.odds, 1.0);
    assert!(found.ended_by_prizes.is_empty());
}

/// With one Prize card left the player wins the game by taking it: it ends before the goal is checked, so
/// the goal isn't reached (`docs/solver.md`, "From where, knowing what"). The play is named.
#[test]
fn a_last_prize_card_taken_ends_the_game_and_is_named() {
    let s = hurt(&beach().build(), 1, 9);
    let to = Loc {
        zone: Zone::LostZone,
        player: None,
    };
    let cards = s.state().players[0].prizes[1..].to_vec();
    let s = with_changes(&s, vec![ChangeKind::Move { cards, to }]);
    let [found, _] = finished(&s, &in_play(SURFING_BEACH, Place::InPlay));
    assert_eq!(found.odds, 0.0);
    assert_eq!(found.ended_by_prizes, ["play Surfing Beach"]);
}

/// Both players take a Prize card for the same play: the player's ends the line.
#[test]
fn a_prize_card_each_ends_the_line() {
    let board = Board {
        pokemon: [beach().pokemon, vec![pokemon(&[MAKUHITA])]].concat(),
        ..beach()
    };
    let s = hurt(&board.build(), 1, 9);
    let pokemon = s.state().players[0].bench[1].stack[0];
    let s = with_changes(&s, vec![ChangeKind::Counters { pokemon, count: 9 }]);
    let found = odds(&s, &second_active());
    assert_eq!(found.odds, 0.0);
    assert_eq!(found.ended_by_prizes, ["play Surfing Beach"]);
}

/// The same with the counters on the player's own Benched Makuhita: the opponent takes the Prize card, and
/// the line goes on to use Surfing Beach.
#[test]
fn a_prize_card_the_opponent_takes_ends_no_line() {
    let board = Board {
        pokemon: [beach().pokemon, vec![pokemon(&[MAKUHITA])]].concat(),
        ..beach()
    };
    let s = board.build();
    let pokemon = s.state().players[0].bench[1].stack[0];
    let s = with_changes(&s, vec![ChangeKind::Counters { pokemon, count: 9 }]);
    let found = odds(&s, &second_active());
    assert_eq!(found.odds, 1.0);
    assert!(found.ended_by_prizes.is_empty());
}

/// Alakazam (140 HP) with 100 damage devolves into Kadabra (80) or Abra (50), which is Knocked Out. The
/// cards taken off are in the hand, and pay for Ultra Ball.
#[test]
fn a_devolved_pokemon_knocked_out_ends_no_line() {
    let board = Board {
        pokemon: vec![pokemon(&[ABRA, KADABRA, ALAKAZAM]), pokemon(&[RIOLU])],
        hand: vec![TIMEPIECE, ULTRA_BALL],
        deck: [&[SOLROCK][..], &[FILLER_STAGE_2; 7]].concat(),
        counters: 10,
        ..Board::default()
    };
    let s = board.build();
    for goal in [
        in_hand(ALAKAZAM, 1),
        in_hand(SOLROCK, 1),
        in_play(RIOLU, Place::Active),
    ] {
        let found = odds(&s, &goal);
        assert_eq!(found.odds, 1.0, "{goal:?}");
        assert!(found.ended_by_prizes.is_empty());
    }
    // What it may bring is named.
    let named = &odds(&s, &in_hand(SOLROCK, 1)).not_supported;
    let timepiece = named.iter().find(|n| n.card == TIMEPIECE).expect("named");
    assert!(timepiece.this_turn && !timepiece.wholly);
}

/// Your turn 1 going second, once Poké Pad has shown that all 3 Riolu are prizes: the first Water Pokémon or
/// Munkidori Active, the second Benched, and these left in the hand.
fn every_riolu_prized(active: &'static str, hand: &[&'static str]) -> Session<'static> {
    let mut opening = vec![active, WATER[1], POKE_PAD];
    opening.extend(hand);
    opening.resize(7, PSYCHIC);
    let mut list: Vec<(&str, u32)> = vec![(RIOLU, 3), (PSYCHIC, 14)];
    super::can_attack::add(&mut list, &opening);
    let prizes = [RIOLU, RIOLU, RIOLU, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(contents(&list), &opening, 1, &prizes, PSYCHIC);
    let card = testing::in_hand(&s, POKE_PAD)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    loop {
        match s.pause().clone() {
            Pause::Commands(0) => return s,
            Pause::Chance(chance) if matches!(chance.kind, ChanceKind::Prizes { .. }) => {
                s.call(Outcome::Cards(prints(&prizes))).unwrap();
            }
            Pause::Chance(_) => s.roll().unwrap(),
            Pause::Choice(_) => s.answer(&[]).unwrap(),
            other => panic!("{other:?}"),
        }
    }
}

/// Munkidori, with Darkness and 3 damage counters to move, could Knock Out the opponent's Active. No
/// Prize card taken for it counts, so with every Riolu prized the answer is a final 0%, before any
/// play is tried.
#[test]
fn every_copy_prized_is_a_final_0_with_a_knock_out_to_make() {
    let s = every_riolu_prized(MUNKIDORI, &[DARKNESS, DRAW_4_SUPPORTER]);
    let s = hurt(&hurt(&with_on_active(&s, 0, &[DARKNESS]), 0, 3), 1, 7);
    let munkidori = s.state().players[0].active.as_ref().unwrap().stack[0];
    let ability = Command::UseAbility { pokemon: munkidori };
    assert!(s.legal_commands().contains(&(ability, Ok(()))));
    let [with, without] = finished(&s, &in_hand(RIOLU, 1));
    assert_eq!((with.odds, without.odds), (0.0, 0.0));
    assert_eq!(with.work.positions, 1);
    assert!(without.work.positions > 1);
}

/// Surfing Beach is played for the switch and a Prize card taken: it may be a Riolu, and Lillie's
/// Determination would shuffle it into the deck and draw it. Riolu is still called stuck there, by the
/// bound and by the search.
#[test]
fn a_prize_card_taken_isnt_shuffled_into_the_deck_and_drawn() {
    let s = every_riolu_prized(WATER[0], &[LIVELY_STADIUM, SURFING_BEACH, LILLIES_DETERMINATION]);
    let lively = testing::in_hand(&s, LIVELY_STADIUM)[0];
    let to = Loc {
        zone: Zone::Stadium,
        player: None,
    };
    let s = with_changes(
        &s,
        vec![ChangeKind::Move {
            cards: vec![lively],
            to,
        }],
    );
    let s = hurt(&s, 1, 9);
    let goal = Goal::And {
        parts: vec![second_active(), in_hand(RIOLU, 1)],
    };
    let [with, without] = finished(&s, &goal);
    assert_eq!((with.odds, without.odds), (0.0, 0.0));
    assert_eq!(with.work.positions, 1);
    assert!(without.work.positions > 1);
}

/// A question asked after the Knock Out, earlier in the turn: Surfing Beach is used as on any board.
#[test]
fn a_prize_card_taken_before_the_question_ends_no_line() {
    let mut s = hurt(&beach().build(), 1, 9);
    let card = testing::in_hand(&s, SURFING_BEACH)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    while s.pause() != &Pause::Commands(0) {
        match s.pause() {
            Pause::Chance(_) => s.roll().unwrap(),
            _ => testing::answer_only_choices(&mut s),
        }
    }
    let took = |a: &ActionKind| matches!(a, ActionKind::TakePrizes { player: 0, count: 1 });
    assert!(s.state().history.iter().any(|step| took(&step.action.kind)));
    let found = odds(&s, &second_active());
    assert_eq!(found.odds, 1.0);
    assert!(found.ended_by_prizes.is_empty());
}

/// Strange Timepiece can Knock Out a damaged Pokémon it devolves, not a damaged Basic beside one: Riolu
/// stays, so Switch needs no other Pokémon on the Bench, and Lotad is alike with the other cards of the deck.
/// Draw 4 shuffles Timepiece and the card drawn this turn in with the 9, and finds Switch in 4/11.
#[test]
fn a_damaged_basic_isnt_knocked_out_by_devolving() {
    let board = |counters| Board {
        pokemon: vec![pokemon(&[RIOLU]), pokemon(&[ABRA, KADABRA])],
        hand: vec![TIMEPIECE, DRAW_4_SUPPORTER],
        deck: [&[SWITCH, WATER[1]][..], &[FILLER_STAGE_2; 7]].concat(),
        counters,
        ..Board::default()
    };
    let goal = in_play(KADABRA, Place::Active);
    let [unhurt, hurt] = [0, 2].map(|counters| odds(&board(counters).build(), &goal));
    assert!(close(hurt.odds, 4.0 / 11.0), "{}", hurt.odds);
    assert_eq!(hurt.work.positions, unhurt.work.positions);
}
