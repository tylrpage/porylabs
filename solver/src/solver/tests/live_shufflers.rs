//! Live shufflers (#138): a card that can shuffle the hand into the deck counts only while a
//! copy may still be used this turn, and a card whose condition is fixed for the turn and
//! false is a blank card of its kind for the turn. Unfair Stamp: "You can use this card only
//! if any of your Pokémon were Knocked Out during your opponent's last turn."

use crate::cards::testing::{self, facing, with_damage, with_on_active};
use crate::engine::{Command, Pause, Session};
use crate::solver::inert::{Inert, InertAs};
use crate::solver::pieces::Needs;

use super::inert::contents;
use super::*;

/// Unfair Stamp's text, test-only while Unfair Stamp's own file waits to be registered.
const STAMP: &str = testing::KNOCK_OUT_STAMP_ITEM;
const PIKACHU_EX: &str = "PRE-28"; // Tail Whap {C}: 30

/// You go first with Makuhita (80 HP, `damage` on it) Active, one Benched and Unfair Stamp in
/// hand; their Pikachu ex Tail Whaps it on their turn 1. At your turn 2's commands: your
/// Makuhita was Knocked Out on their turn when `damage` is 60 or more.
fn after_their_attack(damage: u32) -> Session<'static> {
    let s = facing(&[MAKUHITA, MAKUHITA, STAMP], 1, &[PIKACHU_EX, FIGHTING], 0);
    let s = with_on_active(&s, 1, &[FIGHTING]);
    let yours = s.state().players[0].active.as_ref().unwrap().stack[0];
    let mut s = with_damage(&s, yours, damage);
    s.submit(Command::EndTurn).unwrap();
    s.roll().unwrap();
    s.submit(Command::Attack { attack: 0 }).unwrap();
    to_your_commands(&mut s); // prizes, the promote, your draw
    s
}

/// Rolls each chance and answers each choice with its first options, back to your commands.
fn to_your_commands(s: &mut Session) {
    loop {
        match s.pause().clone() {
            Pause::Commands(0) => return,
            Pause::Choice(choice) => {
                let picks: Vec<_> = choice.options.iter().take(choice.min as usize).cloned().collect();
                s.answer(&picks).unwrap();
            }
            _ => s.roll().unwrap(),
        }
    }
}

/// The inert cards for a goal of a Riolu in hand, with `stamps` Unfair Stamps in the decklist.
fn inert(stamps: u32) -> Inert {
    let list = contents(&[(STAMP, stamps), (MAKUHITA, 60 - stamps)]);
    let goal = in_hand(RIOLU, 1);
    Inert::new(cards(), &Needs::of(&goal), Some(&list), true).expect("inert cards")
}

fn stamp_inert_as(inert: &Inert) -> InertAs {
    let card = cards().of_print(STAMP).unwrap();
    inert.of(&Needs::of(&in_hand(RIOLU, 1)), STAMP, card)
}

#[test]
fn an_unfair_stamp_that_cant_be_played_this_turn_leaves_the_hand_settled_and_is_inert() {
    // No Knock Out on their turn: the Stamp can't be played all turn, so nothing can shuffle
    // the hand in, and it is a blank Item for the turn.
    let s = after_their_attack(0);
    let inert = inert(1);
    assert!(inert.settled(&s, cards(), 0));
    let InertAs::Blocked { bit, supporter, .. } = stamp_inert_as(&inert) else {
        panic!("a blockable Item");
    };
    assert!(!supporter);
    assert_ne!(inert.blocked(s.state(), cards(), 0) & (1 << bit), 0);
}

#[test]
fn a_playable_unfair_stamp_unsettles_the_hand_until_its_last_copy_is_played() {
    let mut s = after_their_attack(60);
    let inert = inert(1);
    assert!(!inert.settled(&s, cards(), 0));
    assert_eq!(inert.blocked(s.state(), cards(), 0), 0);
    let card = testing::in_hand(&s, STAMP)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    // Mid-effect, with the shuffle still ahead, it isn't settled.
    assert!(!inert.settled(&s, cards(), 0));
    to_your_commands(&mut s);
    // In the discard pile, which nothing in the decklist takes cards back from.
    assert!(s.state().players[0].discard.contains(&card));
    assert!(inert.settled(&s, cards(), 0));
}

#[test]
fn a_copy_that_may_still_reach_the_hand_keeps_an_item_shuffler_live() {
    let mut s = after_their_attack(60);
    let inert = inert(2);
    let card = testing::in_hand(&s, STAMP)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    to_your_commands(&mut s);
    // The other copy is still in the deck: it may be drawn and played this turn.
    assert!(!inert.settled(&s, cards(), 0));
}

