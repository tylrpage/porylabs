//! Draw groups split on demand (tickets M6c 34 and 35, ADR 0012, `docs/solver.md`, "The map of
//! ways", step 2 item 3): a draw, and the `Prizes` chance a first deck search opens, start with
//! the classes the goal's ceiling reads kept apart, every other card counted together. A line
//! whose command reads a card the key counts together, or whose later chance step keeps apart
//! a class it counts together, splits its group by that class; the sub-groups are valued
//! again. A group above a step that splits splits by the step's new classes first (bottom up).
//! Each board is checked against the reference search (`map_active::checked`): the floor never
//! above it, the ceiling never below it.
//!
//! The cards, from their text: Fighting Gong: "Search your deck for a Basic Fighting Energy
//! card or a Basic Fighting Pokémon, reveal it, and put it into your hand. Then, shuffle your
//! deck." Lunatone's Lunar Cycle: "Once during your turn, if you have Solrock in play, you may
//! discard a Basic Fighting Energy card from your hand in order to use this Ability. Draw 3
//! cards. You can't use more than 1 Lunar Cycle Ability each turn." Switch: "Switch your
//! Active Pokémon with 1 of your Benched Pokémon." Solrock (MEG-75): Basic, Retreat Cost 1.
//! Makuhita (MEG-72): Basic, Retreat Cost 2. Riolu (MEG-76): Basic Fighting. Enriching Energy:
//! "As long as this card is attached to a Pokémon, it provides Colorless Energy. When you attach
//! this card from your hand to a Pokémon, draw 4 cards." The rulebook:
//! the prizes are set face down from the deck, unseen until taken, so the first search is the
//! first look at which cards are prized (`docs/engine.md`, "Unknown prizes").

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::{LUNATONE, SOLROCK, SWITCH, contents};
use super::map_active::{checked, checked_with, map_at};
use super::map_draws::ENRICHING_ENERGY;
use super::*;
use crate::cards::testing::as_you_saw_it;
use crate::solver::{Place, Thinning};

const FIGHTING_GONG: &str = "MEG-116";
const FIGHTING: &str = "MEE-14";

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

/// Going second at your first turn, as you saw it (none of your prizes known): Solrock Active
/// with no Energy (Retreat Cost 1), Riolu Benched, Fighting Gong and 4 Hariyama in the hand,
/// no Energy there. 4 Basic Fighting Energy in the deck; the rest of the 60 Hariyama.
fn energy_only_in_the_deck() -> Session<'static> {
    let list = [(SOLROCK, 1), (RIOLU, 1), (FIGHTING_GONG, 1), (FIGHTING, 4)];
    let hand = [
        SOLROCK,
        RIOLU,
        FIGHTING_GONG,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let s = your_turn_1_going_second(decklist(&list), &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    as_you_saw_it(&s, 0)
}

#[test]
fn a_search_taking_a_card_the_key_counts_together_splits_its_group_by_that_class() {
    // "Riolu is Active": the goal's ceiling reads only Riolu, which isn't in the pool, so the
    // `Prizes` chance Fighting Gong opens is one group at first. Fighting Gong takes a Basic
    // Fighting Energy for the Retreat Cost: a card the key counts with the others, so the
    // group splits by the Energy's class. The line works unless all 4 are prized:
    // 1 - C(48,2) / C(52,6).
    let s = energy_only_in_the_deck();
    let answer = checked(&s, &riolu_active());
    let all_prized = choose(48, 2) / choose(52, 6);
    assert!(
        (answer.floor - (1.0 - all_prized)).abs() < 1e-12,
        "{}\n{}",
        answer.floor,
        answer.dump
    );
    assert!(
        answer.dump.contains(&format!("needs {FIGHTING} kept apart")),
        "{}",
        answer.dump
    );
}

/// Going second at your first turn, as you saw it: Makuhita Active with no Energy (Retreat
/// Cost 2: the turn's attachment can't pay it), Riolu, Lunatone and Solrock Benched, Fighting
/// Gong and 2 Hariyama in the hand. One Basic Fighting Energy and 4 Switch in the deck; the
/// rest of the 60 Hariyama.
fn a_draw_after_the_search() -> Session<'static> {
    let list = [
        (MAKUHITA, 1),
        (RIOLU, 1),
        (LUNATONE, 1),
        (SOLROCK, 1),
        (FIGHTING_GONG, 1),
        (FIGHTING, 1),
        (SWITCH, 4),
    ];
    let hand = [
        MAKUHITA,
        RIOLU,
        LUNATONE,
        SOLROCK,
        FIGHTING_GONG,
        HARIYAMA,
        HARIYAMA,
    ];
    let s = your_turn_1_going_second(decklist(&list), &hand, 3, &[HARIYAMA; 6], HARIYAMA);
    as_you_saw_it(&s, 0)
}

