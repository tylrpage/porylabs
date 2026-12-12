//! A once-a-turn Ability on the map (ticket M6c 21, `docs/solver.md`, "The map of ways"): it
//! needs one piece, "a Pokémon of the print in play that hasn't used its Ability this turn",
//! and putting another Pokémon of the print into play is a way to it, grown by the rules for a
//! Pokémon in play. Each board is checked three ways (`map_active::checked`): never above the
//! reference search, never below the site's solver at any thinning level, the dump naming
//! each way of the line.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2, Active with no
//! Energy; Riolu (MEG-76), Basic, Benched. Switch: "Switch your Active Pokémon with 1 of your
//! Benched Pokémon." Draw 2 Pokémon (test-only), Basic: "Once during your turn, you may draw 2
//! cards." Item Recovery Pokémon (test-only), Basic: "Once during your turn, you may put an
//! Item card from your discard pile into your hand." Lunatone (MEG-74), Lunar Cycle: "Once
//! during your turn, if you have Solrock in play, you may discard a Basic Fighting Energy card
//! from your hand in order to use this Ability. Draw 3 cards. You can't use more than 1 Lunar
//! Cycle Ability each turn." (owner, 2026-12-02: with two Lunatone in play, still one Lunar
//! Cycle a turn). The rulebook: "Once during your turn" limits each Pokémon, so another
//! Pokémon with the same Ability can use its own; the 6 Prize cards are face down, so before
//! the player's first look at their deck any unseen card is as likely to be prized as any
//! other.

use super::in_play_piece::in_play;
use super::inert::{LUNATONE, SOLROCK, SWITCH};
use super::map_active::{checked, checked_with, played, ways};
use super::map_draws::makuhita_stuck;
use super::*;
use crate::cards::testing::{
    BLANK_ITEM, DRAW_2_POKEMON, ITEM_RECOVERY_POKEMON, in_hand as hand_cards, with_in_discard,
};
use crate::engine::{Command, Outcome, Pause, Pick, Session};
use crate::game::Id;
use crate::solver::Place;

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

fn choose(n: u32, k: u32) -> f64 {
    (0..k).map(|i| (n - i) as f64 / (k - i) as f64).product()
}

fn at_least_one(pool: u32, k: u32, n: u32) -> f64 {
    1.0 - choose(pool - k, n) / choose(pool, n)
}

fn active_is(s: &Session, print: &str) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(print)
}

fn benched(s: &Session, print: &str) -> Vec<Id> {
    s.state().players[0]
        .bench
        .iter()
        .filter(|pk| s.state().print_of(pk.stack[0]) == Some(print))
        .map(|pk| pk.stack[0])
        .collect()
}

/// The draw's outcome with no card of `print` among those drawn.
fn without(s: &mut Session, print: &str) {
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let (outcome, _) = chance
        .outcomes()
        .into_iter()
        .find(|(o, _)| matches!(o, Outcome::Cards(c) if !c.iter().any(|p| p == print)))
        .unwrap();
    s.call(outcome).unwrap();
}

