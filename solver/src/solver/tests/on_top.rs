//! Cards put on top of the deck (#319): from the deck in an order the player picks (Ciphermaniac's
//! Codebreaking) and from the hand (Academy at Night), and what takes them on from there. The seam is the
//! forward search's odds, against odds worked out by hand from the card text and against the plain
//! reference (`every_word.rs`), which reads no description.

use super::described::{in_play, searched};
use super::every_word::{Board, By, Case, InPlayNow, Spot, cases_of};
use super::inert::{SOLROCK, SWITCH};
use super::looking::has;
use super::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F, STADIUM_DISCOUNT_POKEMON as DRAWS_1};
use crate::engine::{Command, Pause, Pick};
use crate::solver::Place;

const CARMINE: &str = "PRE-103"; // Supporter: discard your hand, draw 5
const BOSS: &str = "ASC-183";
const DREEPY: &str = "ASC-158";
const DRAKLOAK: &str = "ASC-159"; // the top 2: 1 to the hand, the other on the bottom
const SALVATORE: &str = "TEF-160"; // evolves one of your Pokémon with a card from the deck
const LUCARIO: &str = "30C-83"; // from Riolu, no Ability
const METAGROSS_EX: &str = "DRI-145"; // Basic Psychic Energy, deck to a Psychic or Metal Pokémon
const NIGHT_STRETCHER: &str = "ASC-196"; // a Pokémon or a Basic Energy from the discard pile
const CYRANO: &str = "SSP-170"; // up to 3 Pokémon ex from the deck
const PSYCHIC: &str = "MEE-5";

fn board(stacks: &[&[&'static str]], hand: &[&'static str], deck: &[&'static str], fillers: usize) -> Board {
    let of = |stack: &&[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    Board {
        pokemon: stacks.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck: [deck, &vec![F; fillers]].concat(),
        ..Board::default()
    }
}

fn all_of(prints: &[&str]) -> Goal {
    Goal::And {
        parts: prints.iter().map(|p| in_hand(p, 1)).collect(),
    }
}

const DRAWS_2: &[&[&str]] = &[&[DRAW_2_POKEMON]];

#[test]
fn a_later_draw_takes_one_or_both_cards() {
    let deck = [SOLROCK, BOSS];
    let hand = [CIPHERMANIACS_CODEBREAKING];
    has(board(DRAWS_2, &hand, &deck, 6), in_hand(SOLROCK, 1), 1.0);
    has(board(DRAWS_2, &hand, &deck, 6), all_of(&deck), 1.0);
    // Of three, one is left in the deck.
    let three = [SOLROCK, BOSS, MAKUHITA];
    has(board(DRAWS_2, &hand, &three, 6), all_of(&three), 0.0);
}

/// Drakloak sees both and takes 1; the other goes to the bottom.
#[test]
fn a_look_takes_one_of_them() {
    let recon: &[&[&str]] = &[&[DREEPY, DRAKLOAK]];
    let hand = [CIPHERMANIACS_CODEBREAKING];
    let deck = [SOLROCK, BOSS];
    has(board(recon, &hand, &deck, 6), in_hand(BOSS, 1), 1.0);
    has(board(recon, &hand, &deck, 6), all_of(&deck), 0.0);
}

/// Solrock is put on top, and Carmine discards the hand and draws it and 4 of the 10 others. The turn's
/// draw is a filler.
#[test]
fn a_card_put_back_from_the_hand_is_the_one_drawn_again() {
    let with = |stadium| Board {
        stadium,
        ..board(&[&[RIOLU]], &[SOLROCK, CARMINE], &[BOSS], 9)
    };
    has(with(Some(ACADEMY_AT_NIGHT)), all_of(&[SOLROCK, BOSS]), 4.0 / 10.0);
    has(with(None), all_of(&[SOLROCK, BOSS]), 0.0);
    // The Stadium played from the hand.
    let hand = [SOLROCK, CARMINE, ACADEMY_AT_NIGHT];
    has(
        board(&[&[RIOLU]], &hand, &[BOSS], 9),
        all_of(&[SOLROCK, BOSS]),
        4.0 / 10.0,
    );
}

/// The last given is on top. Of the 5 known cards that Carmine draws Boss's Orders is the fifth, and the sixth
/// once Solrock is on top.
#[test]
fn a_card_already_known_on_top_is_pushed_down() {
    let with = |top: &[&'static str]| Board {
        stadium: Some(ACADEMY_AT_NIGHT),
        top: top.to_vec(),
        ..board(&[&[RIOLU]], &[SOLROCK, CARMINE], &[], 6)
    };
    has(with(&[BOSS, F, F, F]), all_of(&[SOLROCK, BOSS]), 1.0);
    has(with(&[BOSS, F, F, F, F]), all_of(&[SOLROCK, BOSS]), 0.0);
    has(with(&[BOSS, F, F, F, F]), in_hand(BOSS, 1), 1.0);
}

/// Ciphermaniac's Codebreaking played, with the first of these on top and the second under it.
fn put_on_top(pokemon: &'static str, others: &[&'static str], first: &str, second: &str) -> Session<'static> {
    let hand = [&[CIPHERMANIACS_CODEBREAKING], others].concat();
    let mut s = board(&[&[pokemon]], &hand, &[SOLROCK, BOSS, MAKUHITA], 6).build();
    let card = hand_card(&s, CIPHERMANIACS_CODEBREAKING);
    s.submit(Command::PlayCard { card }).unwrap();
    s.answer(&[first, second].map(|p| Pick::Print(p.into()))).unwrap();
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("the order is asked");
    };
    let is_first = |pick: &&Pick| matches!(pick, Pick::Card(id) if s.state().print_of(*id) == Some(first));
    let next = choice.options.iter().find(is_first).unwrap().clone();
    s.answer(&[next]).unwrap();
    assert_eq!(s.state().players[0].deck.top.len(), 2);
    s
}

