//! Whether lower odds are lower only by thinning (`by_thinning.rs`, #269): the odds with no
//! play that only thins, against odds worked out by hand from the card text.

use super::can_attack::{active, attach};
use super::described::in_play;
use super::every_word::{Board, InPlayNow};
use super::inert::{SOLROCK, contents, play_first};
use super::*;

use crate::solver::by_thinning::without_thinning;
use crate::solver::{Expand, Place, Question, Thinning};

const SACRED_ASH: &str = "DRI-168"; // up to 5 Pokémon from the discard pile into the deck

/// The exhaustive search's odds, and with no play that only thins.
fn both(s: &Session, goal: &Goal) -> (f64, f64) {
    let record = s.record();
    let question = Question {
        cards: cards(),
        record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::NONE,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    };
    let plain = SpeedUps {
        transpositions: true,
        ..SpeedUps::NONE
    };
    without_thinning(&question, plain, 1_000_000).unwrap()
}

/// Your turn 2 going second, the prizes known: Riolu Active, `hand` in hand with `drawn`; the
/// deck is Solrock and 5 Mega Lucario ex once `drawn` is.
fn board(hand: &[&'static str], drawn: &'static str) -> Session<'static> {
    let mut opening = vec![RIOLU, POKE_PAD];
    opening.extend(hand);
    opening.resize(7, HARIYAMA);
    let mut list: Vec<(&str, u32)> = Vec::new();
    super::can_attack::add(&mut list, &opening);
    super::can_attack::add(&mut list, &[HARIYAMA; 7]);
    super::can_attack::add(&mut list, &[drawn]);
    list.extend([(SOLROCK, 1), (BLANK_STAGE_2, 5)]);
    let mut s = your_turn_1_going_second(contents(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    play_first(&mut s, POKE_PAD);
    next_turn(&mut s, drawn);
    s
}

/// Draw 4 Supporter: the hand's other cards (3 Hariyama, a Fighting Energy) are shuffled in with
/// the deck's 6, and 4 of the 10 are drawn: 4/10. The Energy attached first, 4 of 9; that is all
/// it does.
#[test]
fn an_energy_attached_before_the_hand_is_shuffled_in_only_thins() {
    let s = board(&[DRAW_4_SUPPORTER, FIGHTING], HARIYAMA);
    let others = s.state().players[0].hand.len() - 2;
    let deck = 6 + others + 1;
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, 4.0 / (deck - 1) as f64), "{exhaustive}");
    assert!(close(without, 4.0 / deck as f64), "{without}");
}

/// Hand Size Supporter draws until 6 are in hand: the Energy attached first is one card more to
/// draw, not a thinner deck. No command reads a card for the hand's size.
#[test]
fn a_play_that_makes_room_in_the_hand_for_another_draw_isnt_thinning() {
    let s = board(&[HAND_SIZE_SUPPORTER, FIGHTING], HARIYAMA);
    let left = s.state().players[0].hand.len() as u32 - 1;
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, (6 - (left - 1)) as f64 / 6.0), "{exhaustive}");
    assert_eq!(without, exhaustive);
}

/// Makuhita Benched is the goal's own card, and Riolu's Energy pays for its attack: neither only
/// thins, whatever is drawn after.
#[test]
fn a_play_the_goal_needs_isnt_thinning() {
    let s = board(&[MAKUHITA, DRAW_4_SUPPORTER], FIGHTING);
    let goal = Goal::And {
        parts: vec![in_play(MAKUHITA, Place::InPlay), in_hand(SOLROCK, 1)],
    };
    let hand = s.state().players[0].hand.len() as u32;
    // Everything but the Supporter, Makuhita and the Energy goes into the deck of 6.
    let (exhaustive, without) = both(&s, &goal);
    assert!(close(exhaustive, 4.0 / (6 + hand - 3) as f64), "{exhaustive}");
    // The Energy only thins, Makuhita doesn't.
    assert!(close(without, 4.0 / (6 + hand - 2) as f64), "{without}");
    let mut s = s;
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    let (_, attached) = both(&s, &goal);
    assert!(close(attached, exhaustive), "{attached}");
}

