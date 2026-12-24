//! A goal on a board set up for a question (#296, `docs/adding-plays.md`): the same odds as on a played
//! game with that table and those facts. The seam is each search's odds at the two nodes. The odds
//! expected are worked out from the card text: the goals need one more card, the only copy not seen, and
//! "Shuffle your hand into your deck. Then, draw 4 cards" is the only way to it.

use super::by_either_route::{at, odds_of};
use super::described::in_play;
use super::every_word::{Board, InPlayNow};
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, FILLER_STAGE_2 as F};
use crate::engine::Command;
use crate::game::{Placed, Zone, new_board, place_cards, placed_cards};
use crate::solver::forward::{Found, forward};

const BOSS: &str = "ASC-183";
/// "Any of your Pokémon were Knocked Out during your opponent's last turn"; look at the top 8, take up to 3.
const HASSEL: &str = "TWM-151";

/// Riolu Active and Makuhita Benched, a Supporter that draws 4 in the hand with `hand`, 10 cards in the
/// deck, one of them Boss's Orders, and 6 Prize cards.
fn board(hand: &[&'static str], prizes_unknown: bool) -> Board {
    let of = |print: &'static str| InPlayNow {
        stack: vec![print],
        attached: Vec::new(),
    };
    let mut deck = vec![BOSS];
    deck.resize(10, F);
    Board {
        pokemon: vec![of(RIOLU), of(MAKUHITA)],
        hand: [hand, &[DRAW_4_SUPPORTER]].concat(),
        deck,
        prizes_unknown,
        ..Board::default()
    }
}

/// The table of `played` as a set-up board: every card of the player's outside their deck, their Prize
/// cards too when `prizes`, and the opponent's Pokémon.
fn set_up(played: &Session, prizes: bool) -> Record {
    let state = played.state();
    let list = played.record().start.players[0].deck.contents.clone().unwrap();
    let game = Session::new_game_from_your_view(cards(), list, 1);
    let empty = new_board(game.record(), 0).unwrap();
    let mut placed = placed_cards(&empty).unwrap();
    if prizes {
        placed.retain(|p| p.player != 0);
    }
    let mut add = |ids: &[u32], player: usize, to: Zone| {
        for &id in ids {
            placed.push(Placed {
                id: id + 1000,
                player: player as u8,
                card: Some(state.print_of(id).unwrap().into()),
                to,
            });
        }
    };
    let me = &state.players[0];
    for (pile, to) in [
        (&me.hand, Zone::Hand),
        (&me.discard, Zone::Discard),
        (&me.lost_zone, Zone::LostZone),
    ] {
        add(pile, 0, to);
    }
    if prizes {
        add(&me.prizes, 0, Zone::Prizes);
    }
    for (player, side) in state.players.iter().enumerate() {
        let spots = side.active.iter().map(|pk| (pk, Zone::Active));
        for (pk, spot) in spots.chain(side.bench.iter().map(|pk| (pk, Zone::Bench))) {
            let on = pk.stack[0] + 1000;
            add(&pk.stack[..1], player, spot);
            add(&pk.stack[1..], player, Zone::Stack { on });
            add(&pk.attached, player, Zone::Attached { on });
        }
    }
    place_cards(&empty, placed).unwrap()
}