fn hand_card(s: &Session, print: &str) -> crate::game::Id {
    crate::cards::testing::in_hand(s, print)[0]
}

/// The Ability draws 1: the search puts the card asked for on top, and once they are there it is the first.
#[test]
fn the_order_decides_which_card_a_draw_takes() {
    for print in [SOLROCK, BOSS] {
        let hand = [CIPHERMANIACS_CODEBREAKING];
        let start = board(&[&[DRAWS_1]], &hand, &[SOLROCK, BOSS], 6);
        has(start, in_hand(print, 1), 1.0);
    }
    let boss = |s: Session<'static>| searched(&s, &in_hand(BOSS, 1), None).odds;
    assert_eq!(boss(put_on_top(DRAWS_1, &[], BOSS, SOLROCK)), 1.0);
    assert_eq!(boss(put_on_top(DRAWS_1, &[], SOLROCK, BOSS)), 0.0);
}

/// Poké Pad takes Makuhita and shuffles: 2 of the 8 cards left are drawn, not the 2 on top.
#[test]
fn a_shuffle_between_loses_the_places() {
    let mut s = put_on_top(DRAW_2_POKEMON, &[POKE_PAD], SOLROCK, BOSS);
    let both = all_of(&[SOLROCK, BOSS]);
    assert_eq!(searched(&s, &both, None).odds, 1.0);
    let card = hand_card(&s, POKE_PAD);
    s.submit(Command::PlayCard { card }).unwrap();
    s.answer(&[Pick::Print(MAKUHITA.into())]).unwrap();
    answer_only_choices(&mut s);
    assert!(s.state().players[0].deck.top.is_empty());
    let odds = searched(&s, &both, None).odds;
    assert!(close(odds, 1.0 / 28.0), "{odds}");
}

/// Riolu is Benched this turn, so only Salvatore evolves it, and only from the deck: the one Lucario is in the
/// hand.
#[test]
fn a_card_put_back_is_evolved_into_from_the_deck() {
    let with = |stadium| Board {
        stadium,
        ..board(&[&[SOLROCK]], &[RIOLU, LUCARIO, SALVATORE], &[], 6)
    };
    let goal = || in_play(LUCARIO, Place::InPlay);
    has(with(Some(ACADEMY_AT_NIGHT)), goal(), 1.0);
    has(with(None), goal(), 0.0);
}

/// One Energy is the turn's attachment; the other is attached from the deck.
#[test]
fn an_energy_put_back_is_attached_from_the_deck() {
    let with = |stadium| Board {
        stadium,
        pokemon: vec![InPlayNow {
            stack: super::every_word::stack(METAGROSS_EX),
            attached: Vec::new(),
        }],
        ..board(&[], &[PSYCHIC, PSYCHIC], &[], 6)
    };
    let goal = || Goal::EnergyAttached {
        pokemon: None,
        energy: Vec::new(),
        at_least: 2,
    };
    has(with(Some(ACADEMY_AT_NIGHT)), goal(), 1.0);
    has(with(None), goal(), 0.0);
}