/// You go first: Makuhita (60 damage on it) Active, one Benched; Unfair Stamp and 4 Makuhita
/// in hand; your deck also holds 2 Riolu, never drawn before. Their Pikachu ex (a Fighting
/// Energy attached) Knocks Out your Active with Tail Whap on their turn 1; you promote the
/// Benched one and draw a Makuhita. Their deck mixes 3 prints, so their draw of 2 from the
/// Stamp has several hands.
fn stamp_playable() -> Session<'static> {
    stamp_playable_with(STAMP)
}

fn stamp_playable_with(stamp: &'static str) -> Session<'static> {
    let yours = [MAKUHITA, MAKUHITA, stamp, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA];
    let theirs = [
        PIKACHU_EX, FIGHTING, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA,
    ];
    let s = testing::against(
        0,
        testing::Side {
            deck: contents(&[(MAKUHITA, 57), (stamp, 1), (RIOLU, 2)]),
            hand: &yours,
            bench: 1,
            prizes: &[MAKUHITA; 6],
            draw: MAKUHITA,
        },
        testing::Side {
            deck: contents(&[(PIKACHU_EX, 1), (FIGHTING, 20), (MAKUHITA, 29), (PSYCHIC, 10)]),
            hand: &theirs,
            bench: 0,
            prizes: &[MAKUHITA; 6],
            draw: MAKUHITA,
        },
    );
    let s = with_on_active(&s, 1, &[FIGHTING]);
    let yours = s.state().players[0].active.as_ref().unwrap().stack[0];
    let mut s = with_damage(&s, yours, 60);
    s.submit(Command::EndTurn).unwrap();
    s.call(crate::engine::Outcome::Cards(vec![MAKUHITA.into()]))
        .unwrap(); // their draw
    s.submit(Command::Attack { attack: 0 }).unwrap();
    loop {
        match s.pause().clone() {
            Pause::Commands(0) => return s,
            Pause::Choice(choice) => {
                let picks: Vec<_> = choice.options.iter().take(choice.min as usize).cloned().collect();
                s.answer(&picks).unwrap();
            }
            // Your draw: a Makuhita, so both Riolu are still in the deck.
            Pause::Chance(chance)
                if matches!(chance.kind, crate::engine::ChanceKind::Cards { player: 0, .. }) =>
            {
                s.call(crate::engine::Outcome::Cards(vec![MAKUHITA.into()]))
                    .unwrap()
            }
            _ => s.roll().unwrap(),
        }
    }
}

#[test]
fn a_playable_unfair_stamp_is_played_as_a_shuffle_and_draw_and_matches_the_reference_search() {
    // Card text: you shuffle your hand into your deck and draw 5. The hand holds no Riolu and
    // nothing else draws, so the line rules' one line is the Stamp, valued by its draw groups
    // as a shuffle-and-draw Supporter's is; the reference search tries every line.
    let s = stamp_playable();
    assert_eq!(
        crate::game::queries::knocked_out_last_turn(s.state(), 0),
        Some(true)
    );
    assert!(testing::in_hand(&s, RIOLU).is_empty());
    let goal = in_hand(RIOLU, 1);
    let started = std::time::Instant::now();
    let rules = match super::line_rules::answer(&s, &goal) {
        crate::solver::GoalAnswer::Odds { odds, .. } => odds,
        other => panic!("{other:?}"),
    };
    eprintln!("line rules: {rules} in {:?}", started.elapsed());
    let record = s.record().clone();
    let run = |speed_ups| {
        let started = std::time::Instant::now();
        let (odds, stats) = super::super::odds_with(
            cards(),
            &record,
            record.main_line_end(),
            &goal,
            Horizon::ThisTurn,
            speed_ups,
        )
        .unwrap();
        eprintln!(
            "{}: {} positions in {:?}",
            number(odds),
            stats.positions,
            started.elapsed()
        );
        (number(odds), stats.positions)
    };
    let (reference, plain) = run(SpeedUps::NONE);
    // Every speed-up, with their draw of 2 one outcome (`Search::opponents_unread`).
    let (fast, positions) = run(SpeedUps::ALL);
    assert!(rules > 0.0 && rules < 1.0, "{rules}");
    assert!((rules - reference).abs() < 1e-12, "{rules} vs {reference}");
    assert!((fast - reference).abs() < 1e-12, "{fast} vs {reference}");
    assert!(positions < plain, "{positions} vs {plain}");
    // The same board with a Supporter that shuffles the hand in and draws 4 instead: fewer
    // cards drawn, lower odds.
    let draw_4 = stamp_playable_with(testing::DRAW_4_SUPPORTER);
    assert!(super::draw_before_shuffle::reference(&draw_4, &goal) < reference);
}
