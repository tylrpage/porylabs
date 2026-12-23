//! Pokémon that evolve when the rulebook's timing rule says they can't (#282): what the forward
//! search takes to get there. Each expected number is worked out from the card text.

use super::described::in_play;
use super::every_word::{Board, InPlayNow, PLAIN};
use super::inert::SWITCH;
use super::*;
use crate::cards::testing::{BLANK_ITEM, DRAW_2_POKEMON, FILLER_STAGE_2};
use crate::solver::describe::{Reader, Word};
use crate::solver::forward::{Found, With, forward_with};
use crate::solver::{Expand, Place, Question, Thinning, odds_within};

const FOREST: &str = "ASC-188";
const BULBASAUR: &str = "MEG-1";
const IVYSAUR: &str = "MEG-2"; // Stage 1 {G}
const BOSSS_ORDERS: &str = "ASC-183";
const SHINX: &str = "POR-26";
const LUXIO: &str = "POR-27";
const LUXRAY: &str = "POR-28"; // Stage 2
const PIKACHU_EX: &str = "PRE-28";
const SALVATORE: &str = "TEF-160"; // evolves one of your Pokémon with a card from the deck
const MEGA_LUCARIO_EX: &str = "ASC-113"; // Stage 1 from Riolu, no Ability
const SNIVY: &str = "BLK-1";
const SERVINE: &str = "BLK-2"; // Stage 1
const SERPERIOR: &str = "POR-6"; // Stage 2, no Ability
const EEVEE: &str = "PRE-74"; // Boosted Evolution
const PLAIN_EEVEE: &str = "DLR-78"; // no Ability
const ESPEON: &str = "30C-69"; // {P}
const UMBREON: &str = "30C-91";
const TIMEPIECE: &str = "MEG-128"; // devolves a {P} Pokémon
const SHELMET: &str = "WHT-8";
const ACCELGOR: &str = "WHT-9";
const KARRABLAST: &str = "BLK-9";
const ESCAVALIER: &str = "BLK-60";
const PLAIN_KARRABLAST: &str = "JTG-9"; // no Ability

fn pokemon(stack: &[&'static str]) -> InPlayNow {
    InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    }
}

fn board(in_play: &[&[&'static str]], hand: &[&'static str]) -> Board {
    Board {
        pokemon: in_play.iter().copied().map(pokemon).collect(),
        hand: hand.to_vec(),
        deck: vec![FILLER_STAGE_2; 7],
        ..Board::default()
    }
}

/// The forward search's finished odds on the board, one word's description hidden.
fn hiding(board: &Board, goal: &Goal, hidden: Option<Word>) -> f64 {
    let s = board.build();
    let record = s.record().clone();
    let question = Question {
        cards: cards(),
        record: &record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    };
    let with = With {
        reader: Reader {
            hidden,
            ..Reader::default()
        },
        ..With::default()
    };
    match forward_with(&question, with, &|_| false, &mut |_| {}).unwrap() {
        Found::Odds(odds) => {
            assert!(odds.whole);
            assert!(odds.work.told_apart.is_empty(), "{:?}", odds.work.told_apart);
            odds.odds
        }
        Found::AlreadyTrue => panic!("already true"),
    }
}

fn odds(board: &Board, goal: &Goal) -> f64 {
    hiding(board, goal, None)
}

/// Bulbasaur and Ivysaur in hand, a Pokémon that draws 2 of the deck's 8 in play: Ivysaur is in
/// play this turn when one of the 2 is Forest of Vitality (2/8), and never without it.
#[test]
fn a_pokemon_played_this_turn_evolves_by_the_stadium_drawn() {
    let goal = in_play(IVYSAUR, Place::InPlay);
    let with = |card: &'static str| {
        let mut b = board(&[&[RIOLU], &[DRAW_2_POKEMON]], &[BULBASAUR, IVYSAUR]);
        b.deck.push(card);
        b
    };
    assert_eq!(odds(&with(FOREST), &goal), 0.25);
    assert_eq!(odds(&with(BLANK_ITEM), &goal), 0.0);
    // In play already, whoever's it is, it needs no draw.
    let mut there = with(BLANK_ITEM);
    there.stadium = Some(FOREST);
    assert_eq!(odds(&there, &goal), 1.0);
}

/// Luxio evolves the turn it evolved only against a Pokémon ex: Boss's Orders brings theirs in.
#[test]
fn the_opponents_benched_pokemon_ex_is_brought_in_for_it() {
    let goal = in_play(LUXRAY, Place::InPlay);
    let with = |card: &'static str| Board {
        their_bench: Some(PIKACHU_EX),
        ..board(&[&[SHINX]], &[LUXIO, LUXRAY, card])
    };
    assert_eq!(odds(&with(BOSSS_ORDERS), &goal), 1.0);
    assert_eq!(odds(&with(BLANK_ITEM), &goal), 0.0);
    // Its text isn't supported without the condition's description.
    let condition = Word::of_condition(&crate::cards::dsl::opponents_active_is(
        crate::cards::dsl::pokemon(),
    ));
    assert_eq!(hiding(&with(BOSSS_ORDERS), &goal, Some(condition)), 0.0);
}

/// Eevee played this turn evolves once it is Active: Riolu can't pay to retreat, so it takes Switch.
#[test]
fn a_switch_makes_the_one_that_evolves_early_active() {
    let goal = in_play(UMBREON, Place::InPlay);
    let with = |eevee, card| board(&[&[RIOLU]], &[eevee, UMBREON, card]);
    assert_eq!(odds(&with(EEVEE, SWITCH), &goal), 1.0);
    assert_eq!(odds(&with(EEVEE, BLANK_ITEM), &goal), 0.0);
    assert_eq!(odds(&with(PLAIN_EEVEE, SWITCH), &goal), 0.0);
}