/// Carmine discards Solrock, and the Night Stretcher drawn takes it back.
#[test]
fn a_card_is_taken_back_from_the_discard_pile_after_the_hand_goes() {
    has(
        board(&[&[RIOLU]], &[SOLROCK, CARMINE], &[NIGHT_STRETCHER, BOSS], 8),
        all_of(&[SOLROCK, BOSS]),
        // Both of the 10 are among the 5 drawn.
        (5.0 * 4.0) / (10.0 * 9.0),
    );
}

/// Academy at Night can always be used, whether or not a card on top helps. When it doesn't, the card it takes is
/// no cost to pay for, so no cards that a draw before it counted as alike are told apart while it is used.
#[test]
fn a_stadium_used_for_nothing_tells_no_cards_apart() {
    let kind = (Spot::Hand, Spot::DeckTop, By::Choice);
    let mut asked = 0;
    let on_top = |case: &Case| case.cards[0].1.1.first() == Some(&kind);
    for case in cases_of(CYRANO).into_iter().filter(on_top) {
        let s = case.board.build();
        let any_energy = |goal: &&Goal| matches!(goal, Goal::EnergyAttached { pokemon: None, .. });
        for goal in case.goals.iter().filter(any_energy) {
            // It checks that none are told apart.
            searched(&s, goal, None);
            asked += 1;
        }
    }
    assert!(asked > 0);
}

/// Two Drakloak look: with a card put on top, the first sees it and Solrock, the second Boss's Orders and a
/// filler. Without it the first sees both, and one goes to the bottom.
#[test]
fn a_card_put_on_top_keeps_one_look_from_seeing_both() {
    let recon: &[&[&str]] = &[&[DREEPY, DRAKLOAK], &[DREEPY, DRAKLOAK]];
    let with = |hand: &[&'static str], stadium| Board {
        top: vec![BOSS, SOLROCK],
        stadium,
        ..board(recon, hand, &[], 6)
    };
    let both = all_of(&[SOLROCK, BOSS]);
    has(with(&[F], None), both.clone(), 0.0);
    has(with(&[F], Some(ACADEMY_AT_NIGHT)), both.clone(), 1.0);
    has(with(&[F, ACADEMY_AT_NIGHT], None), both, 1.0);
}

/// The Riolu in play since last turn takes a Lucario from the hand; the other Riolu, Benched this turn, only one
/// from the deck.
#[test]
fn a_card_put_back_evolves_the_one_the_hand_cannot() {
    let with = |hand: &[&'static str]| {
        board(
            &[&[RIOLU]],
            &[&[RIOLU, LUCARIO, LUCARIO, SALVATORE], hand].concat(),
            &[],
            6,
        )
    };
    let two = || Goal::InPlay {
        cards: crate::solver::CardGroup {
            names: vec![name(LUCARIO)],
            prints: Vec::new(),
        },
        at_least: 2,
        place: Place::InPlay,
    };
    has(with(&[]), two(), 0.0);
    has(with(&[ACADEMY_AT_NIGHT]), two(), 1.0);
}

/// The new Riolu is Active and can't leave: the older one, Benched, would take the Lucario from the hand, where
/// it doesn't help.
#[test]
fn a_card_put_back_evolves_the_active_the_hand_cannot() {
    let after_the_switch = |hand: &[&'static str]| {
        let hand = [&[RIOLU, SWITCH, LUCARIO, SALVATORE], hand].concat();
        let mut s = board(&[&[SOLROCK], &[RIOLU]], &hand, &[], 6).build();
        let new = hand_card(&s, RIOLU);
        s.submit(Command::PlayBasic { card: new }).unwrap();
        answer_only_choices(&mut s);
        let card = hand_card(&s, SWITCH);
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[Pick::Card(new)]).unwrap();
        answer_only_choices(&mut s);
        s
    };
    let odds = |hand: &[&'static str]| {
        searched(&after_the_switch(hand), &in_play(LUCARIO, Place::Active), None).odds
    };
    assert_eq!(odds(&[]), 0.0);
    assert_eq!(odds(&[ACADEMY_AT_NIGHT]), 1.0);
}
