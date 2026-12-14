//! A way's needs are made lazily (#200, ADR 0014, "Needs are made lazily"): following a way
//! whose needs don't all hold makes no line by itself; each way to its first need not holding
//! is an open way in the one ranking, at any depth. A need a later need's line undid is made
//! again, and the way's next order of its needs is listed when the ranking reaches it, so no
//! end is dropped for the order its needs were made in.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76),
//! Basic. Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon." Item Recovery
//! Item (test-only): "Put an Item card from your discard pile into your hand." Item Recovery
//! Pokémon (test-only), Basic: "Once during your turn, you may put an Item card from your
//! discard pile into your hand." Hand Reset Search Item (test-only): "Discard your hand.
//! Then, search your deck for a Basic Pokémon, reveal it, and put it into your hand. Then,
//! shuffle your deck." A player benches a Basic Pokémon from their hand (rulebook); "Once
//! during your turn" limits each Pokémon to one use a turn. The prizes are known (all
//! Hariyama), so a search of the deck has no chance step.

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::line_rules::question;
use super::map_active::{checked, played, ways};
use super::*;
use crate::cards::testing::{
    HAND_RESET_SEARCH_ITEM, ITEM_RECOVERY_ITEM, ITEM_RECOVERY_POKEMON, in_hand as hand_cards, prints,
    with_in_discard,
};
use crate::engine::{Command, Outcome, Pause, Session};
use crate::solver::map::{Limits, MapAnswer, map_answer_with};
use crate::solver::{Place, Question, Thinning};

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

fn riolu_is_active(s: &Session) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(RIOLU)
}

/// Dawn (PFL-87), played first to take nothing: the player's first look at their deck, so a
/// later search of it has no `Prizes` chance.
const DAWN: &str = "PFL-87";

/// Going second at the first turn: Makuhita Active with no Energy (no Energy in the decklist,
/// so it can't retreat), `recovery` (Item Recovery Pokémon, benched; or Item Recovery Item, in
/// the hand, with another Makuhita benched), Hand Reset Search Item and Hariyama in the hand,
/// Switch in the discard pile, Riolu only in the deck. Dawn was played, taking nothing (the
/// prizes are the 6 Hariyama).
fn order_board(recovery: &'static str) -> Session<'static> {
    let pokemon = recovery == ITEM_RECOVERY_POKEMON;
    let (benched, in_hand) = if pokemon {
        (recovery, HARIYAMA)
    } else {
        (MAKUHITA, recovery)
    };
    let list = [
        (MAKUHITA, 2),
        (RIOLU, 1),
        (SWITCH, 1),
        (recovery, 1),
        (HAND_RESET_SEARCH_ITEM, 1),
        (DAWN, 1),
    ];
    let opening = [
        MAKUHITA,
        benched,
        HAND_RESET_SEARCH_ITEM,
        SWITCH,
        DAWN,
        in_hand,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    let dawn = hand_cards(&s, DAWN)[0];
    s.submit(Command::PlayCard { card: dawn }).unwrap();
    loop {
        match s.pause().clone() {
            Pause::Chance(_) => s.call(Outcome::Cards(prints(&[HARIYAMA; 6]))).unwrap(),
            Pause::Choice(_) => s.answer(&[]).unwrap(),
            _ => break,
        }
    }
    assert_eq!(s.pause(), &Pause::Commands(0));
    let switch = hand_cards(&s, SWITCH)[0];
    with_in_discard(&s, &[switch])
}

fn range(s: &Session, max_positions: u64) -> MapAnswer {
    map_answer_with(
        &Question {
            thinning: Thinning::All,
            ..question(s.record(), &riolu_active())
        },
        Limits {
            width: 0.0,
            max_positions,
            group_ceilings: true,
        },
    )
    .unwrap()
}

#[test]
fn when_the_second_needs_line_undoes_the_first_the_other_order_makes_the_goal() {
    // Switch needs Switch in the hand, then Riolu on the Bench (the catalogue's order). Made in
    // that order: the Ability takes Switch back, then Hand Reset Search Item, Riolu's only way
    // to the hand, discards it with the rest of the hand; the Ability is used, so Switch can't
    // be taken back again. The other order: the search (discarding the Hariyama), the bench,
    // then the Ability and Switch: 100%, as the reference search.
    let s = order_board(ITEM_RECOVERY_POKEMON);
    let answer = checked(&s, &riolu_active());
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0), "{}", answer.dump);
    assert_eq!(
        ways(&answer),
        [
            "Hand Reset Search Item",
            "bench",
            "Item Recovery Pokémon's Recover",
            "Switch"
        ]
    );
    assert!(riolu_is_active(&played(&s, &answer)));
    assert!(
        answer.dump.contains("undone by a later need's line: made again"),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains("no play: another order of its needs"),
        "{}",
        answer.dump
    );
}

#[test]
fn when_no_order_of_the_needs_works_there_is_no_line_and_nothing_not_judged() {
    // The twin: Item Recovery Item in the hand instead of the Pokémon (another Makuhita
    // benched, so Switch always has a Pokémon to bring up). Switch first: the
    // search's discard takes Switch, and the Item that took it back is spent. Riolu first: the
    // search discards Item Recovery Item. No line, and nothing the map doesn't judge.
    let s = order_board(ITEM_RECOVERY_ITEM);
    let answer = checked(&s, &riolu_active());
    assert_eq!((answer.floor, answer.ceiling), (0.0, 0.0), "{}", answer.dump);
    assert_eq!(answer.line, []);
    assert!(answer.not_judged.is_empty(), "{:?}", answer.not_judged);
    assert!(
        answer.dump.contains("no play: another order of its needs"),
        "{}",
        answer.dump
    );
}

#[test]
fn the_order_board_only_narrows_at_every_budget() {
    // At every budget from the first read to the end: the floor never falls, the ceiling never
    // rises, and the reference search's odds (100%) are inside the range.
    let s = order_board(ITEM_RECOVERY_POKEMON);
    let end = checked(&s, &riolu_active());
    let mut last: Option<MapAnswer> = None;
    for budget in 0..=end.positions {
        let a = range(&s, budget);
        assert!(a.floor <= 1.0 + 1e-12 && a.ceiling + 1e-12 >= 1.0, "{}", a.dump);
        if let Some(l) = &last {
            assert!(
                a.floor + 1e-12 >= l.floor,
                "{budget}: {} after {}",
                a.floor,
                l.floor
            );
            assert!(
                a.ceiling <= l.ceiling + 1e-12,
                "{budget}: {} after {}",
                a.ceiling,
                l.ceiling
            );
        }
        last = Some(a);
    }
    assert_eq!(last.unwrap().floor, 1.0);
}
