//! Real lines (`docs/test-lines.md`): positions the owner gave with the line a good player
//! takes, each asked of the forward search. The expected odds are worked out from the card text
//! alone. A line whose cards have no card file yet waits in the document.
//!
//! `lines` has them all, and a test writes them to `tests/fixtures/test-lines.json`, for the tool
//! that asks both solvers in the browser's build (`web/scripts/solvers/`).

use super::can_attack::{active, attach, benched, can_attack, decklist};
use super::inert::{LUNATONE, SOLROCK, play_first};
use super::*;
use crate::solver::forward::{Found, Odds, forward};
use crate::solver::{Expand, Question, Thinning};

const NIGHT_STRETCHER: &str = "SFA-61"; // Item: a Pokémon or Basic Energy from the discard pile
const FIGHTING_GONG: &str = "ASC-187"; // Item: a Basic Fighting Energy or Basic Fighting Pokémon

/// A line: the board it starts from (the end of the session's record), its goal, and its exact
/// odds.
struct Line {
    name: &'static str,
    board: Session<'static>,
    goal: Goal,
    odds: f64,
}

impl Line {
    /// The forward search finishes with the line's odds.
    fn check(&self) {
        let found = searched(&self.board, &self.goal);
        assert!(found.whole);
        assert!((found.odds - self.odds).abs() < 1e-9, "{}", found.odds);
    }
}

/// Every line.
fn lines() -> [Line; 3] {
    [retreat_for_the_energy(), no_lunatone(), ultra_ball_first()]
}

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
fn retreat_for_the_energy() -> Line {
    Line {
        name: "1, retreat for the Energy Lunar Cycle needs",
        board: solrock_active_with_the_energy(LUNATONE),
        goal: can_attack(MEGA_LUCARIO_EX, "Aura Jab"),
        odds: 234.0 / 2365.0,
    }
}

/// The same with no Lunatone: nothing draws, so Mega Lucario ex never comes.
fn no_lunatone() -> Line {
    Line {
        name: "1, with no Lunatone",
        board: solrock_active_with_the_energy(HARIYAMA),
        goal: can_attack(MEGA_LUCARIO_EX, "Aura Jab"),
        odds: 0.0,
    }
}

/// The choice of test line 7 with cards that have files: Ultra Ball could take Mega Lucario ex,
/// but Lillie's Determination shuffles it back, so playing it first only discards 2 cards that
/// can't help. Going second with 6 Prize cards: draw 8. The deck's 46 hold 10 Mega Lucario ex and
/// the 1 Fighting Gong wanted with it. Played first, the 8 come from 48 cards; kept, from 51
/// with Ultra Ball an eleventh way to Mega Lucario ex: 531273/3811606 against 2560711/19295850.
fn ultra_ball_first() -> Line {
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
    let mut board = your_turn_1_going_second(deck, &hand, 0, &[HARIYAMA; 6], HARIYAMA);
    play_first(&mut board, POKE_PAD);
    Line {
        name: "7, Ultra Ball before Lillie's Determination, with cards that have files",
        board,
        goal: Goal::And {
            parts: vec![name_in_hand(MEGA_LUCARIO_EX), name_in_hand(FIGHTING_GONG)],
        },
        odds: 531273.0 / 3811606.0,
    }
}

#[test]
fn retreating_for_the_energy_lunar_cycle_discards() {
    retreat_for_the_energy().check();
}

#[test]
fn without_lunatone_the_same_board_has_no_line() {
    no_lunatone().check();
}

#[test]
fn ultra_ball_before_lillies_determination_shuffles_its_card_back() {
    ultra_ball_first().check();
}

/// Writes every line to `tests/fixtures/test-lines.json`, committed, as `tests/both_solvers.rs`
/// writes its questions.
#[test]
fn the_lines_are_written_for_both_solvers() {
    let lines: Vec<_> = lines()
        .iter()
        .map(|line| {
            let record = line.board.record();
            serde_json::json!({
                "label": format!("test line: {}", line.name),
                "record": serde_json::from_str::<serde_json::Value>(&record.to_json()).unwrap(),
                "node": record.main_line_end(),
                "goal": line.goal,
                "known": { "odds": line.odds },
            })
        })
        .collect();
    let json = serde_json::to_string_pretty(&lines).unwrap() + "\n";
    let path = format!("{}/tests/fixtures/test-lines.json", env!("CARGO_MANIFEST_DIR"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(json.as_str()) {
        std::fs::write(&path, json).unwrap();
    }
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
