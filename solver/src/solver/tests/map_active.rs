//! The map of ways' tracer (ticket M6c 03, `docs/solver.md`, "The map of ways"): the goal "X
//! is Active" on small boards with no draw, answered 0% or 100% with its line by the map's own
//! entry point. Each board is checked three ways: the map's odds never above the reference
//! search's, never below the site's solver at any thinning level, and the dump naming the ways
//! the line used.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76),
//! Basic; Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon."; Kieran: "Choose
//! 1: • Switch your Active Pokémon with 1 of your Benched Pokémon. • During this turn, attacks
//! used by your Pokémon do 30 more damage to your opponent's Active Pokémon ex…". A player can
//! retreat once a turn, discarding Energy attached to the Active for its Retreat Cost
//! (rulebook); switching by an effect is not the retreat.

use super::can_attack::{active, attach, benched, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::line_rules::question;
use super::*;
use crate::engine::{Command, Session};
use crate::solver::map::{
    Limits, MapAnswer, ReadCounts, Stop, count_reads, map_answer, map_answer_timed, map_answer_with,
};
use crate::solver::{Attempt, GoalAnswer, Place, Question, Thinning, rules_attempt};

const KIERAN: &str = "PRE-113";

/// Going second, Makuhita Active, Riolu and another Makuhita on the Bench, `energy` Fighting
/// Energy attached to the Active (0 or 2: its Retreat Cost paid), this turn's attachment used
/// when there are 2. `hand` is in the hand too, with Hariyama.
fn board(energy: u32, hand: &[&'static str]) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 2), (RIOLU, 1), (FIGHTING, 2), (SWITCH, 1), (KIERAN, 1)];
    list.retain(|(p, _)| ![SWITCH, KIERAN].contains(p) || hand.contains(p));
    let mut opening = vec![MAKUHITA, RIOLU, MAKUHITA, FIGHTING];
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 2, &[HARIYAMA; 6], FIGHTING);
    if energy == 2 {
        let pk = active(&s);
        attach(&mut s, FIGHTING, pk);
        next_turn(&mut s, HARIYAMA);
        attach(&mut s, FIGHTING, pk);
    }
    s
}

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

pub(super) fn map_at(s: &Session, goal: &Goal, thinning: Thinning) -> MapAnswer {
    let record = s.record();
    map_answer(&Question {
        thinning,
        ..question(record, goal)
    })
    .unwrap()
}

/// The map's answer run to the end with its reads counted (`count_reads`), and the counts.
pub(super) fn map_reads(s: &Session, goal: &Goal) -> (MapAnswer, ReadCounts) {
    count_reads(true);
    let (answer, cost) = map_answer_timed(
        &Question {
            thinning: Thinning::All,
            ..question(s.record(), goal)
        },
        Limits::TO_THE_END,
        std::time::Duration::from_secs(600),
    );
    count_reads(false);
    (answer.unwrap(), cost.reads.unwrap_or_default())
}

/// The site's solver's odds, 1 for a goal already true.
fn site_odds(s: &Session, goal: &Goal, thinning: Thinning) -> f64 {
    let record = s.record();
    let q = Question {
        thinning,
        ..question(record, goal)
    };
    match rules_attempt(&q, u64::MAX).unwrap() {
        Attempt::Answer {
            answer: GoalAnswer::AlreadyTrue,
            ..
        } => 1.0,
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, .. },
            ..
        } => odds,
        other => panic!("{other:?}"),
    }
}

/// What a board's dump never holds: a chance step the map doesn't value, an engine stop, an
/// outcome refused, or a case the map doesn't judge yet (ADR 0009, "No silent dead ends").
pub(super) const REFUSALS: [&str; 4] = [
    "a chance step the map doesn't value",
    "the engine stopped at",
    "outcome refused",
    "not judged yet",
];

/// The map's answer, after the checks: no refusal in its dump (`REFUSALS`); at each thinning
/// level, run to the end, the floor and the ceiling meet, never above the reference search
/// and never below the site's solver; and the dump naming each way of the line.
pub(super) fn checked(s: &Session, goal: &Goal) -> MapAnswer {
    checked_with(s, goal, &[])
}

/// As `checked`, on a board where the map meets cases it doesn't judge yet: each line of the
/// dump that says "not judged yet" contains one of `not_judged`, and each of those is there. The
/// floor is checked as in `checked`; the ceiling counts the cases, so it is at the
/// reference's odds or above, and the range stops with them (`Stop::NotJudged`).
pub(super) fn checked_with(s: &Session, goal: &Goal, not_judged: &[&str]) -> MapAnswer {
    checked_against(s, goal, not_judged, false)
}