/// Sacred Ash shuffles 5 Solrock from the discard pile into the deck: Draw 2 Pokémon then draws
/// one more often. The deck could have given that draw without it, but a card it moved is what is drawn.
#[test]
fn a_play_that_puts_wanted_cards_into_the_deck_isnt_thinning() {
    let mut list: Vec<(&str, u32)> = vec![(SOLROCK, 7), (SACRED_ASH, 1), (DRAW_2_POKEMON, 1)];
    list.extend([(RIOLU, 1), (BLANK_STAGE_2, 7), (HARIYAMA, 7)]);
    let opening = [RIOLU, DRAW_2_POKEMON, SOLROCK, SOLROCK, SOLROCK, SOLROCK, SOLROCK];
    let mut s = your_turn_1_going_second(contents(&list), &opening, 1, &[HARIYAMA; 6], SACRED_ASH);
    next_turn(&mut s, HARIYAMA);
    let solrocks = crate::cards::testing::in_hand(&s, SOLROCK);
    let s = super::with_in_discard(&s, &solrocks);
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    // The 15 cards not seen are 2 Solrock and 13 others: 9 are the deck, 6 the prizes. No Solrock:
    // both cards drawn from the 14 are of those 9, not of the 5 put in, and neither is one of the 2.
    let by_hand = 1.0 - (9.0 * 8.0) / (14.0 * 13.0) * (13.0 * 12.0) / (15.0 * 14.0);
    assert!(close(exhaustive, by_hand), "{exhaustive}, {by_hand}");
    assert!(close(without, exhaustive), "{without}");
}

const MEOWTH_EX: &str = "POR-62"; // Basic; Benched from the hand, a Supporter from the deck
const CARMINE: &str = "PRE-103"; // Supporter: discard your hand, draw 5
const HILDA: &str = "WHT-84"; // Supporter: an Evolution Pokémon and an Energy from the deck

/// Riolu Active, the prizes known, `hand` and this turn's draw in hand.
fn riolu_with(hand: &[&'static str], deck: &[&'static str], knocked_out: bool) -> Session<'static> {
    let board = Board {
        pokemon: vec![InPlayNow {
            stack: vec![RIOLU],
            attached: Vec::new(),
        }],
        hand: hand.to_vec(),
        deck: [deck, &[BLANK_STAGE_2; 5]].concat(),
        knocked_out,
        ..Board::default()
    };
    board.build()
}

/// Meowth ex finds the deck's only Supporter, which Carmine then discards with the rest of the hand:
/// 5 of 6 cards drawn and not of 7. Each line discards its own whole hand.
#[test]
fn a_card_found_only_to_be_discarded_with_the_hand_thins() {
    let s = riolu_with(&[MEOWTH_EX, CARMINE], &[SOLROCK, DRAW_4_SUPPORTER], false);
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, 5.0 / 6.0), "{exhaustive}");
    assert!(close(without, 5.0 / 7.0), "{without}");
}

/// Knock Out Stamp Item shuffles the hand in and draws 5. Hariyama or Hilda, who finds it, is
/// among 5 of the 9, or of 8 with the Energy attached first. Without that the Energy may be in
/// the deck, so Hilda's second search asks for it: the line takes none.
#[test]
fn a_choice_only_the_line_without_the_play_has_is_answered() {
    let s = riolu_with(&[KNOCK_OUT_STAMP_ITEM, FIGHTING], &[HILDA, HARIYAMA], true);
    let (exhaustive, without) = both(&s, &in_hand(HARIYAMA, 1));
    assert!(close(exhaustive, 1.0 - 6.0 / 56.0), "{exhaustive}");
    assert!(close(without, 1.0 - 21.0 / 126.0), "{without}");
}
