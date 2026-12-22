//! Real lines (`docs/test-lines.md`): positions the owner gave with the line a good player
//! takes, each asked of the forward search. The expected odds are worked out from the card text
//! alone. A line whose cards have no card file yet waits in the document.

use super::can_attack::{active, attach, benched, can_attack, decklist};
use super::inert::{LUNATONE, SOLROCK, play_first};
use super::*;
use crate::solver::forward::{Found, Odds, forward};
use crate::solver::{Expand, Question, Thinning};

const NIGHT_STRETCHER: &str = "SFA-61"; // Item: a Pokémon or Basic Energy from the discard pile
const FIGHTING_GONG: &str = "ASC-187"; // Item: a Basic Fighting Energy or Basic Fighting Pokémon

/// The forward search's odds at the end of the session's record.
fn searched(s: &Session, goal: &Goal) -> Odds {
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
    match forward(&question, &|_| false, &mut |_| {}).unwrap() {
        Found::Odds(odds) => odds,
        Found::AlreadyTrue => panic!("already true"),
    }
}

/// Going second, your turn 2: Solrock Active with a Fighting Energy (Retreat Cost 1) and Riolu
/// on the Bench, both since last turn; this turn's attachment unused. In hand: Night Stretcher,
/// `lunatone`, 2 Boss's Orders and 2 Hariyama. The prizes are known. The deck's 45: 3 Mega
/// Lucario ex, 8 Fighting Energy, 2 Night Stretcher, 3 Fighting Gong, 29 that can't help.
fn solrock_active_with_the_energy(lunatone: &'static str) -> Session<'static> {
    let deck = decklist(&[
        (SOLROCK, 1),
        (RIOLU, 1),
        (LUNATONE, 1),
        (POKE_PAD, 1),
        (MEGA_LUCARIO_EX, 3),
        (FIGHTING, 9),
        (NIGHT_STRETCHER, 3),
        (FIGHTING_GONG, 3),
        (BOSSS_ORDERS, 4),
    ]);
    let hand = [
        SOLROCK,
        RIOLU,
        FIGHTING,
        POKE_PAD,
        NIGHT_STRETCHER,
        lunatone,
        BOSSS_ORDERS,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    let solrock = active(&s);
    attach(&mut s, FIGHTING, solrock);
    next_turn(&mut s, BOSSS_ORDERS);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().print_of(benched(&s, 0)), Some(RIOLU));
    s
}

/// Mega Lucario ex to attack with Aura Jab {F}, with only Riolu in play and no Energy in hand.
/// Bench Lunatone, retreat Solrock for Riolu (its Energy is discarded), Night Stretcher takes
/// that Energy back, Lunar Cycle discards it and draws 3: they must hold Mega Lucario ex and
/// something for the attachment (a Fighting Energy, Fighting Gong or Night Stretcher).
/// Of 45 cards, 3 are the first and 13 the second:
/// 1 - (C(42,3) + C(32,3) - C(29,3)) / C(45,3) = 234/2365.
#[test]
fn retreating_for_the_energy_lunar_cycle_discards() {
    let s = solrock_active_with_the_energy(LUNATONE);
    let odds = searched(&s, &can_attack(MEGA_LUCARIO_EX, "Aura Jab"));
    assert!(odds.whole);
    assert!((odds.odds - 234.0 / 2365.0).abs() < 1e-9, "{}", odds.odds);
}

/// The same with no Lunatone: nothing draws, so Mega Lucario ex never comes.
#[test]
fn without_lunatone_the_same_board_has_no_line() {
    let s = solrock_active_with_the_energy(HARIYAMA);
    let odds = searched(&s, &can_attack(MEGA_LUCARIO_EX, "Aura Jab"));
    assert!(odds.whole);
    assert_eq!(odds.odds, 0.0);
}

/// The choice of test line 7 with cards that have files: Ultra Ball could take Mega Lucario ex,
/// but Lillie's Determination shuffles it back, so playing it first only discards 2 cards that
/// can't help. Going second with 6 Prize cards: draw 8. The deck's 46 hold 10 Mega Lucario ex and
/// the 1 Fighting Gong wanted with it. Played first, the 8 come from 48 cards; kept, from 51
/// with Ultra Ball an eleventh way to Mega Lucario ex: 531273/3811606 against 2560711/19295850.
#[test]
fn ultra_ball_before_lillies_determination_shuffles_its_card_back() {
    let deck = decklist(&[
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (ULTRA_BALL, 1),
        (LILLIES_DETERMINATION, 1),
        (MEGA_LUCARIO_EX, 10),
        (FIGHTING_GONG, 1),
    ]);
    let hand = [
        SOLROCK,
        POKE_PAD,
        ULTRA_BALL,
        LILLIES_DETERMINATION,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[HARIYAMA; 6], HARIYAMA);
    play_first(&mut s, POKE_PAD);
    let goal = Goal::And {
        parts: vec![name_in_hand(MEGA_LUCARIO_EX), name_in_hand(FIGHTING_GONG)],
    };
    let odds = searched(&s, &goal);
    assert!(odds.whole);
    assert!((odds.odds - 531273.0 / 3811606.0).abs() < 1e-9, "{}", odds.odds);
}

fn name_in_hand(print: &str) -> Goal {
    Goal::InHand {
        cards: CardGroup {
            names: vec![name(print)],
            prints: Vec::new(),
        },
        at_least: 1,
    }
}