/// Espeon devolves into Eevee, which Boosted Evolution lets evolve again, into Umbreon (TPCi Rules
/// Team, 2026-04-09).
#[test]
fn a_pokemon_is_devolved_to_evolve_into_another() {
    let goal = in_play(UMBREON, Place::InPlay);
    let with = |eevee, card| board(&[&[eevee, ESPEON]], &[UMBREON, card]);
    assert_eq!(odds(&with(EEVEE, TIMEPIECE), &goal), 1.0);
    assert_eq!(odds(&with(EEVEE, BLANK_ITEM), &goal), 0.0);
    assert_eq!(odds(&with(PLAIN_EEVEE, TIMEPIECE), &goal), 0.0);
}

/// Shelmet and Karrablast let each other evolve while both are in play: once one has, the other
/// has to wait. A third Karrablast keeps Shelmet's. The exhaustive search says the same.
#[test]
fn one_that_evolves_away_ends_the_others_leave_to() {
    let both = Goal::And {
        parts: vec![
            in_play(ACCELGOR, Place::InPlay),
            in_play(ESCAVALIER, Place::InPlay),
        ],
    };
    let hand = [SHELMET, KARRABLAST, ACCELGOR, ESCAVALIER];
    let two = board(&[&[RIOLU]], &hand);
    let third = board(&[&[RIOLU], &[PLAIN_KARRABLAST]], &hand);
    for (b, goal, expected) in [
        (&two, in_play(ACCELGOR, Place::InPlay), 1.0),
        (&two, in_play(ESCAVALIER, Place::InPlay), 1.0),
        (&two, both.clone(), 0.0),
        (&third, both, 1.0),
    ] {
        assert_eq!(odds(b, &goal), expected, "{goal:?}");
        let s = b.build();
        let record = s.record();
        let node = record.main_line_end();
        let turn = Horizon::ThisTurn;
        let plain = odds_within(cards(), record, node, &goal, turn, PLAIN, 100_000).unwrap();
        assert_eq!(plain.0, GoalOdds::Odds { odds: expected }, "{goal:?}");
    }
}

/// Salvatore evolves a Pokémon put into play or evolved this turn: the one it goes on is played first,
/// from the hand or once drawn (one of the 2 drawn of the deck's 9 is Riolu, and Mega Lucario ex isn't
/// the other: 1 - 1 and 7 of 36 pairs).
#[test]
fn the_pokemon_a_card_from_the_deck_evolves_is_played_first() {
    let mega = in_play(MEGA_LUCARIO_EX, Place::InPlay);
    let with = |pokemon: &[&[&'static str]], hand: &[&'static str], deck: &[&'static str]| {
        let mut b = board(pokemon, hand);
        b.deck.extend(deck);
        b
    };
    let makuhita: &[&'static str] = &["MEG-72"];
    let drawer: &[&'static str] = &[DRAW_2_POKEMON];
    let stage_2 = in_play(SERPERIOR, Place::InPlay);
    for (b, goal, expected) in [
        (
            with(&[makuhita], &[RIOLU, SALVATORE], &[MEGA_LUCARIO_EX]),
            &mega,
            1.0,
        ),
        (
            with(&[makuhita], &[RIOLU, BLANK_ITEM], &[MEGA_LUCARIO_EX]),
            &mega,
            0.0,
        ),
        (
            with(&[makuhita, drawer], &[SALVATORE], &[RIOLU, MEGA_LUCARIO_EX]),
            &mega,
            7.0 / 36.0,
        ),
        (
            with(&[&[SNIVY]], &[SERVINE, SALVATORE], &[SERPERIOR]),
            &stage_2,
            1.0,
        ),
        (
            with(&[&[SNIVY]], &[SERVINE, BLANK_ITEM], &[SERPERIOR]),
            &stage_2,
            0.0,
        ),
    ] {
        assert!(
            (odds(&b, goal) - expected).abs() < 1e-12,
            "{:?}: {}",
            b.hand,
            odds(&b, goal)
        );
        let s = b.build();
        let (record, turn) = (s.record(), Horizon::ThisTurn);
        let node = record.main_line_end();
        let plain = odds_within(cards(), record, node, goal, turn, PLAIN, 1_000_000).unwrap();
        let GoalOdds::Odds { odds: plain } = plain.0 else {
            panic!("{:?}", plain.0)
        };
        assert!((plain - expected).abs() < 1e-12, "{:?}: {plain}", b.hand);
    }
}

/// Snivy in play and 2 Servine and Forest of Vitality in hand: once the one in play evolves, a second
/// Snivy matters, 1 of the deck's 8 cards, of which 2 are drawn. A Snivy in play doesn't make it one
/// that can't help.
#[test]
fn another_one_to_evolve_is_wanted_while_one_is_in_play() {
    let mut goal = in_play(SERVINE, Place::InPlay);
    let Goal::InPlay { at_least, .. } = &mut goal else {
        unreachable!()
    };
    *at_least = 2;
    let with = |card: &'static str| {
        let mut b = board(&[&[SNIVY], &[DRAW_2_POKEMON]], &[SERVINE, SERVINE, card]);
        b.deck.push(SNIVY);
        b
    };
    assert_eq!(odds(&with(FOREST), &goal), 0.25);
    assert_eq!(odds(&with(BLANK_ITEM), &goal), 0.0);
}
