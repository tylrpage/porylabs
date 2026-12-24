//! Evolving the Active so that it can retreat, whatever was stopping it (#323). The seam is the forward
//! search's odds, against odds worked out by hand from the card text and against the plain reference
//! (`every_word.rs`), which reads no description.
//!
//! Riolu and Lucario both have a Retreat Cost of 2, so no printed cost makes evolving worth it.

use super::can_attack::can_attack;
use super::described::{in_play, searched};
use super::every_word::{Board, InPlayNow};
use super::looking::has;
use super::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F, LASTING_POKEMON};
use crate::solver::Place;

const LUCARIO: &str = "30C-83";
const YVELTAL: &str = "MEG-88";
const CLUTCH: (&str, usize) = (YVELTAL, 0); // the Defending Pokémon can't retreat
const TANGLE: (&str, usize) = (LASTING_POKEMON, 2); // its Retreat Cost is {C} more
const LATIAS_EX: &str = "SSP-76"; // Basic Pokémon have no Retreat Cost; Eon Blade {P}{P}{C}
const PSYCHIC: &str = "MEE-5";
const SWITCH: &str = "30C-127";
const NEO_UPPER: &str = "TEF-162"; // pays 2 on a Stage 2, 1 on another
const DUOSION: [&str; 2] = ["TEF-70", "TEF-71"]; // Stage 1, Retreat Cost 2
const REUNICLUS: &str = "TEF-72"; // Stage 2, Retreat Cost 2

/// Riolu Active with this many Energy, Makuhita on the Bench, and a Pokémon that draws 2 where there is a
/// card in the deck to draw: among 5.
fn riolu(energy: usize, hand: &[&'static str], deck: &[&'static str]) -> Board {
    let on = |print, attached| InPlayNow {
        stack: vec![print],
        attached,
    };
    let mut pokemon = vec![on(RIOLU, vec![FIGHTING; energy]), on(MAKUHITA, Vec::new())];
    if !deck.is_empty() {
        pokemon.push(on(DRAW_2_POKEMON, Vec::new()));
    }
    let mut deck = deck.to_vec();
    deck.resize(5, F);
    Board {
        pokemon,
        hand: hand.to_vec(),
        deck,
        ..Board::default()
    }
}

fn attacked_by(attack: (&'static str, usize), board: Board) -> Board {
    Board {
        attacked_by: Some(attack),
        ..board
    }
}

fn makuhita_active() -> Goal {
    in_play(MAKUHITA, Place::Active)
}

#[test]
fn an_active_that_cant_retreat_evolves_and_then_does() {
    let b =
        |energy, hand: &[&'static str], deck: &[&'static str]| attacked_by(CLUTCH, riolu(energy, hand, deck));
    has(b(2, &[LUCARIO], &[]), makuhita_active(), 1.0);
    has(b(2, &[F], &[]), makuhita_active(), 0.0);
    // Its Energy may come later in the turn.
    has(b(1, &[LUCARIO, FIGHTING], &[]), makuhita_active(), 1.0);
    has(b(1, &[LUCARIO], &[]), makuhita_active(), 0.0);
    // Lucario is among the 2 drawn of 5.
    has(b(2, &[], &[LUCARIO]), makuhita_active(), 0.4);
    // Both of them are: 1 pair of 10.
    has(b(1, &[], &[LUCARIO, FIGHTING]), makuhita_active(), 0.1);
}

#[test]
fn an_active_whose_retreat_costs_more_evolves_and_retreats_for_less() {
    let b =
        |energy, hand: &[&'static str], deck: &[&'static str]| attacked_by(TANGLE, riolu(energy, hand, deck));
    has(b(2, &[LUCARIO], &[]), makuhita_active(), 1.0);
    has(b(2, &[F], &[]), makuhita_active(), 0.0);
    has(b(3, &[F], &[]), makuhita_active(), 1.0);
    has(b(2, &[], &[LUCARIO]), makuhita_active(), 0.4);
}

/// Confused, it may retreat as it is, and Lucario is no cheaper: it searches as much as with nothing on it.
#[test]
fn an_active_that_is_only_confused_doesnt_evolve_to_retreat() {
    use crate::game::action::ConditionKind::{Asleep, Confused};
    let positions = |conditions: &[_]| {
        let s = riolu(1, &[], &[LUCARIO, FIGHTING]).build();
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        let found = searched(&with_conditions(&s, active, conditions), &makuhita_active(), None);
        (found.odds, found.work.positions)
    };
    let (odds, free) = positions(&[]);
    let (confused_odds, confused) = positions(&[Confused]);
    let (asleep_odds, asleep) = positions(&[Asleep]);
    // The Energy alone, 2 of 5; Asleep, Lucario with it, 1 pair of 10.
    assert!(
        close(odds, 0.4) && close(confused_odds, 0.4),
        "{odds}, {confused_odds}"
    );
    assert!(close(asleep_odds, 0.1), "{asleep_odds}");
    assert_eq!(confused, free);
    assert!(asleep > free, "{asleep}, {free}");
}

/// Eon Blade on their last turn: Latias ex can't attack. It retreats for nothing and Switch brings it back.
#[test]
fn an_active_that_cant_attack_goes_to_the_bench_and_comes_back() {
    let b = |hand: &[&'static str]| Board {
        pokemon: vec![
            InPlayNow {
                stack: vec![LATIAS_EX],
                attached: vec![PSYCHIC; 3],
            },
            InPlayNow {
                stack: vec![MAKUHITA],
                attached: Vec::new(),
            },
        ],
        attacked: Some(0),
        ..riolu(0, hand, &[])
    };
    let goal = || can_attack(LATIAS_EX, "Eon Blade");
    has(b(&[SWITCH]), goal(), 1.0);
    has(b(&[F]), goal(), 0.0);
}

/// What isn't on the Active yet as Reuniclus is drawn: the Neo Upper Energy in the hand, attached to
/// Duosion first or after, pays 2 only once it evolves.
#[test]
fn an_energy_still_in_the_hand_pays_more_once_the_active_evolves() {
    let b = |energy| {
        let mut b = riolu(0, &[energy], &[REUNICLUS]);
        b.pokemon[0].stack = DUOSION.to_vec();
        b
    };
    has(b(NEO_UPPER), makuhita_active(), 0.4);
    has(b(FIGHTING), makuhita_active(), 0.0);
}
