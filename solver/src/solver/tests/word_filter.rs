//! The DSL-word filter is checked against the engine (ticket M6c 27, #183; `docs/solver.md`,
//! "The map of ways"). `Map::nearer` tries a card and place on a copy of the position only
//! when the table (`Piece::changed_by`) says the put could change the piece. The filter is a
//! speed-up, so in every test run each put it skips is tried on the copy too, and one the
//! engine finds nearer panics with its card, place and piece (`WordFilter`, on in the crate's
//! tests and turned on by `map_real_nodes`). Here: the check fails when a word or case is
//! taken out of the table, and beyond the boards, a generated position for every card file
//! with a continuous effect compares the filter with the engine.
//!
//! The cards, from their text: Latias ex's Skyliner, "Your Basic Pokémon in play have no
//! Retreat Cost."; Heavy Test Stadium (test-only): each Pokémon in play's Retreat Cost is
//! {C}{C}{C}; Plain Test Stadium (test-only): no effect. Rulebook: a Stadium put into play
//! replaces the one in play.

use super::map_costs::heavy_stadium_replaced;
use super::map_ways::{by_word, tried_on_a_copy};
use super::*;
use crate::card_data::{Card, Kind};
use crate::cards::CardDef;
use crate::engine::continuous::Source;
use crate::engine::{Filter, Put, Session, ValueKind};
use crate::game::action::Zone;
use crate::game::{Id, Player};
use crate::solver::map::{Candidate, Case, Piece, Word, WordFilter, take_out};

const LATIAS_EX: &str = "SSP-76";
const ME: Player = 0;

/// With `retreat_cost(…)` taken out of the table, Latias ex benched beside a Basic Active is
/// skipped by the filter, and the check finds the engine pays the retreat on the copy.
#[test]
#[should_panic(expected = "skips Latias ex (SSP-76) onto the Bench")]
fn with_the_retreat_cost_word_taken_out_the_check_fails_naming_latias_ex() {
    take_out(Case::Word(Word::Modifier(ValueKind::RetreatCost)));
    let s = by_word(&[(LATIAS_EX, 1)], &[LATIAS_EX]);
    tried_on_a_copy(&s, &[]);
}

/// The same board with the table whole: Latias ex is tried by its word and the check passes.
#[test]
fn with_the_table_whole_the_same_board_passes_the_check() {
    let s = by_word(&[(LATIAS_EX, 1)], &[LATIAS_EX]);
    let (answer, tried) = tried_on_a_copy(&s, &[]);
    assert_eq!(answer.floor, 1.0);
    assert_eq!(tried, [LATIAS_EX]);
}

/// The "replaces" case stays (#181's rule tries only moves that take a card out of play; a
/// Stadium put into play over another is a put, not such a move): without it, Plain Test
/// Stadium over Heavy Test Stadium is skipped, and the engine finds the retreat paid.
#[test]
#[should_panic(expected = "skips Plain Test Stadium (TEST-41) as the Stadium")]
fn with_the_replaces_case_taken_out_the_check_fails_naming_the_stadium() {
    take_out(Case::Replaces);
    let s = heavy_stadium_replaced();
    let goal = super::in_play_piece::in_play(RIOLU, crate::solver::Place::Active);
    super::map_active::checked(&s, &goal);
}

/// The copy checks the filter saves are unchanged with the check off, as on the site: the
/// prints tried on a copy (`take_copied`) are the same, and the check's own copies aren't
/// counted.
#[test]
fn the_copies_counted_are_the_same_with_the_check_off() {
    let board = || {
        by_word(
            &[(LATIAS_EX, 1), (MAKUHITA, 1), (RIOLU, 1)],
            &[MAKUHITA, RIOLU, LATIAS_EX],
        )
    };
    let (_, on) = tried_on_a_copy(&board(), &[]);
    crate::solver::map::check_the_word_filter(false);
    let (_, off) = tried_on_a_copy(&board(), &[]);
    crate::solver::map::check_the_word_filter(true);
    assert_eq!(on, [LATIAS_EX]);
    assert_eq!(on, off);
}

/// The places a card of the file is put where its continuous effects apply, by their source:
/// a Tool or Special Energy attached to the Active and to the Benched Pokémon, a Pokémon
/// benched, or evolving the Active or the Benched Pokémon (the copy stacks it whatever it
/// evolves from), a Stadium as the Stadium. An attack's own modifier or a card played this
/// turn isn't brought by a put.
fn places(def: &CardDef, active: Id, benched: Id) -> Vec<Put> {
    let mut out = Vec::new();
    let mut add = |put: Put| {
        if !out.contains(&put) {
            out.push(put);
        }
    };
    for e in &def.continuous {
        match e.source {
            Source::Attached => {
                add(Put::Onto(active));
                add(Put::Onto(benched));
            }
            Source::Ability => {
                add(Put::Benched);
                add(Put::Evolved(active));
                add(Put::Evolved(benched));
            }
            Source::Stadium => add(Put::Stadium),
            Source::Attack(_) | Source::ThisTurn | Source::LeftByAttack => {}
        }
    }
    out
}