#[test]
fn a_second_draw_2_pokemon_drawn_after_the_first_used_its_ability_is_benched_and_draws() {
    // One Draw 2 Pokémon in the hand, the other among the 52 unseen cards with the 2 Switch.
    // The first is benched and draws 2: a Switch drawn (1 − C(50,2)/C(52,2)), or else the
    // other Draw 2 Pokémon with one of the 49 other cards (49 of the C(52,2) pairs), benched
    // to draw 2 of the 50 left.
    let s = makuhita_stuck(
        &[(DRAW_2_POKEMON, 2), (SWITCH, 2), (BLANK_ITEM, 5)],
        &[DRAW_2_POKEMON, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    // Switch played to put Makuhita on the Bench doesn't say who comes up (M6c 22).
    let answer = checked_with(
        &s,
        &riolu_active(),
        &["a choice the way doesn't settle (which Benched Pokémon)"],
    );
    let closed_form = at_least_one(52, 2, 2) + 49.0 / choose(52, 2) * at_least_one(50, 2, 2);
    assert!(
        (answer.floor - closed_form).abs() < 1e-12,
        "{} vs {closed_form}\n{}",
        answer.floor,
        answer.dump
    );
    // The Switch case (M6c 22) is met only at reads where Switch to Riolu makes the goal, so
    // it adds nothing to the ceiling.
    assert_eq!(answer.floor, answer.ceiling);
    assert!(!answer.dump.contains("Ability not used"), "{}", answer.dump);
    assert!(
        answer
            .dump
            .contains("Draw 2 Pokémon in play that hasn't used its Ability this turn"),
        "{}",
        answer.dump
    );
    // Past the draw with the second Draw 2 Pokémon and no Switch: it is benched and draws.
    let mut s = s;
    s.submit(Command::PlayBasic {
        card: hand_cards(&s, DRAW_2_POKEMON)[0],
    })
    .unwrap();
    let first = benched(&s, DRAW_2_POKEMON)[0];
    s.submit(Command::UseAbility { pokemon: first }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let (drawn, _) = chance
        .outcomes()
        .into_iter()
        .find(|(o, _)| {
            matches!(o, Outcome::Cards(c)
                if c.iter().any(|p| p == DRAW_2_POKEMON) && !c.iter().any(|p| p == SWITCH))
        })
        .unwrap();
    s.call(drawn).unwrap();
    let answer = checked_with(
        &s,
        &riolu_active(),
        &["a choice the way doesn't settle (which Benched Pokémon)"],
    );
    assert!(
        (answer.floor - at_least_one(50, 2, 2)).abs() < 1e-12,
        "{}",
        answer.dump
    );
    assert_eq!(ways(&answer)[..2], ["bench", "Draw 2 Pokémon's Draw 2"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn a_second_pokemon_of_a_print_whose_ability_is_not_a_draw_is_benched_to_use_it() {
    // Switch and a Blank Item in the discard pile; one Item Recovery Pokémon benched has taken
    // the Blank Item back. The other, in the hand, is benched and takes Switch back: Switch
    // makes Riolu Active, 100%. The piece is read from `once_per_turn`, not from a draw.
    let s = makuhita_stuck(
        &[(ITEM_RECOVERY_POKEMON, 2), (SWITCH, 1), (BLANK_ITEM, 6)],
        &[
            ITEM_RECOVERY_POKEMON,
            ITEM_RECOVERY_POKEMON,
            SWITCH,
            BLANK_ITEM,
            BLANK_ITEM,
        ],
        BLANK_ITEM,
    );
    let switch = hand_cards(&s, SWITCH)[0];
    let blank = hand_cards(&s, BLANK_ITEM)[0];
    let mut s = with_in_discard(&s, &[switch, blank]);
    s.submit(Command::PlayBasic {
        card: hand_cards(&s, ITEM_RECOVERY_POKEMON)[0],
    })
    .unwrap();
    let first = benched(&s, ITEM_RECOVERY_POKEMON)[0];
    s.submit(Command::UseAbility { pokemon: first }).unwrap();
    if let Pause::Choice(_) = s.pause() {
        s.answer(&[Pick::Card(blank)]).unwrap();
    }
    assert_eq!(s.state().players[0].discard, vec![switch]);
    let answer = checked(&s, &riolu_active());
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0), "{}", answer.dump);
    assert_eq!(
        ways(&answer),
        ["bench", "Item Recovery Pokémon's Recover", "Switch"]
    );
    let end = played(&s, &answer);
    assert!(active_is(&end, RIOLU));
    assert_eq!(benched(&end, ITEM_RECOVERY_POKEMON).len(), 2);
}

#[test]
fn a_second_lunatone_does_not_use_lunar_cycle_after_the_first_has() {
    // Lunatone and Solrock benched, Lunar Cycle used (no Switch among the 3 drawn); the other
    // Lunatone in the hand. Its Lunar Cycle is refused by the by-name limit, so no line uses
    // it: with no other draw or search, Switch never comes, 0%.
    let mut s = makuhita_stuck(
        &[
            (LUNATONE, 2),
            (SOLROCK, 1),
            (FIGHTING, 3),
            (SWITCH, 2),
            (BLANK_ITEM, 4),
        ],
        &[LUNATONE, LUNATONE, SOLROCK, FIGHTING, FIGHTING],
        BLANK_ITEM,
    );
    for print in [LUNATONE, SOLROCK] {
        s.submit(Command::PlayBasic {
            card: hand_cards(&s, print)[0],
        })
        .unwrap();
    }
    let first = benched(&s, LUNATONE)[0];
    s.submit(Command::UseAbility { pokemon: first }).unwrap();
    if let Pause::Choice(_) = s.pause() {
        s.answer(&[Pick::Card(hand_cards(&s, FIGHTING)[0])]).unwrap();
    }
    without(&mut s, SWITCH);
    assert!(!hand_cards(&s, FIGHTING).is_empty());
    let answer = checked(&s, &riolu_active());
    assert_eq!((answer.floor, answer.ceiling), (0.0, 0.0), "{}", answer.dump);
    assert!(answer.line.iter().all(|p| !p.way.contains("Lunar Cycle")));
    // The same with the second Lunatone already benched.
    s.submit(Command::PlayBasic {
        card: hand_cards(&s, LUNATONE)[0],
    })
    .unwrap();
    let answer = checked(&s, &riolu_active());
    assert_eq!((answer.floor, answer.ceiling), (0.0, 0.0), "{}", answer.dump);
    assert!(answer.line.iter().all(|p| !p.way.contains("Lunar Cycle")));
}