#[test]
fn a_goal_has_the_odds_of_a_played_game_with_that_table() {
    let mut wrong = Vec::new();
    for prizes_unknown in [false, true] {
        // The turn's draw is shuffled into the 10 cards of the deck, and 4 are drawn. With the prizes not
        // placed, Boss's Orders is one of 16 cards, 6 of them prized.
        let in_deck = if prizes_unknown { 10.0 / 16.0 } else { 1.0 };
        let expected = in_deck * 4.0 / 11.0;
        let played = board(&[], prizes_unknown).build();
        let board = set_up(&played, !prizes_unknown);
        assert_eq!(
            at(&board, 0).state().players[0].deck.size(),
            played.state().players[0].deck.size()
        );
        let end = played.record().nodes.len() - 1;
        for goal in [
            in_hand(BOSS, 1),
            Goal::And {
                parts: vec![in_play(MAKUHITA, crate::solver::Place::Bench), in_hand(BOSS, 1)],
            },
        ] {
            let what = format!("prizes unknown: {prizes_unknown}, {goal:?}");
            let plays = odds_of(played.record(), end, &goal);
            let set_up = odds_of(&board, 0, &goal);
            for (how, odds) in [("played", plays), ("set up", set_up)] {
                if odds.iter().any(|&o| !close(o, expected)) {
                    wrong.push(format!("{what}, {how}: {odds:?}, not {expected}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The turn starts afresh: an Evolution and the turn's Energy are still to come.
#[test]
fn a_goal_that_takes_the_turns_plays_can_be_reached_on_a_board() {
    let played = board(&[MEGA_LUCARIO_EX, FIGHTING], false).build();
    let goal = Goal::CanAttack {
        pokemon: "Mega Lucario ex".into(),
        attack: "Aura Jab".into(),
    };
    assert_eq!(odds_of(&set_up(&played, true), 0, &goal), [1.0; 3]);
}

/// A play whose condition the board doesn't answer isn't counted on, and the answer names it.
#[test]
fn a_card_that_asks_what_the_board_does_not_state_is_left_out_and_named() {
    let played = Board {
        knocked_out: true,
        ..board(&[HASSEL], false)
    }
    .build();
    let board = set_up(&played, true);
    let goal = in_hand(BOSS, 1);
    // In the game Hassel finds the card among the top 8 of 10. On the board the other Supporter draws 4 of
    // the 10 cards, the turn's draw and Hassel.
    let in_game = odds_of(played.record(), played.record().nodes.len() - 1, &goal);
    // The line rules propose no line with Hassel.
    let [forward_search, _, reference] = in_game;
    assert!(close(forward_search, 0.8) && close(reference, 0.8), "{in_game:?}");
    let on_board = odds_of(&board, 0, &goal);
    assert!(on_board.iter().all(|&o| close(o, 4.0 / 12.0)), "{on_board:?}");
    let asked = super::described::question(&board, &goal);
    let Found::Odds(odds) = forward(&asked, &|_| false, &mut |_| {}).unwrap() else {
        panic!("already true");
    };
    let named: Vec<_> = odds.not_supported.iter().filter(|n| n.card == HASSEL).collect();
    assert!(matches!(named[..], [n] if n.wholly && n.this_turn), "{named:?}");
}

/// "This Pokémon can't use Accelerating Stab" could change no goal but one about attacking, so a card that
/// can't be reached is a sure 0%.
#[test]
fn an_attack_that_may_be_stopped_matters_only_to_a_goal_about_attacking() {
    let board = set_up(&board(&[], false).build(), true);
    let attack = |goal: &Goal| {
        let asked = super::described::question(&board, goal);
        let Found::Odds(odds) = forward(&asked, &|_| false, &mut |_| {}).unwrap() else {
            panic!("already true");
        };
        let mut named = odds.not_supported.into_iter();
        named
            .find(|n| n.part.as_deref() == Some("Accelerating Stab"))
            .unwrap()
    };
    assert!(!attack(&in_hand(BOSS, 1)).this_turn);
    let goal = Goal::CanAttack {
        pokemon: "Riolu".into(),
        attack: "Accelerating Stab".into(),
    };
    assert!(attack(&goal).this_turn);
}

/// Playing on: what a play used is used, as in any game.
#[test]
fn a_supporter_played_on_the_board_is_the_turns_supporter() {
    let played = board(&[DRAW_4_SUPPORTER], false).build();
    let mut s = at(&set_up(&played, true), 0);
    let cards_in_hand = crate::cards::testing::in_hand(&s, DRAW_4_SUPPORTER);
    s.submit(Command::PlayCard {
        card: cards_in_hand[0],
    })
    .unwrap();
    while s.pause() != &crate::engine::Pause::Commands(0) {
        s.roll().unwrap();
    }
    assert!(crate::game::queries::supporter_played_this_turn(
        s.state(),
        cards(),
        0
    ));
}
