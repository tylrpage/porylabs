//! A play the map can't make on a way whose needs all hold (ticket M6c 37, #198, ADR 0009 "No
//! silent dead ends"): when the reason is a need of the play itself (its own text, or the
//! rulebook) that the map doesn't read yet, the way is a case not judged yet: nothing in the
//! floor, the goal's ceiling at the read in the ceiling, the play and the reason named, and no
//! piece named as having no way. Boards here: a Trainer that would do nothing, an attach
//! trigger that wouldn't fire. Elsewhere: an Ability refused for its own cost and condition
//! (`map_draws`, Lunar Cycle), for what it would do (`map_ways`, Subjugating Chains), and an
//! action of the game (`map_ways`, evolving a Pokémon put into play this turn). A play refused
//! for another card's effect drops its line as before
//! (`map_costs::an_effect_that_stops_the_retreat_with_no_switch_is_0_percent`).
//!
//! The cards, from their text: Makuhita (MEG-72), Basic Fighting, Retreat Cost 2; Abra
//! (MEG-54), Basic Psychic, 50 HP. Switch: "Switch your Active Pokémon with 1 of your Benched
//! Pokémon." Buddy-Buddy Poffin (ASC-184): "Search your deck for up to 2 Basic Pokémon with 70
//! HP or less and put them onto your Bench. Then, shuffle your deck." With a full Bench it
//! would do nothing (`Reason::WouldHaveNoEffect`; owner ruling, `docs/rulings.md`, "Playing a
//! card"). Telepathic Psychic Energy (POR-88): "When you attach this card from your hand to a
//! Psychic Pokémon, search your deck for up to 2 Basic Psychic Pokémon and put them onto your
//! Bench. Then, shuffle your deck."

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::checked_with;
use super::*;
use crate::engine::Session;
use crate::solver::Place;
use crate::solver::map::{MapAnswer, Stop};

const ABRA: &str = "MEG-54";
const POFFIN: &str = "ASC-184";
const TELEPATHIC: &str = "POR-88";

/// Going second at your turn 1 (the prizes known, all Hariyama; Switch the turn's draw):
/// `opening`'s first card Active, the next `bench` on the Bench, the rest in the hand with
/// Hariyama; an Abra in the deck. No Energy but those listed.
fn board(opening: &[&'static str], bench: usize) -> Session<'static> {
    let mut list: Vec<(&str, u32)> = vec![(ABRA, 1), (SWITCH, 1)];
    for &p in opening {
        match list.iter_mut().find(|(q, _)| *q == p) {
            Some((_, n)) => *n += 1,
            None => list.push((p, 1)),
        }
    }
    let mut hand = opening.to_vec();
    while hand.len() < 7 {
        hand.push(HARIYAMA);
    }
    your_turn_1_going_second(decklist(&list), &hand, bench, &[HARIYAMA; 6], SWITCH)
}

/// The answer names `play` as not judged yet for `reason`, with nothing in the floor, the
/// range stopped with the case, and no piece named as having no way.
fn not_judged_for(answer: &MapAnswer, play: &str, reason: &str) {
    assert_eq!(answer.floor, 0.0, "{}", answer.dump);
    assert_eq!(answer.stop, Stop::NotJudged, "{}", answer.dump);
    assert!(answer.ceiling > 0.0, "{}", answer.dump);
    assert_eq!(answer.no_way, None, "{}", answer.dump);
    assert!(
        answer
            .dump
            .lines()
            .any(|l| l.contains(&format!("not judged yet: {play}"))
                && l.contains(&format!("its play can't be made ({reason})"))),
        "{}",
        answer.dump
    );
}

#[test]
fn a_trainer_that_would_do_nothing_on_a_way_held_alive_is_not_judged_yet() {
    // Makuhita Active with no Energy (it can't retreat), 5 Makuhita on the Bench (it is
    // full), Buddy-Buddy Poffin and Switch in the hand, Abra in the deck. Switch needs Abra on
    // the Bench; Poffin's way there has every need holding (Poffin in the hand, Abra in the
    // deck), but with a full Bench the engine refuses it: it would do nothing. Room on the
    // Bench isn't a need the map reads for a search to the Bench. (Benching from the hand
    // needs a Bench spot free, a piece no way is grown to yet: named too.)
    let s = board(
        &[MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, POFFIN],
        5,
    );
    let answer = checked_with(
        &s,
        &in_play(ABRA, Place::Active),
        &["Buddy-Buddy Poffin", "a Bench spot free"],
    );
    not_judged_for(
        &answer,
        "Buddy-Buddy Poffin",
        "refused by the engine: WouldHaveNoEffect",
    );
}

#[test]
fn an_attach_trigger_that_wouldnt_fire_is_not_judged_yet() {
    // Makuhita Active with no Energy, nothing on the Bench, Telepathic Psychic Energy and
    // Switch in the hand, Abra in the deck. Switch needs Abra on the Bench; the trigger's way
    // there has every need holding (the card in the hand, the turn's attachment unused, Abra
    // in the deck), but the map attaches it to Makuhita, not a Psychic Pokémon: the engine
    // would make the attachment and skip the trigger, so the map asks it first and gives up.
    // (Switch as a way to Makuhita on the Bench, with nothing Benched to switch in, would do
    // nothing: named too.)
    let s = board(&[MAKUHITA, TELEPATHIC], 0);
    let answer = checked_with(
        &s,
        &in_play(ABRA, Place::Active),
        &["Telepathic Psychic Energy", "Switch → "],
    );
    not_judged_for(
        &answer,
        "Telepathic Psychic Energy",
        "its attach trigger wouldn't fire there",
    );
}
