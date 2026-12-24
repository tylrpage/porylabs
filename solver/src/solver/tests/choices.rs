//! A choice in a play, read option by option (#321): "Choose 1" and "You may …. If you do, …". An option is
//! worth what it brings itself, and what it costs is wanted for that alone. The seam is the forward search's
//! odds, against odds worked out by hand from the card text and against the plain reference
//! (`every_word.rs`), which reads no description.
//!
//! No Standard card has a step to leave that runs before the attack and that the engine can run
//! (`cards.json`, "you may" with "If you do", 2026-12-23, `may_discard_item.rs`), nor a choice where an option
//! costs cards of the hand ("Choose 1", "or discard": Kieran, Great Haul Net and Blowtorch), so test-only
//! texts stand in.

use super::described::{in_play, plain, searched};
use super::every_word::{Board, InPlayNow};
use super::inert::SOLROCK;
use super::*;
use crate::cards::dsl::*;
use crate::cards::testing::{
    DRAW_2_POKEMON, DRAW_OR_SWITCH_SUPPORTER, FILLER_STAGE_2 as F, MAY_DISCARD_ITEM, MAY_DISCARD_POKEMON,
    PLAIN_STADIUM,
};
use crate::cards::{self, CardDef, CardEffect, PokemonEffect, Script};
use crate::solver::Place;
use crate::solver::forward::Odds;

const BOSS: &str = "ASC-183";
const NIGHT_STRETCHER: &str = "ASC-196"; // a Pokémon or a Basic Energy from the discard pile
const SECRET_BOX: &str = "TWM-163"; // discard 3: an Item, a Tool, a Supporter and a Stadium from the deck
const AIR_BALLOON: &str = "ASC-181"; // Tool
const LUCKY_HELMET: &str = "TWM-158"; // Tool
const KIERAN: &str = "PRE-113"; // switch, or 30 more damage this turn
const ENRICHING_ENERGY: &str = "SSP-191"; // attached from the hand: draw 4

