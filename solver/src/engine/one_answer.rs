//! Choices with one allowed answer (ticket M6c 36, `docs/engine.md`, "Choices with one
//! allowed answer"): with `Session::offer_one_answer_choices` the engine offers a choice it
//! would take itself, and `Choice::only_answer` answers it, read from the choice as offered
//! (its duplicates merged). The answer leads to the game the engine's own taking leads to.

use crate::cards::testing::*;
use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Session};
use crate::game::Id;
use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};

const ULTRA_BALL: &str = "MEG-131";
const ENERGY_SWITCH: &str = "MEG-115";
const LUNATONE: &str = "MEG-74";
const SOLROCK: &str = "MEG-75";
const RIOLU: &str = "MEG-76";
const MAKUHITA: &str = "MEG-72";
const HARIYAMA: &str = "MEG-73";
const FIGHTING: &str = "MEE-14";
const PSYCHIC: &str = "MEE-5";

fn deck() -> Vec<(String, u32)> {
    vec![
        (RIOLU.into(), 4),
        (MAKUHITA.into(), 4),
        (HARIYAMA.into(), 4),
        (LUNATONE.into(), 2),
        (SOLROCK.into(), 2),
        (ULTRA_BALL.into(), 2),
        (ENERGY_SWITCH.into(), 2),
        (FIGHTING.into(), 26),
        (PSYCHIC.into(), 14),
    ]
}

const PRIZES: [&str; 6] = [PSYCHIC; 6];

/// Plays `play` on `s` twice: once as the engine does today (it takes the choice itself) and
/// once with the choice offered. Returns the choice offered and the helper's answer, after
/// checking that answering it gives the same game as the engine's own taking.
fn offered(s: &Session, play: impl Fn(&mut Session)) -> (Choice, Vec<Pick>) {
    let mut taken = s.clone();
    play(&mut taken);
    let mut asked = s.clone();
    asked.offer_one_answer_choices();
    play(&mut asked);
    let Pause::Choice(choice) = asked.pause().clone() else {
        panic!("no choice offered: {:?}", asked.pause());
    };
    let answer = choice.only_answer().expect("one allowed answer");
    asked.answer(&answer).unwrap();
    assert_eq!(asked.state(), taken.state());
    assert_eq!(asked.pause(), taken.pause());
    (choice, answer)
}

#[test]
fn ultra_ball_with_exactly_two_other_cards_discards_both() {
    // Makuhita Active, 4 on the Bench; Ultra Ball, Hariyama and the Fighting Energy drawn.
    let opening = [MAKUHITA, MAKUHITA, MAKUHITA, RIOLU, RIOLU, ULTRA_BALL, HARIYAMA];
    let s = your_turn_1(deck(), &opening, 4, &PRIZES, FIGHTING);
    let ball = in_hand(&s, ULTRA_BALL)[0];
    let hariyama = in_hand(&s, HARIYAMA)[0];
    let energy = in_hand(&s, FIGHTING)[0];
    let (choice, answer) = offered(&s, |s| s.submit(Command::PlayCard { card: ball }).unwrap());
    assert_eq!(choice.kind, ChoiceKind::Discard);
    assert_eq!(answer, [Pick::Card(hariyama), Pick::Card(energy)]);
}

#[test]
fn lunatones_cost_with_one_basic_fighting_energy_discards_it() {
    // Lunar Cycle (MEG-74): "you may discard a Basic Fighting Energy card from
    // your hand in order to use this Ability", with Solrock on the Bench and one in hand.
    let opening = [LUNATONE, SOLROCK, FIGHTING, MAKUHITA, PSYCHIC, PSYCHIC, PSYCHIC];
    let s = your_turn_1(deck(), &opening, 1, &PRIZES, PSYCHIC);
    let lunatone = s.state().players[0].active.as_ref().unwrap().stack[0];
    let energy = in_hand(&s, FIGHTING)[0];
    let (choice, answer) = offered(&s, |s| {
        s.submit(Command::UseAbility { pokemon: lunatone }).unwrap()
    });
    assert_eq!(choice.kind, ChoiceKind::Discard);
    assert_eq!(answer, [Pick::Card(energy)]);
}

#[test]
fn energy_switch_with_two_basic_fighting_energy_on_one_riolu_moves_the_first() {
    // Attached in the same action: one option after merging.
    let board = with_attached_and_hand(
        RIOLU,
        &[MAKUHITA, RIOLU],
        &[],
        &[ENERGY_SWITCH, FIGHTING, FIGHTING],
    );
    let s = with_on_active(&board, 0, &[FIGHTING, FIGHTING]);
    let energy = s.state().players[0].active.as_ref().unwrap().attached.clone();
    let card = in_hand(&s, ENERGY_SWITCH)[0];
    let (choice, answer) = offered(&s, |s| s.submit(Command::PlayCard { card }).unwrap());
    assert_eq!(choice.kind, ChoiceKind::Attached);
    assert_eq!(answer, [Pick::Card(energy[0])]);
    assert_eq!(choice.alike, [(energy[0], vec![energy[1]])]);
}

#[test]
fn two_identical_benched_pokemon_to_promote_promote_the_first() {
    // Riolu Active, Poisoned with 70 damage, Knocked Out at Checkup; two Makuhita that came
    // into play together on the Bench.
    let hand = [RIOLU, MAKUHITA, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1(deck(), &hand, 2, &[FIGHTING; 6], FIGHTING);
    let riolu = s.state().players[0].active.as_ref().unwrap().stack[0];
    let s = with_damage(&s, riolu, 70);
    let s = with_conditions(&s, riolu, &[ConditionKind::Poisoned]);
    let bench: Vec<Id> = s.state().players[0].bench.iter().map(|pk| pk.stack[0]).collect();
    let (choice, answer) = offered(&s, |s| s.submit(Command::EndTurn).unwrap());
    assert_eq!(choice.kind, ChoiceKind::Promote);
    assert_eq!(answer, [Pick::Card(bench[0])]);
    assert_eq!(choice.alike, [(bench[0], vec![bench[1]])]);
}

#[test]
fn a_choice_with_two_allowed_answers_has_no_answer_from_the_helper() {
    // Energy Switch with a Basic Fighting Energy on Riolu and one on Makuhita: two options.
    let s = with_attached_and_hand(
        RIOLU,
        &[MAKUHITA, RIOLU],
        &[],
        &[ENERGY_SWITCH, FIGHTING, FIGHTING],
    );
    let riolu = s.state().players[0].active.as_ref().unwrap().stack[0];
    let makuhita = s.state().players[0].bench[0].stack[0];
    let [a, b] = in_hand(&s, FIGHTING)[..] else {
        panic!("two Basic Fighting Energy in hand")
    };
    let onto = |card, on| ChangeKind::Move {
        cards: vec![card],
        to: Loc {
            zone: Zone::Attached { on },
            player: None,
        },
    };
    let mut s = with_changes(&s, vec![onto(a, riolu), onto(b, makuhita)]);
    s.offer_one_answer_choices();
    let card = in_hand(&s, ENERGY_SWITCH)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    assert_eq!(choice.options, [Pick::Card(a), Pick::Card(b)]);
    assert_eq!(choice.only_answer(), None);
}