/// As `checked_with`, on a board where a hole of the decklist (#180) is the site's solver's
/// line: the site's odds are a lower bound of the truth, so they are checked against the
/// ceiling, and the floor (what the map finds without the hole) may be below them.
pub(super) fn checked_with_hole_line(s: &Session, goal: &Goal, not_judged: &[&str]) -> MapAnswer {
    checked_against(s, goal, not_judged, true)
}

fn checked_against(s: &Session, goal: &Goal, not_judged: &[&str], hole_line: bool) -> MapAnswer {
    let record = s.record();
    let node = record.main_line_end();
    let answer = map_at(s, goal, Thinning::All);
    // `MAP_DUMP=1` prints each board's dump.
    if std::env::var_os("MAP_DUMP").is_some() {
        eprintln!("{}", answer.dump);
    }
    // Counting the reads changes nothing the map answers, positions included.
    let (counted, reads) = map_reads(s, goal);
    assert_eq!(counted, answer, "with the reads counted");
    // `MAP_READS=1` prints each board's reads.
    if std::env::var_os("MAP_READS").is_some() {
        eprintln!("READS {}: {reads}", std::thread::current().name().unwrap_or("?"));
    }
    // `MAP_ROWS=1` prints a row per board: its floor, ceiling, stop, positions and line, to
    // compare two builds of the map.
    if std::env::var_os("MAP_ROWS").is_some() {
        eprintln!(
            "ROW|{}|{:.6}|{:.6}|{:?}|{}|{}",
            std::thread::current().name().unwrap_or("?"),
            answer.floor,
            answer.ceiling,
            answer.stop,
            answer.positions,
            ways(&answer).join(", ")
        );
    }
    for refusal in REFUSALS {
        if not_judged.is_empty() || refusal != "not judged yet" {
            assert!(!answer.dump.contains(refusal), "{refusal}:\n{}", answer.dump);
        }
    }
    let cases: Vec<&str> = answer
        .dump
        .lines()
        .filter(|l| l.contains("not judged yet"))
        .collect();
    for case in &cases {
        assert!(
            not_judged.iter().any(|n| case.contains(n)),
            "{case}\n{}",
            answer.dump
        );
    }
    for n in not_judged {
        assert!(
            cases.iter().any(|case| case.contains(n)),
            "{n} not met:\n{}",
            answer.dump
        );
    }
    let reference = if answer.already_true {
        1.0
    } else {
        odds_at(record, node, goal)
    };
    for thinning in [Thinning::All, Thinning::NoSearches, Thinning::None] {
        let at = map_at(s, goal, thinning);
        assert_eq!(at, answer, "{thinning:?}");
        let site = site_odds(s, goal, thinning);
        if std::env::var_os("MAP_DUMP").is_some() {
            eprintln!(
                "odds: map {}, reference {reference}, site {site} at {thinning:?}",
                at.floor
            );
        }
        // Run to the end, the floor and the ceiling meet (or for cases not judged, the
        // ceiling at the reference's odds or above), the floor at the reference's or below.
        assert!(at.left_out.is_empty());
        if not_judged.is_empty() {
            assert_eq!(at.stop, Stop::Explored, "{}", at.dump);
            assert!(
                (at.ceiling - at.floor).abs() < 1e-12,
                "floor {} vs ceiling {}\n{}",
                at.floor,
                at.ceiling,
                at.dump
            );
        } else {
            assert!(matches!(at.stop, Stop::Explored | Stop::NotJudged), "{}", at.dump);
            assert!(at.ceiling + 1e-9 >= reference, "{}", at.dump);
        }
        assert!(
            at.floor <= reference + 1e-9,
            "{} by the map vs {reference} by the reference",
            at.floor
        );
        let checked = if hole_line { at.ceiling } else { at.floor };
        assert!(
            checked + 1e-9 >= site,
            "{checked} by the map vs {site} by the site's solver at {thinning:?}\n{}",
            at.dump
        );
    }
    // The rule before #178 (an open group counts 1), run to the end: the same floor, and the
    // ceiling the same or narrower (a case not judged yet in a group whose own ceiling is 0
    // no longer counts).
    let old = map_answer_with(
        &Question {
            thinning: Thinning::All,
            ..question(record, goal)
        },
        Limits {
            group_ceilings: false,
            ..Limits::TO_THE_END
        },
    )
    .unwrap();
    assert!(
        (old.floor - answer.floor).abs() < 1e-12 && answer.ceiling <= old.ceiling + 1e-12,
        "before #178 {} to {}, now {} to {}\n{}",
        old.floor,
        old.ceiling,
        answer.floor,
        answer.ceiling,
        answer.dump
    );
    for play in &answer.line {
        assert!(
            answer.dump.contains(&play.way),
            "{} not in the dump:\n{}",
            play.way,
            answer.dump
        );
    }
    answer
}

