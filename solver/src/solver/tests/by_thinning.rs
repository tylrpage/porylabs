//! Whether lower odds are lower only by thinning (`by_thinning.rs`, #269): the odds with no
//! play that only thins, against odds worked out by hand from the card text.

use super::can_attack::{active, attach};
use super::described::in_play;
use super::inert::{SOLROCK, contents, play_first};
use super::*;
use crate::solver::by_thinning::without_thinning;
use crate::solver::{Expand, Place, Question, Thinning};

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