#[test]
fn a_search_followed_by_a_draw_splits_its_group_by_the_draws_classes() {
    // Fighting Gong takes the Energy (the group splits by its class), Lunar Cycle discards it
    // to draw 3, and a Switch drawn brings Riolu up. The draw starts coarse too (its pool has
    // no Riolu: one group), its outcome three of the cards the map knows nothing of, so its
    // lines close below its own ceiling and it splits by the lookup's classes. Switch's is one
    // the `Prizes` group above counts with the others: how many Switch are left in the deck
    // changes the draw's chances, so that group splits by Switch's class first, bottom up.
    // Where Fighting Gong finds no Energy, Lunar Cycle is refused for its own cost (no Basic
    // Fighting Energy in the hand to discard), a need of the play the map doesn't read yet
    // (#179): a case not judged yet (#198).
    let s = a_draw_after_the_search();
    let answer = checked_with(&s, &riolu_active(), &["Lunatone's Lunar Cycle"]);
    assert!(
        answer.dump.contains("refused by the engine: ConditionNotMet"),
        "{}",
        answer.dump
    );
    assert!(answer.floor > 0.0, "{}", answer.dump);
    assert!(
        answer.dump.contains(&format!("needs {FIGHTING} kept apart")),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains(&format!(
            "SPLIT  a group of Fighting Gong's chance step, by {SWITCH}, which the chance step of Lunatone's Lunar Cycle below it keeps apart"
        )),
        "{}",
        answer.dump
    );
}

/// Going second at your first turn, as you saw it: Solrock Active with no Energy (Retreat Cost
/// 1), Lunatone Benched, 2 Basic Fighting Energy and 3 Hariyama in the hand. Riolu, 4 Fighting
/// Gong, 45 Switch and 2 Hariyama among the 52 unseen cards.
fn a_drawn_search() -> Session<'static> {
    let list = [
        (SOLROCK, 1),
        (LUNATONE, 1),
        (FIGHTING, 2),
        (RIOLU, 1),
        (FIGHTING_GONG, 4),
        (SWITCH, 45),
        (HARIYAMA, 6),
    ];
    let hand = [
        SOLROCK, LUNATONE, FIGHTING, FIGHTING, HARIYAMA, HARIYAMA, HARIYAMA,
    ];
    let s = your_turn_1_going_second(contents(&list), &hand, 1, &[SWITCH; 6], HARIYAMA);
    as_you_saw_it(&s, 0)
}

#[test]
fn a_line_playing_a_drawn_search_splits_the_draws_group_by_the_searchs_class() {
    // Lunar Cycle discards an Energy to draw 3; a Fighting Gong drawn takes Riolu, it's
    // benched, the other Energy attached and Solrock retreated. The draw is keyed first by
    // Riolu (the class the goal's ceiling reads); its outcome takes the 2 Hariyama first (the
    // cards the map knows nothing of), then a Fighting Gong. Playing it reads a card the draw
    // brought that the key counts with Switch and Hariyama: the group splits by Fighting
    // Gong's class.
    let s = a_drawn_search();
    let answer = checked(&s, &riolu_active());
    assert!(answer.floor > 0.0, "{}", answer.dump);
    assert!(
        answer
            .dump
            .contains(&format!("Fighting Gong: needs {FIGHTING_GONG} kept apart")),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains(&format!(
            "SPLIT  a group of Lunatone's Lunar Cycle's chance step, by {FIGHTING_GONG}"
        )),
        "{}",
        answer.dump
    );
}

