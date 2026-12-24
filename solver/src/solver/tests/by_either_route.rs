//! A goal is asked at a position (#295): one table with the same facts of the turn gives the same odds,
//! whether plays led to it or changes by hand on a branch did (`docs/adding-plays.md`). The seam is the
//! odds of each search at the two nodes. The odds expected are worked out from the card text: every goal
//! here needs one more card, the only copy not seen, and "Shuffle your hand into your deck. Then, draw 4
//! cards" is the only way to it.

use super::described::{in_play, question};
use super::every_word::{Board, InPlayNow};
use super::inert::SOLROCK;
use super::*;
use crate::cards::testing::{BLANK_ITEM, DRAW_4_SUPPORTER, FILLER_STAGE_2 as F};
use crate::engine::{Command, Pick};
use crate::game::action::Zone;
use crate::game::{Id, Taken, fold, move_by_hand};
use crate::solver::forward::{Found, forward};
use crate::solver::key::Keys;
use crate::solver::line::{Attempt, GoalAnswer};
use crate::solver::{Going, Place, Question, SolveError, odds_going_within, rules};

const BOSS: &str = "ASC-183";
const SWITCH: &str = "30C-127";

/// A move by hand: what is picked up, and where it goes.
type Moved = (Taken, Zone);

/// One table by two routes from `board`: `play`, or `first` and then the moves of `by_hand` on a branch.
struct Route {
    name: &'static str,
    board: Board,
    play: fn(&mut Session),
    /// A play made first on the branch, when the turn's fact is only a play's to give.
    first: fn(&mut Session),
    by_hand: fn(&Session) -> Vec<Moved>,
    goals: Vec<Goal>,
}

fn mine(s: &Session, print: &str) -> Id {
    crate::cards::testing::in_hand(s, print)[0]
}

fn card(card: Id) -> Taken {
    Taken::Card { card }
}

fn attached(pokemon: &str, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: Some(name(pokemon)),
        energy: vec!["Fighting".into()],
        at_least,
    }
}

fn both(a: Goal, b: Goal) -> Goal {
    Goal::And { parts: vec![a, b] }
}

/// Riolu Active and Makuhita Benched since last turn, a Supporter that draws 4 in the hand besides `hand`,
/// and a deck of 10: `found` and fillers.
fn board(hand: &[&'static str], found: &[&'static str]) -> Board {
    let of = |print: &'static str| InPlayNow {
        stack: vec![print],
        attached: Vec::new(),
    };
    let mut deck = found.to_vec();
    deck.resize(10, F);
    Board {
        pokemon: vec![of(RIOLU), of(MAKUHITA)],
        hand: [hand, &[DRAW_4_SUPPORTER]].concat(),
        deck,
        ..Board::default()
    }
}

fn nothing(_: &mut Session) {}