pub(super) fn ways(answer: &MapAnswer) -> Vec<&str> {
    answer.line.iter().map(|p| p.way.as_str()).collect()
}

/// The line played out from the board, a chance step by the outcome the line names: the goal
/// holds at its end.
pub(super) fn played(s: &Session<'static>, answer: &MapAnswer) -> Session<'static> {
    let mut at = s.clone();
    for play in &answer.line {
        for m in &play.moves {
            match m {
                crate::solver::Move::Command { command } => at.submit(command.clone()).unwrap(),
                crate::solver::Move::Choice { picks } => at.answer(picks).unwrap(),
                crate::solver::Move::Chance { outcome } => at.call(outcome.clone()).unwrap(),
            }
        }
    }
    at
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

#[test]
fn with_the_retreat_cost_paid_the_retreat_makes_riolu_active() {
    let s = board(2, &[]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn with_switch_in_the_hand_switch_makes_riolu_active() {
    let s = board(0, &[SWITCH]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Switch"]);
    assert!(riolu_is_active(&played(&s, &answer)));
    // Switch's needs all hold and the retreat's cost doesn't, so Switch is followed first
    // (#186); it makes the goal, the read's ceiling, so the retreat is left open.
    assert!(answer.dump.contains("retreat → p0"), "{}", answer.dump);
    assert!(
        answer
            .dump
            .contains("OPEN WAY  w0 retreat at the node: not followed"),
        "{}",
        answer.dump
    );
    assert!(!answer.dump.contains("by w0:"), "{}", answer.dump);
    assert_eq!(answer.positions, 1, "{}", answer.dump);
}

#[test]
fn with_kieran_in_the_hand_its_switch_mode_makes_riolu_active() {
    let s = board(0, &[KIERAN]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Kieran, mode 1"]);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn with_the_retreat_used_and_no_switch_there_is_no_way_and_the_piece_is_named() {
    let mut s = board(2, &[]);
    let other = benched(&s, 1);
    s.submit(Command::Retreat { to: other }).unwrap();
    while let crate::engine::Pause::Choice(c) = s.pause().clone() {
        let picks: Vec<_> = c.options.iter().take(c.min as usize).cloned().collect();
        s.answer(&picks).unwrap();
    }
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.line, []);
    assert_eq!(answer.no_way.as_deref(), Some("Riolu in the Active Spot"));
    assert!(answer.dump.contains("dead for the turn"), "{}", answer.dump);
}

#[test]
fn with_x_already_active_it_is_100_percent_with_no_play() {
    let s = board(2, &[SWITCH]);
    let answer = checked(&s, &in_play(MAKUHITA, Place::Active));
    assert!(answer.already_true);
    assert_eq!(answer.floor, 1.0);
    assert_eq!(answer.line, []);
}

/// The dump for the Switch board, against the snapshot beside this file. `MAP_SNAPSHOT=write`
/// rewrites it.
#[test]
fn the_dump_of_the_switch_board_matches_its_snapshot() {
    let s = board(0, &[SWITCH]);
    // `map-switch-board.json`: the web's dev-only map page test.
    super::line_rules::fixture(
        "map-switch-board.json",
        super::line_rules::with_a_real_deck(s.record()),
    );
    let dump = map_at(&s, &riolu_active(), Thinning::All).dump;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/solver/tests/map_active_switch.txt"
    );
    if std::env::var("MAP_SNAPSHOT").as_deref() == Ok("write") {
        std::fs::write(path, &dump).unwrap();
    }
    let snapshot = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    assert_eq!(dump, snapshot, "the dump:\n{dump}");
}

/// The map page's result (`MapResult`, #185): Not answered yet and Too big are results with
/// their `kind`, as the generated TS type says; any other error stays an error to throw.
#[test]
fn the_map_result_holds_the_errors_the_page_shows() {
    use crate::solver::SolveError;
    use crate::solver::map::MapResult;
    let json = |e| serde_json::to_string(&MapResult::from_answer(Err(e)).unwrap()).unwrap();
    assert_eq!(json(SolveError::NotAnsweredYet), r#"{"kind":"notAnsweredYet"}"#);
    assert_eq!(json(SolveError::TooBig), r#"{"kind":"tooBig"}"#);
    assert!(MapResult::from_answer(Err(SolveError::NotATurn)).is_err());
}