/// Actives for the card file's effects: for each effect's target filter (any Pokémon with
/// none), the first Pokémon of the card data with a Retreat Cost of 2 or more passing it, one
/// for each stage with and without a Rule Box; and Makuhita.
fn actives<'c>(def: &CardDef, cards: &'c crate::card_data::Cards) -> Vec<&'c Card> {
    let mut out: Vec<&Card> = cards.of_print(MAKUHITA).into_iter().collect();
    let filters: Vec<Option<&Filter>> = def.continuous.iter().map(|e| e.target.filter.as_ref()).collect();
    for filter in filters {
        let mut kinds: Vec<(Option<String>, bool)> = Vec::new();
        for card in cards.iter() {
            let kind = (card.stage.clone(), card.rule_box().is_some());
            if card.kind == Kind::Pokemon
                && card.retreat.is_some_and(|r| r >= 2)
                && filter.is_none_or(|f| f.passes(card))
                && !kinds.contains(&kind)
            {
                kinds.push(kind);
                if !out.iter().any(|c| c.id == card.id) {
                    out.push(card);
                }
            }
        }
    }
    out
}

/// A Basic Energy card of the Active's first type (Fighting for a Colorless one).
fn basic_energy<'c>(active: &Card, cards: &'c crate::card_data::Cards) -> Option<&'c Card> {
    let ty = active
        .types
        .first()
        .filter(|t| *t != "Colorless")
        .map_or("Fighting", |t| t.as_str());
    cards
        .iter()
        .find(|c| c.kind == Kind::Energy && c.basic && c.provides.as_deref() == Some(ty))
}

/// The base board (Makuhita Active, Riolu Benched) with `active` the Active instead, nothing
/// attached, or with one Basic Energy of its type attached.
fn with_active(base: &Session<'static>, active: &Card, energy: Option<&Card>) -> Session<'static> {
    let benched = base.with_print_put(ME, &active.id, Put::Benched);
    let new = benched.state().players[0].bench.last().unwrap().stack[0];
    let old = base.state().players[0].active.as_ref().unwrap().stack[0];
    let mut s = benched
        .with_card_put(new, Put::Active)
        .with_card_put(old, Put::Out(Zone::Discard));
    if let Some(e) = energy {
        s = s.with_print_put(ME, &e.id, Put::Onto(new));
    }
    s
}

/// Beyond the boards (#183): for every card file with a continuous effect, a generated
/// position puts its card where each effect applies, with an Active that can't pay its
/// Retreat Cost (several, passing the effect's target filter, with and without a Basic Energy
/// attached), and compares the filter with the engine: a put the filter skips that the engine
/// finds nearer names the card, place and Active. So a new card file or DSL word that touches
/// retreating and isn't in the table fails here before any board meets it.
/// The misses over the generated positions, and the card files, puts compared and puts the
/// filter skips.
fn generated_misses() -> (Vec<String>, usize, usize, usize) {
    let cards = crate::cards::testing::cards();
    let base = by_word(&[], &[]);
    let mut misses = Vec::new();
    let (mut files, mut compared, mut skipped) = (0, 0, 0);
    for def in crate::cards::defs() {
        if def.continuous.is_empty() {
            continue;
        }
        let Some(card) = cards.of_print(def.print) else {
            misses.push(format!("{} ({}): not in the card data", def.name, def.print));
            continue;
        };
        files += 1;
        let print = card.id.clone();
        for active in actives(&def, cards) {
            for energy in [None, basic_energy(active, cards)] {
                let s = with_active(&base, active, energy);
                let Some(now) = s.retreat_short(ME).filter(|&n| n > 0) else {
                    continue;
                };
                let me = &s.state().players[0];
                let (on_active, on_bench) = (me.active.as_ref().unwrap().stack[0], me.bench[0].stack[0]);
                let filter = WordFilter::new(&Piece::RetreatCostPaid, &s, ME).unwrap();
                for put in places(&def, on_active, on_bench) {
                    compared += 1;
                    if filter.tries(&print, &Candidate::Print(print.clone()), put) {
                        continue;
                    }
                    skipped += 1;
                    let copy = s.with_print_put(ME, &print, put);
                    if copy.retreat_short(ME).is_some_and(|after| after < now) {
                        misses.push(format!(
                            "{} ({}) {put:?} with {} Active{}: skipped, the engine finds it nearer",
                            def.name,
                            def.print,
                            active.name,
                            if energy.is_some() {
                                " and a Basic Energy"
                            } else {
                                ""
                            }
                        ));
                    }
                }
            }
        }
    }
    (misses, files, compared, skipped)
}

#[test]
fn for_every_card_file_with_a_continuous_effect_the_filter_skips_no_put_the_engine_finds_nearer() {
    let (misses, files, compared, skipped) = generated_misses();
    println!("{files} card files, {compared} puts compared, {skipped} skipped by the filter");
    assert!(files > 0 && skipped > 0);
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

/// The generated positions catch a word missing from the table: with `retreat_cost(…)` taken
/// out, Latias ex benched and Light Test Stadium (each Pokémon in play's Retreat Cost {C} less)
/// are named.
#[test]
fn with_the_retreat_cost_word_taken_out_the_generated_positions_name_the_cards() {
    take_out(Case::Word(Word::Modifier(ValueKind::RetreatCost)));
    let (misses, ..) = generated_misses();
    for name in [
        "Latias ex (SSP-76) Benched",
        "Light Test Stadium (TEST-37) Stadium",
    ] {
        assert!(
            misses.iter().any(|m| m.starts_with(name)),
            "{name}:\n{}",
            misses.join("\n")
        );
    }
}