fn routes() -> Vec<Route> {
    vec![
        Route {
            name: "a Basic Benched",
            board: board(&[SOLROCK], &[BOSS, SWITCH]),
            play: |s| {
                let card = mine(s, SOLROCK);
                s.submit(Command::PlayBasic { card }).unwrap();
            },
            first: nothing,
            by_hand: |s| vec![(card(mine(s, SOLROCK)), Zone::Bench)],
            goals: vec![
                both(in_play(SOLROCK, Place::Bench), in_hand(BOSS, 1)),
                in_play(SOLROCK, Place::Active),
            ],
        },
        Route {
            name: "the turn's Energy on the Active",
            board: board(&[FIGHTING], &[BOSS, FIGHTING]),
            play: |s| {
                let (card, onto) = (mine(s, FIGHTING), your_active(s));
                s.submit(Command::AttachEnergy { card, onto }).unwrap();
            },
            // Attached to the other Pokémon, then put on the Active.
            first: |s| {
                let (card, onto) = (mine(s, FIGHTING), benched(s, 0)[0]);
                s.submit(Command::AttachEnergy { card, onto }).unwrap();
            },
            by_hand: |s| {
                let energy = attached_to(s, benched(s, 0)[0])[0];
                vec![(card(energy), Zone::Attached { on: your_active(s) })]
            },
            goals: vec![
                both(attached(RIOLU, 1), in_hand(BOSS, 1)),
                both(attached(RIOLU, 1), in_hand(FIGHTING, 1)),
            ],
        },
        Route {
            name: "a switch",
            board: board(&[SWITCH], &[BOSS, SWITCH]),
            play: |s| {
                let card = mine(s, SWITCH);
                s.submit(Command::PlayCard { card }).unwrap();
                if let crate::engine::Pause::Choice(_) = s.pause() {
                    let onto = benched(s, 0)[0];
                    s.answer(&[Pick::Card(onto)]).unwrap();
                }
            },
            first: nothing,
            by_hand: |s| {
                vec![
                    (card(mine(s, SWITCH)), Zone::Discard),
                    (
                        Taken::Pokemon {
                            card: benched(s, 0)[0],
                        },
                        Zone::Active,
                    ),
                ]
            },
            goals: vec![
                in_play(RIOLU, Place::Active),
                both(in_play(MAKUHITA, Place::Active), in_hand(BOSS, 1)),
            ],
        },
        Route {
            name: "an Evolution",
            board: board(&[MEGA_LUCARIO_EX], &[BOSS, FIGHTING]),
            play: |s| {
                let (card, onto) = (mine(s, MEGA_LUCARIO_EX), your_active(s));
                s.submit(Command::Evolve { card, onto }).unwrap();
            },
            first: nothing,
            by_hand: |s| vec![(card(mine(s, MEGA_LUCARIO_EX)), Zone::Stack { on: your_active(s) })],
            goals: vec![
                Goal::CanAttack {
                    pokemon: "Mega Lucario ex".into(),
                    attack: "Aura Jab".into(),
                },
                both(in_play(MEGA_LUCARIO_EX, Place::Active), in_hand(BOSS, 1)),
            ],
        },
        Route {
            name: "an Item with no effect here",
            board: board(&[BLANK_ITEM], &[BOSS, FIGHTING]),
            play: |s| {
                let card = mine(s, BLANK_ITEM);
                s.submit(Command::PlayCard { card }).unwrap();
            },
            first: nothing,
            by_hand: |s| vec![(card(mine(s, BLANK_ITEM)), Zone::Discard)],
            goals: vec![in_hand(BOSS, 1), attached(MAKUHITA, 1)],
        },
    ]
}

/// The node after `moves` by hand on a branch off `s`'s position, and the record with it.
fn by_hand(s: &Session, record: &Record, moves: Vec<Moved>) -> (Record, usize) {
    let mut at = s.record().nodes.len() - 1;
    let mut record = record.clone();
    for (taken, to) in moves {
        record = move_by_hand(&record, Some(at), &taken, to).unwrap();
        at = record.nodes.len() - 1;
    }
    (record, at)
}

pub(super) fn at(record: &Record, node: usize) -> Session<'static> {
    Session::at(cards(), record.clone(), Some(node), Some(1), 1).unwrap()
}

/// The goal's odds at the node: the forward search's, the line rules' (the site's) and the exhaustive
/// search's.
pub(super) fn odds_of(record: &Record, node: usize, goal: &Goal) -> [f64; 3] {
    let asked = Question {
        node: Some(node),
        ..question(record, goal)
    };
    let forward = match forward(&asked, &|_| false, &mut |_| {}).unwrap() {
        Found::Odds(odds) => {
            assert!(odds.whole && odds.work.told_apart.is_empty());
            odds.odds
        }
        Found::AlreadyTrue => 1.0,
    };
    let rules = match rules::attempt(&asked, u64::MAX).unwrap() {
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, .. },
            ..
        } => odds,
        Attempt::Answer { .. } => 1.0,
        _ => panic!("no answer from the line rules: {goal:?}"),
    };
    [forward, rules, solved(record, Some(node), goal, SpeedUps::ALL)]
}