/// These in play, your hand (the turn's draw, a filler, joins it), and a deck of 9: these and fillers.
fn board(stacks: &[&[&'static str]], hand: &[&'static str], deck: &[&'static str]) -> Board {
    let of = |stack: &&[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    let mut deck = deck.to_vec();
    deck.resize(9, F);
    Board {
        pokemon: stacks.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck,
        ..Board::default()
    }
}

fn discarded(board: Board, discard: &[&'static str]) -> Board {
    Board {
        discard: discard.to_vec(),
        ..board
    }
}

fn both(prints: [&str; 2]) -> Goal {
    Goal::And {
        parts: prints.iter().map(|p| in_hand(p, 1)).collect(),
    }
}

/// The goal has these odds, and the plain reference's. On this thread alone: a card file that stands in for
/// another is only there.
fn stands(board: Board, goal: Goal, odds: f64) -> Odds {
    let s = board.build();
    let (found, most) = (searched(&s, &goal, None), plain(&s, &goal).unwrap());
    assert!(
        close(found.odds, odds) && close(most, odds),
        "{goal:?}: {}, the plain reference {most}, not {odds}",
        found.odds
    );
    found
}

/// May Discard Item with another text.
fn item(text: impl Into<Script>) -> &'static CardDef {
    changed(MAY_DISCARD_ITEM, |def| def.effect = CardEffect::Item(text.into()))
}

fn changed(print: &str, change: impl FnOnce(&mut CardDef)) -> &'static CardDef {
    let mut def: CardDef = cards::of(print).unwrap().clone();
    change(&mut def);
    Box::leak(Box::new(def))
}

/// "You may discard a Basic Energy card from your hand. If you do, …"
fn may_discard_energy_to(then: impl Into<Script>) -> Script {
    you_may(discard(Hand, 1).of(basic_energy()))
        .if_you_do(then)
        .into()
}

// ---- a step the player may leave ------------------------------------------------------------------

/// May Discard Item draws 1, and 2 more for an Energy.
#[test]
fn an_option_is_taken_for_what_follows_it() {
    let with = |hand: &[&'static str]| board(&[&[RIOLU]], hand, &[BOSS]);
    stands(with(&[MAY_DISCARD_ITEM, FIGHTING]), in_hand(BOSS, 1), 3.0 / 9.0);
    stands(with(&[MAY_DISCARD_ITEM]), in_hand(BOSS, 1), 1.0 / 9.0);
}

#[test]
fn an_option_is_left_when_it_costs_a_card_the_goal_needs() {
    let with = |hand: &[&'static str]| board(&[&[RIOLU]], hand, &[BOSS]);
    let goal = || both([BOSS, FIGHTING]);
    stands(with(&[MAY_DISCARD_ITEM, FIGHTING]), goal(), 1.0 / 9.0);
    stands(with(&[MAY_DISCARD_ITEM, FIGHTING, FIGHTING]), goal(), 3.0 / 9.0);
}

/// The Energy is taken back from the discard pile, or attached for the cost May Discard Pokémon's Ability pays
/// in play.
#[test]
fn an_option_is_paid_for_by_another_play() {
    let in_discard = |stack: &[&'static str], hand: &[&'static str]| {
        discarded(board(&[stack], hand, &[BOSS]), &[FIGHTING])
    };
    let boss = || in_hand(BOSS, 1);
    stands(
        in_discard(&[RIOLU], &[MAY_DISCARD_ITEM, NIGHT_STRETCHER]),
        boss(),
        3.0 / 9.0,
    );
    stands(
        board(&[&[MAY_DISCARD_POKEMON]], &[FIGHTING], &[BOSS]),
        boss(),
        2.0 / 9.0,
    );
    stands(
        in_discard(&[MAY_DISCARD_POKEMON], &[NIGHT_STRETCHER]),
        boss(),
        2.0 / 9.0,
    );
    stands(board(&[&[MAY_DISCARD_POKEMON]], &[], &[BOSS]), boss(), 0.0);
}

/// The Ability draws 2 first. Of the 36 pairs, 8 have Boss's Orders; 7 have the Energy without it, and the Item
/// then draws 3 of 7; after the other 21 it draws 1 of 7, and 2 of the 6 left when that is the Energy.
#[test]
fn an_options_cost_is_drawn_before_it() {
    let start = board(
        &[&[RIOLU], &[DRAW_2_POKEMON]],
        &[MAY_DISCARD_ITEM],
        &[BOSS, FIGHTING],
    );
    let last = 1.0 / 7.0 + 1.0 / 7.0 * 2.0 / 6.0;
    stands(
        start,
        in_hand(BOSS, 1),
        (8.0 + 7.0 * 3.0 / 7.0 + 21.0 * last) / 36.0,
    );
}

/// Secret Box needs 3 other cards. The turn's draw is 1, and the option leaves 3 more than it takes.
#[test]
fn an_option_that_leaves_more_cards_than_it_takes_pays_a_cost() {
    cards::with_instead(item(may_discard_energy_to(draw(4))), || {
        let odds = |hand: &[&'static str], discard: &[&'static str], odds| {
            let start = board(&[&[RIOLU]], hand, &[AIR_BALLOON]);
            stands(discarded(start, discard), in_hand(AIR_BALLOON, 1), odds);
        };
        odds(&[MAY_DISCARD_ITEM, SECRET_BOX, FIGHTING], &[], 1.0);
        odds(&[MAY_DISCARD_ITEM, SECRET_BOX, NIGHT_STRETCHER], &[FIGHTING], 1.0);
        odds(&[MAY_DISCARD_ITEM, SECRET_BOX], &[], 0.0);
    });
}

/// The same text wherever a card file has a script: 2 of 9 cards for the Energy, none without.
#[test]
fn a_choice_is_read_in_every_kind_of_script() {
    let text = || may_discard_energy_to(draw(2));
    let ability = PokemonEffect {
        ability: Some(once_per_turn(text())),
        attacks: Vec::new(),
    };
    let with = |def: &'static CardDef, stack: &'static str, hand: &[&'static str], stadium| {
        cards::with_instead(def, || {
            for (energy, odds) in [(Some(FIGHTING), 2.0 / 9.0), (None, 0.0)] {
                let hand: Vec<_> = hand.iter().copied().chain(energy).collect();
                let start = Board {
                    stadium,
                    ..board(&[&[stack]], &hand, &[BOSS])
                };
                stands(start, in_hand(BOSS, 1), odds);
            }
        });
    };
    with(item(text()), RIOLU, &[MAY_DISCARD_ITEM], None);
    let supporter = changed(DRAW_OR_SWITCH_SUPPORTER, |def| {
        def.effect = CardEffect::Supporter(text());
    });
    with(supporter, RIOLU, &[DRAW_OR_SWITCH_SUPPORTER], None);
    let pokemon = changed(DRAW_2_POKEMON, |def| def.effect = CardEffect::Pokemon(ability));
    with(pokemon, DRAW_2_POKEMON, &[], None);
    let energy = changed(ENRICHING_ENERGY, |def| {
        let CardEffect::Energy(energy) = &mut def.effect else {
            unreachable!("an Energy")
        };
        energy.on_attach.as_mut().unwrap().script = text();
    });
    with(energy, RIOLU, &[ENRICHING_ENERGY], None);
    let stadium = changed(PLAIN_STADIUM, |def| def.stadium_use = Some(text()));
    with(stadium, RIOLU, &[], Some(PLAIN_STADIUM));
}

/// "Choose 1" after "If you do": each of its options is worth the Energy for a goal of its own.
#[test]
fn a_choice_inside_an_option_is_read_the_same_way() {
    let then = choose_one([Script::from(draw(2)), switch_active().into()]);
    cards::with_instead(item(may_discard_energy_to(then)), || {
        let start = |discard: &[&'static str]| {
            let hand = [MAY_DISCARD_ITEM, NIGHT_STRETCHER];
            discarded(board(&[&[RIOLU], &[SOLROCK]], &hand, &[BOSS]), discard)
        };
        for (goal, odds) in [
            (in_hand(BOSS, 1), 2.0 / 9.0),
            (in_play(SOLROCK, Place::Active), 1.0),
        ] {
            stands(start(&[FIGHTING]), goal.clone(), odds);
            stands(start(&[]), goal, 0.0);
        }
    });
}

// ---- a choice the player has to make --------------------------------------------------------------

/// Kieran switches, or adds damage, which no goal reads. With an empty Bench, Draw or Switch Supporter
/// only draws.
#[test]
fn the_option_that_helps_is_taken() {
    let start = board(&[&[RIOLU], &[SOLROCK]], &[KIERAN], &[]);
    stands(start, in_play(SOLROCK, Place::Active), 1.0);
    let hand = [DRAW_OR_SWITCH_SUPPORTER];
    stands(board(&[&[RIOLU]], &hand, &[BOSS]), in_hand(BOSS, 1), 1.0 / 9.0);
    let start = board(&[&[RIOLU], &[SOLROCK]], &hand, &[]);
    stands(start, in_play(SOLROCK, Place::Active), 1.0);
}

/// "Choose 1: discard a Basic Energy card from your hand and draw 2 cards; or discard a Pokémon Tool card
/// from your hand." Only the first helps, and its Energy is in the discard pile.
#[test]
fn an_option_whose_need_isnt_met_is_met_by_another_play() {
    let text = choose_one([
        discard(Hand, 1).of(basic_energy()).then(draw(2)),
        discard(Hand, 1).of(pokemon_tool()).into(),
    ]);
    cards::with_instead(item(text), || {
        let odds = |hand: &[&'static str], odds| {
            let start = discarded(board(&[&[RIOLU]], hand, &[BOSS]), &[FIGHTING]);
            stands(start, in_hand(BOSS, 1), odds);
        };
        odds(&[MAY_DISCARD_ITEM, AIR_BALLOON, NIGHT_STRETCHER], 2.0 / 9.0);
    });
}

/// "Draw a card. Choose 1: discard a Basic Energy card from your hand; or discard a Pokémon Tool card from
/// your hand." Neither helps, but the goal wants the Energy, so only a Tool keeps it: the Ability's 2 cards
/// have Boss's Orders (2/9), or the Item draws it (1/9) and one of the 2, of the 8 others, was the Tool.
#[test]
fn a_choice_that_cant_be_declined_tells_apart_what_it_may_take() {
    let text = draw(1).then(choose_one([
        discard(Hand, 1).of(basic_energy()),
        discard(Hand, 1).of(pokemon_tool()),
    ]));
    cards::with_instead(item(text), || {
        let start = board(
            &[&[RIOLU], &[DRAW_2_POKEMON]],
            &[MAY_DISCARD_ITEM, FIGHTING],
            &[BOSS, AIR_BALLOON],
        );
        let odds = 2.0 / 9.0 + 1.0 / 9.0 * 2.0 / 8.0;
        stands(start, both([BOSS, FIGHTING]), odds);
    });
}

/// "Draw 2 cards. Choose 1: discard a Basic Energy card from your hand; or discard a Pokémon Tool card from your
/// hand." The goal wants the Energy, so the 2 cards drawn have to be Boss's Orders and one of the 5 Tools: 5 of 36
/// pairs. On the way there the odds are never above that, though the last draw brings nothing more itself.
#[test]
fn a_choice_that_cant_be_declined_is_wanted_on_the_last_draw() {
    let text = draw(2).then(choose_one([
        discard(Hand, 1).of(basic_energy()),
        discard(Hand, 1).of(pokemon_tool()),
    ]));
    cards::with_instead(item(text), || {
        for tool in [AIR_BALLOON, LUCKY_HELMET] {
            let deck = [BOSS, tool, tool, tool, tool, tool];
            let start = board(&[&[RIOLU]], &[MAY_DISCARD_ITEM, FIGHTING], &deck);
            let found = stands(start, both([BOSS, FIGHTING]), 5.0 / 36.0);
            let floors: Vec<f64> = found.floors.iter().map(|floor| floor.odds).collect();
            assert!(
                floors.iter().all(|odds| *odds <= 5.0 / 36.0 + 1e-9),
                "{tool}: {floors:?}"
            );
        }
    });
}

// ---- an option's cost is its own -----------------------------------------------------------------

/// The Ability draws 2 of 9 cards before the Item is played. An option that brings nothing doesn't make that
/// draw tell the Energy it costs apart; one that draws does.
#[test]
fn what_an_option_costs_is_wanted_only_for_what_it_does() {
    let kinds = |text: Script| {
        cards::with_instead(item(text), || {
            let start = board(
                &[&[RIOLU], &[DRAW_2_POKEMON]],
                &[MAY_DISCARD_ITEM],
                &[BOSS, FIGHTING, FIGHTING],
            );
            let found = searched(&start.build(), &in_hand(BOSS, 1), None);
            let draws = &found.work.draws;
            let of = draws.iter().find(|(play, _)| play.starts_with("Ability of"));
            of.unwrap().1.kinds
        })
    };
    let nothing = || opponents_active_is_now(crate::game::action::ConditionKind::Poisoned);
    let only_draws = kinds(draw(1).into());
    assert_eq!(
        kinds(draw(1).then(you_may(discard(Hand, 1).of(basic_energy())).if_you_do(nothing()))),
        only_draws
    );
    let other = discard(Hand, 1).of(basic_energy());
    assert_eq!(
        kinds(choose_one([Script::from(draw(1)), other.into()]).into()),
        only_draws
    );
    let helps = you_may(discard(Hand, 1).of(basic_energy())).if_you_do(draw(2));
    assert!(kinds(draw(1).then(helps)) > only_draws);
}

/// The same where an attachment sets the text off: the Ability draws 2 of 9 cards, and the Tool the option costs
/// (another is in the hand) is alike with a filler all along.
#[test]
fn what_an_option_costs_isnt_wanted_when_an_attachment_sets_it_off() {
    let nothing = opponents_active_is_now(crate::game::action::ConditionKind::Poisoned);
    let energy = changed(ENRICHING_ENERGY, |def| {
        let CardEffect::Energy(energy) = &mut def.effect else {
            unreachable!("an Energy")
        };
        energy.on_attach.as_mut().unwrap().script = you_may(discard(Hand, 1).of(pokemon_tool()))
            .if_you_do(nothing)
            .into();
    });
    cards::with_instead(energy, || {
        let start = board(
            &[&[RIOLU], &[DRAW_2_POKEMON]],
            &[ENRICHING_ENERGY, LUCKY_HELMET],
            &[BOSS, AIR_BALLOON],
        );
        let attached = Goal::EnergyAttached {
            pokemon: None,
            energy: Vec::new(),
            at_least: 1,
        };
        let goal = Goal::And {
            parts: vec![attached, in_hand(BOSS, 1)],
        };
        stands(start, goal, 2.0 / 9.0);
    });
}