/// Going second at your first turn, as you saw it: Solrock Active with no Energy (Retreat Cost
/// 1), Lunatone Benched, Enriching Energy, a Basic Fighting Energy and 3 Hariyama in the hand.
/// Riolu and 4 Fighting Gong among the 52 unseen cards, the rest Hariyama.
fn a_test_over_the_hand_after_a_draw() -> Session<'static> {
    let list = [
        (SOLROCK, 1),
        (LUNATONE, 1),
        (ENRICHING_ENERGY, 1),
        (FIGHTING, 1),
        (RIOLU, 1),
        (FIGHTING_GONG, 4),
    ];
    let hand = [
        SOLROCK,
        LUNATONE,
        ENRICHING_ENERGY,
        FIGHTING,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let s = your_turn_1_going_second(decklist(&list), &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    as_you_saw_it(&s, 0)
}

#[test]
fn a_test_over_the_hand_after_a_draw_splits_its_group_by_what_it_tested() {
    // Enriching Energy attached to Solrock draws 4 (and pays its Retreat Cost); Lunar Cycle
    // then discards the Basic Fighting Energy to draw 3. Its cost tests every card in the hand
    // for a Basic Fighting Energy card, the 4 drawn too (`docs/engine.md`, "What a command
    // read"): the drawn Hariyama it tested are cards the draw's key counts with Fighting Gong,
    // so the draw's group splits by Hariyama's class.
    let s = a_test_over_the_hand_after_a_draw();
    let answer = checked(&s, &riolu_active());
    assert!(answer.floor > 0.0, "{}", answer.dump);
    assert!(
        answer
            .dump
            .contains(&format!("Lunatone's Lunar Cycle: needs {HARIYAMA} kept apart")),
        "{}",
        answer.dump
    );
}

const ULTRA_BALL: &str = "MEG-131";
const PECHARUNT_EX: &str = "SFA-39";
const PAWNIARD: &str = "PR-SV-111";
const DUNSPARCE: &str = "PRE-79";
const DUDUNSPARCE: &str = "PRE-80";
const AIR_BALLOON: &str = "ASC-181";

fn pawniard_active() -> Goal {
    in_play(PAWNIARD, Place::Active)
}

/// Going first, your turn 2, as you saw it: Makuhita Active with no Energy (Retreat Cost 2),
/// Pawniard (Darkness, SVP 111) and Dunsparce Benched since your first turn, Ultra Ball and 2
/// Hariyama in the hand (the other cards drawn put in the discard pile). Pecharunt ex,
/// Dudunsparce and 4 Air Balloon among the 51 unseen cards, the rest Hariyama.
fn a_search_whose_pick_depends_on_the_prizes() -> Session<'static> {
    let list = [
        (MAKUHITA, 1),
        (PAWNIARD, 1),
        (DUNSPARCE, 1),
        (ULTRA_BALL, 1),
        (PECHARUNT_EX, 1),
        (DUDUNSPARCE, 1),
        (AIR_BALLOON, 4),
    ];
    let hand = [
        MAKUHITA, PAWNIARD, DUNSPARCE, ULTRA_BALL, HARIYAMA, HARIYAMA, HARIYAMA,
    ];
    let mut s = your_turn_1(decklist(&list), &hand, 2, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    let extra: Vec<_> = s.state().players[0]
        .hand
        .iter()
        .copied()
        .filter(|&id| s.state().print_of(id) == Some(HARIYAMA))
        .skip(2)
        .collect();
    assert_eq!(extra.len(), 3);
    let s = with_in_discard(&s, &extra);
    assert_eq!(s.state().players[0].hand.len(), 3);
    as_you_saw_it(&s, 0)
}

/// Subjugating Chains: "switch 1 of your Benched Darkness Pokémon, except any Pecharunt ex,
/// with your Active Pokémon". Run Away Draw: "draw 3 cards. If you drew any cards in this way,
/// shuffle this Pokémon and all attached cards into your deck." Air Balloon: "The Retreat Cost
/// of the Pokémon this card is attached to is {C}{C} less."
///
/// Pecharunt ex not prized: Ultra Ball takes it, it's Benched, and Subjugating Chains brings
/// Pawniard up. Prized: Ultra Ball takes Dudunsparce, Dunsparce evolves, Run Away Draw draws
/// 3, and an Air Balloon drawn lets Makuhita retreat. The goal's ceiling reads only Pawniard,
/// in play, so the `Prizes` chance Ultra Ball opens starts as one group; the card Ultra Ball
/// takes is read (its pick), and which one it takes depends on the prizes: the group splits by
/// Pecharunt ex's class.
#[test]
fn a_search_whose_pick_depends_on_the_prizes_splits_the_prizes_group_by_its_class() {
    let s = a_search_whose_pick_depends_on_the_prizes();
    // The reference is inside the range; that the answer equals it is the ignored test below.
    let answer = map_at(&s, &pawniard_active(), Thinning::All);
    assert!(
        answer.dump.contains(&format!("needs {PECHARUNT_EX} kept apart")),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains(&format!(
            "SPLIT  a group of Ultra Ball's chance step, by {PECHARUNT_EX}"
        )),
        "{}",
        answer.dump
    );
}

/// The same board run to the end: the answer is the reference's. Ignored (owner, 2026-12-13):
/// since #201 Ultra Ball's choice is a node of answers, and the line with Pecharunt ex prized
/// (Ultra Ball takes Dudunsparce, Run Away Draw, an Air Balloon, retreat) is found: the floor
/// is the reference's (90.67%, 383 positions). The ceiling stays 100% for two cases not judged
/// yet, one per open ticket:
/// - #208: the cards attached to Dudunsparce, shuffled into the deck with it.
/// - #214: Run Away Draw's condition on having drawn, which reads the draw step before it.
#[test]
#[ignore = "cases not judged yet: #208, #214"]
fn a_search_whose_pick_depends_on_the_prizes_is_valued_as_the_reference() {
    let s = a_search_whose_pick_depends_on_the_prizes();
    let reference = odds_at(s.record(), s.record().main_line_end(), &pawniard_active());
    let answer = checked(&s, &pawniard_active());
    assert!(
        (answer.floor - reference).abs() < 1e-12,
        "{reference}\n{}",
        answer.dump
    );
    assert!(
        (answer.ceiling - reference).abs() < 1e-12,
        "{reference}\n{}",
        answer.dump
    );
}

fn choose(n: u32, k: u32) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}