/// The table and the turn's facts, as the search's position key names them.
fn table_and_facts(keys: &Keys, s: &Session) -> Vec<u32> {
    keys.position(s, 0).unwrap()
}

#[test]
fn one_table_has_the_same_odds_by_plays_and_by_hand_on_a_branch() {
    let mut wrong = Vec::new();
    for route in routes() {
        for prizes_unknown in [false, true] {
            let mut board = route.board.clone();
            board.prizes_unknown = prizes_unknown;
            // The turn's draw is shuffled into the 10 cards of the deck. With the prizes unknown, the card
            // is in the deck and not one of the 6 of 16 that are prized.
            let in_deck = if prizes_unknown { 10.0 / 16.0 } else { 1.0 };
            let expected = in_deck * 4.0 / 11.0;
            let mut played = board.build();
            (route.play)(&mut played);
            let end = played.record().nodes.len() - 1;
            // The game goes on past the position the branch leaves it at.
            let mut start = board.build();
            (route.first)(&mut start);
            let mut game = at(start.record(), start.record().nodes.len() - 1);
            game.submit(Command::EndTurn).unwrap();
            let (branched, node) = by_hand(&start, game.record(), (route.by_hand)(&start));
            assert_ne!(branched.main_line_end(), Some(node));

            let what = format!("{}, prizes unknown: {prizes_unknown}", route.name);
            let keys = Keys::new(cards());
            let [a, b] = [&played, &at(&branched, node)].map(|s| table_and_facts(&keys, s));
            if a != b {
                wrong.push(format!("{what}: not one table with the same facts: {a:?}, {b:?}"));
                continue;
            }
            for goal in &route.goals {
                let plays = odds_of(played.record(), end, goal);
                let hand = odds_of(&branched, node, goal);
                if !close(plays[0], expected) {
                    wrong.push(format!("{what}, {goal:?}: {} by plays, not {expected}", plays[0]));
                }
                if plays.iter().zip(&hand).any(|(a, b)| !close(*a, *b)) {
                    wrong.push(format!("{what}, {goal:?}: {plays:?} by plays, {hand:?} by hand"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Who goes first is asked of the lines through the node, not of the main line: the game's choice counts
/// before it and not on a branch that leaves the game before it.
#[test]
fn a_setup_goal_on_a_branch_asks_who_goes_first_of_its_own_line() {
    let game = your_turn_1(
        vec![(RIOLU.into(), 20), (FIGHTING.into(), 40)],
        &[RIOLU; 7],
        0,
        &[FIGHTING; 6],
        FIGHTING,
    );
    let game = game.record();
    assert_eq!(fold(game, game.main_line_end()).unwrap().first_player, Some(0));
    let riolu = Taken::Deck {
        player: 0,
        print: Some(RIOLU.into()),
    };
    let branched = move_by_hand(game, None, &riolu, Zone::Hand).unwrap();
    let branch = Some(branched.nodes.len() - 1);
    let goal = in_hand(RIOLU, 1);
    let asked = |node, going| {
        let asked = odds_going_within(
            cards(),
            &branched,
            node,
            &goal,
            Horizon::YourTurn1,
            going,
            SpeedUps::ALL,
            1,
        );
        match asked {
            Err(SolveError::GoingFixed) => "fixed",
            Err(SolveError::GoingFirstOrSecond) => "not said",
            Ok(_) | Err(SolveError::TooBig) => "asked",
            Err(e) => panic!("{node:?}, {going:?}: {e}"),
        }
    };
    // At the start, the game's.
    assert_eq!(asked(None, None), "asked");
    assert_eq!(asked(None, Some(Going::Second)), "fixed");
    assert_eq!(asked(branch, None), "not said");
    assert_eq!(asked(branch, Some(Going::First)), "asked");
    assert_eq!(asked(branch, Some(Going::Second)), "asked");
}
