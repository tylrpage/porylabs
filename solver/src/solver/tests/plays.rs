//! What a play needs, read from its description whoever gives it, a card or the rulebook (#267):
//! lines where a play only works once another play has met its condition or its cost, and
//! Pokémon that can't evolve this turn. The seam is the forward search's odds, against odds
//! worked out by hand from the card text and the rules.

use super::can_attack::{active, attach};
use super::described::{in_play, searched};
use super::inert::{SOLROCK, contents, play_first};
use super::*;
use crate::engine::Condition;
use crate::solver::Place;
use crate::solver::describe::Word;

const ABRA: &str = "MEG-54"; // Basic, Retreat Cost 1
const PECHARUNT_EX: &str = "SFA-39"; // switches in a Benched Darkness Pokémon, not a Pecharunt ex
const SABLEYE: &str = "TEF-107"; // Basic, Darkness, Retreat Cost 1
const HILDA: &str = "WHT-84"; // Supporter: an Evolution Pokémon and an Energy from the deck
const NIGHT_STRETCHER: &str = "ASC-196"; // Item: a Pokémon or Basic Energy from the discard pile
const WATER_3: &str = "SSP-48"; // Black Kyurem ex: Basic, Water, Retreat Cost 3 or more
const WATER_1: &str = "TWM-56"; // Froakie: Basic, Water, Retreat Cost 1
const MEGA_KANGASKHAN_EX: &str = "MEG-104"; // Run Errand: while Active, draw 2
const TELEPATHIC_PSYCHIC_ENERGY: &str = "POR-88"; // on a Psychic Pokémon: 2 Basic Psychic Pokémon to the Bench
const LATIAS_EX: &str = "SSP-76"; // Basic, Psychic
const MEOWTH_EX: &str = "POR-62"; // Basic; Benched from the hand, a Supporter from the deck
const AIR_BALLOON: &str = "ASC-181"; // Tool: Retreat Cost 2 less
const TOOL_SCRAPPER: &str = "ASC-212"; // Item: discards up to 2 Tools in play
const LIVELY_STADIUM: &str = "SSP-180"; // Basic Pokémon get +30 HP
const SURFING_BEACH: &str = "MEG-129"; // switches your Active Water Pokémon with a Benched one

/// Your turn 2 going second: `pokemon` in play since last turn, the first Active; `hand` in
/// hand with what is in `drawn`, this turn's draw last; Hariyama fills the deck and the opening hand.
fn board(pokemon: &[&'static str], hand: &[&'static str], drawn: [&'static str; 2]) -> Session<'static> {
    let mut opening = pokemon.to_vec();
    opening.extend(hand);
    opening.resize(7, HARIYAMA);
    let mut list: Vec<(&str, u32)> = Vec::new();
    super::can_attack::add(&mut list, &opening);
    super::can_attack::add(&mut list, &drawn);
    super::can_attack::add(&mut list, &[HARIYAMA; 12]);
    let bench = pokemon.len() - 1;
    let mut s = your_turn_1_going_second(contents(&list), &opening, bench, &[HARIYAMA; 6], drawn[0]);
    next_turn(&mut s, drawn[1]);
    s
}

/// Riolu Active (Retreat Cost 2), no Energy; Pecharunt ex and Makuhita Benched; Sableye and one
/// Energy in hand. Subjugating Chains can only bring in a Darkness Pokémon that isn't a Pecharunt
/// ex, so Sableye is Benched first, comes in, and retreats for the Energy.
#[test]
fn a_switch_wants_a_pokemon_it_can_bring_in() {
    let s = board(
        &[RIOLU, PECHARUNT_EX, MAKUHITA],
        &[SABLEYE, FIGHTING],
        [HARIYAMA, HARIYAMA],
    );
    let odds = searched(&s, &in_play(MAKUHITA, Place::Active), None);
    assert_eq!(odds.odds, 1.0);
    // Its "If you do" not known, the Ability isn't supported.
    let switched = Word::of_condition(&Condition::Switched);
    let hidden = searched(&s, &in_play(MAKUHITA, Place::Active), Some(switched));
    assert_eq!(hidden.odds, 0.0);
    // With no Darkness Pokémon to bring in, 1 Energy doesn't pay for Riolu.
    let s = board(
        &[RIOLU, PECHARUNT_EX, MAKUHITA],
        &[ABRA, FIGHTING],
        [HARIYAMA, HARIYAMA],
    );
    let odds = searched(&s, &in_play(MAKUHITA, Place::Active), None);
    assert_eq!(odds.odds, 0.0);
}

/// Run Errand draws 2 only while Mega Kangaskhan ex is Active: Abra retreats to it for the Energy
/// in hand. Every card left is a Solrock.
#[test]
fn an_ability_of_the_active_wants_its_pokemon_active() {
    let deck = contents(&[
        (ABRA, 1),
        (MEGA_KANGASKHAN_EX, 1),
        (FIGHTING, 1),
        (HARIYAMA, 6),
        (SOLROCK, 11),
    ]);
    let hand = [
        ABRA,
        MEGA_KANGASKHAN_EX,
        FIGHTING,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[SOLROCK; 6], HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    let goal = in_hand(SOLROCK, 1);
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
    let active = Word::of_condition(&Condition::ThisPokemonActive);
    assert_eq!(searched(&s, &goal, Some(active)).odds, 0.0);
}

/// The same with the Stadium in play: Surfing Beach takes a Water Active and a Water Benched
/// Pokémon.
#[test]
fn a_stadiums_use_wants_a_pokemon_it_can_bring_in() {
    let at = |second: &'static str| {
        let mut s = board(
            &[WATER_3, MAKUHITA],
            &[SURFING_BEACH, second, FIGHTING],
            [HARIYAMA, HARIYAMA],
        );
        play_first(&mut s, SURFING_BEACH);
        searched(&s, &in_play(MAKUHITA, Place::Active), None).odds
    };
    assert_eq!(at(WATER_1), 1.0);
    assert_eq!(at(ABRA), 0.0);
}

/// Ultra Ball and Hilda are the whole hand: Ultra Ball's cost is 2 other cards, so Hilda is
/// played first for two cards that are only discarded. Solrock can't be prized 7 times.
#[test]
fn a_cost_with_too_few_cards_in_hand_wants_any_cards() {
    let deck = contents(&[
        (RIOLU, 1),
        (MAKUHITA, 4),
        (ULTRA_BALL, 1),
        (HILDA, 1),
        (FIGHTING, 9),
        (SOLROCK, 7),
        (HARIYAMA, 7),
    ]);
    let hand = [RIOLU, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, ULTRA_BALL, HILDA];
    let mut s = your_turn_1_going_second(deck, &hand, 4, &[HARIYAMA; 6], FIGHTING);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, FIGHTING);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    let odds = searched(&s, &in_hand(SOLROCK, 1), None);
    assert_eq!(odds.odds, 1.0);
}

/// The hand is Ultra Ball, Hilda, Riolu and Makuhita, and the goal keeps the last two: there are
/// enough cards for the cost, but not to spare, so Hilda is played first for two that are.
#[test]
fn a_cost_wants_cards_to_spare_not_only_enough() {
    let deck = contents(&[
        (ABRA, 4),
        (RIOLU, 1),
        (MAKUHITA, 1),
        (ULTRA_BALL, 1),
        (HILDA, 1),
        (FIGHTING, 6),
        (SOLROCK, 7),
        (HARIYAMA, 9),
    ]);
    let hand = [ABRA, ABRA, ABRA, ABRA, ULTRA_BALL, HILDA, RIOLU];
    let mut s = your_turn_1_going_second(deck, &hand, 3, &[HARIYAMA; 6], MAKUHITA);
    next_turn(&mut s, FIGHTING);
    let abra = active(&s);
    attach(&mut s, FIGHTING, abra);
    let goal = Goal::And {
        parts: vec![in_hand(RIOLU, 1), in_hand(MAKUHITA, 1), in_hand(SOLROCK, 1)],
    };
    // Unless the 5 Energy left are all prized: 6 of the 21 cards not seen are prizes.
    let odds = searched(&s, &goal, None).odds;
    assert!(close(odds, 1.0 - 16.0 / choose(21, 6)), "{odds}");
}

/// Telepathic Psychic Energy searches only when attached to a Psychic Pokémon, and none is in play:
/// Abra is Benched for it. With only a Fighting Pokémon to Bench, never.
#[test]
fn a_trigger_wants_a_pokemon_it_fires_on() {
    let at = |basic: &'static str| {
        let deck = contents(&[
            (RIOLU, 1),
            (basic, 1),
            (TELEPATHIC_PSYCHIC_ENERGY, 1),
            (HARIYAMA, 6),
            (LATIAS_EX, 7),
            (FIGHTING, 4),
        ]);
        let hand = [
            RIOLU,
            basic,
            TELEPATHIC_PSYCHIC_ENERGY,
            HARIYAMA,
            HARIYAMA,
            HARIYAMA,
            HARIYAMA,
        ];
        let mut s = your_turn_1_going_second(deck, &hand, 0, &[LATIAS_EX; 6], HARIYAMA);
        next_turn(&mut s, HARIYAMA);
        searched(&s, &in_play(LATIAS_EX, Place::InPlay), None).odds
    };
    assert!(at(ABRA) > 0.0);
    assert_eq!(at(MAKUHITA), 0.0);
}

/// Forest of Vitality lets a Pokémon evolve the turn it was played, and has no card file: what it
/// does is left out, so a 0 that may rest on it names it.
#[test]
fn a_card_with_no_card_file_is_named() {
    let s = board(&[RIOLU], &[BLANK_ITEM, MAKUHITA], [ABRA, ABRA]);
    let odds = searched(&s, &in_play(HARIYAMA, Place::InPlay), None);
    let named: Vec<_> = odds
        .not_supported
        .iter()
        .filter(|n| n.this_turn)
        .map(|n| n.card.as_str())
        .collect();
    assert_eq!((odds.odds, named), (0.0, vec![BLANK_ITEM]));
}

/// The only Fighting Energy is on Abra, the Active: retreating discards it, and Night Stretcher
/// takes it back.
#[test]
fn a_retreats_cost_puts_an_energy_where_a_card_can_take_it() {
    let mut s = board(&[ABRA, RIOLU], &[NIGHT_STRETCHER], [FIGHTING, HARIYAMA]);
    let goal = in_hand(FIGHTING, 1);
    // Still in the hand of the board's own draw: attach it, this turn's attachment.
    let abra = active(&s);
    attach(&mut s, FIGHTING, abra);
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
}

/// Abra (Retreat Cost 1) is Active with no Energy and a Tool that changes nothing here, so Air
/// Balloon has no room on it. Tool Scrapper makes some, and Abra retreats for nothing.
#[test]
fn a_tool_with_no_room_wants_another_discarded() {
    let at = |scrapper: &'static str| {
        let s = board(
            &[ABRA, RIOLU],
            &[AIR_BALLOON, GUARD_TOOL, scrapper],
            [HARIYAMA, HARIYAMA],
        );
        let s = with_on_active(&s, 0, &[GUARD_TOOL]);
        searched(&s, &in_play(RIOLU, Place::Active), None).odds
    };
    assert_eq!(at(TOOL_SCRAPPER), 1.0);
    assert_eq!(at(HARIYAMA), 0.0);
}

/// Hariyama in play, one in hand: certain with a Makuhita in play since last turn, and 0 at once
/// with one Benched this turn, though the deck could still be drawn from: the engine says it
/// can't evolve.
#[test]
fn a_pokemon_the_engine_wont_let_evolve_is_a_final_0() {
    let goal = in_play(HARIYAMA, Place::InPlay);
    let since = board(&[RIOLU, MAKUHITA], &[HILDA], [ABRA, ABRA]);
    assert_eq!(searched(&since, &goal, None).odds, 1.0);
    let now = board(&[RIOLU, ABRA], &[HILDA, MAKUHITA], [ABRA, ABRA]);
    let odds = searched(&now, &goal, None);
    assert_eq!((odds.odds, odds.whole), (0.0, true));
    assert!(odds.work.positions < 5, "{}", odds.work.positions);
}

/// Last-Ditch Catch finds a Supporter when Meowth ex is Benched from the hand. The goal wants
/// Meowth ex in play anyway, so the Supporter is one card more: with Hariyama it pays for Ultra
/// Ball, and Riolu is kept. At least 1 of the 7 Boss's Orders and of the 7 Solrock isn't prized.
#[test]
fn a_pokemon_wanted_in_play_pays_a_cost_with_what_it_finds() {
    let deck = contents(&[
        (ABRA, 4),
        (RIOLU, 1),
        (MEOWTH_EX, 1),
        (ULTRA_BALL, 1),
        (HARIYAMA, 7),
        (FIGHTING, 1),
        (BOSSS_ORDERS, 7),
        (SOLROCK, 7),
    ]);
    let hand = [ABRA, ABRA, ABRA, ABRA, ULTRA_BALL, MEOWTH_EX, RIOLU];
    let mut s = your_turn_1_going_second(deck, &hand, 3, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, FIGHTING);
    let abra = active(&s);
    attach(&mut s, FIGHTING, abra);
    let goal = Goal::And {
        parts: vec![
            in_play(MEOWTH_EX, Place::InPlay),
            in_hand(RIOLU, 1),
            in_hand(SOLROCK, 1),
        ],
    };
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
}

/// Fair Tackle {C}{C}{C} costs {C}{C} less while Lively Stadium is in play: with the Stadium
/// and one Energy in hand it is paid, certain. The attack's own text wants the Stadium.
#[test]
fn an_attacks_own_cost_text_wants_what_its_condition_asks() {
    let s = board(
        &[STADIUM_DISCOUNT_POKEMON],
        &[LIVELY_STADIUM, FIGHTING],
        [HARIYAMA, HARIYAMA],
    );
    let goal = super::can_attack::can_attack(STADIUM_DISCOUNT_POKEMON, "Fair Tackle");
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
    let hidden = Word::of_condition(&Condition::StadiumInPlay("Lively Stadium"));
    let hidden = searched(&s, &goal, Some(hidden));
    assert_eq!(hidden.odds, 0.0);
    // The goal asks whether the attack can be used, so its text could matter this turn.
    let named = hidden
        .not_supported
        .iter()
        .find(|n| n.card == STADIUM_DISCOUNT_POKEMON);
    let named = named.map(|n| (n.part.as_deref(), n.this_turn));
    assert_eq!(named, Some((Some("Fair Tackle"), true)));
    // The Ability not supported, the attack's text still counts.
    let draw = searched(&s, &goal, Some(Word::of(&crate::cards::dsl::draw(1))));
    assert_eq!(draw.odds, 1.0);
}

/// Full Tackle {C}{C}{C} with one Energy in hand: an Item makes it {C}{C} less for the turn, so
/// it is paid, certain.
#[test]
fn an_attacks_cost_made_less_for_the_turn_counts() {
    let s = board(
        &[DISCOUNT_POKEMON],
        &[ATTACK_DISCOUNT_ITEM, FIGHTING],
        [HARIYAMA, HARIYAMA],
    );
    let goal = super::can_attack::can_attack(DISCOUNT_POKEMON, "Full Tackle");
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
}

/// Surfing Beach is one of the 19 cards not seen (13 in the deck, 6 prizes); the Draw 2 Pokémon draws 2
/// and it is played: 2/19. In hand it is certain.
#[test]
fn a_stadium_the_goal_wants_in_play_is_played() {
    const DRAW_2: &str = crate::cards::testing::DRAW_2_POKEMON;
    let goal = in_play(SURFING_BEACH, Place::InPlay);
    let s = board(&[RIOLU, DRAW_2], &[SURFING_BEACH], [HARIYAMA, HARIYAMA]);
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
    let deck = contents(&[(RIOLU, 1), (DRAW_2, 1), (SURFING_BEACH, 1), (HARIYAMA, 25)]);
    let hand = [RIOLU, DRAW_2, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    // The prizes aren't known: 1 of the 19 unseen, 2 of them drawn.
    let odds = searched(&s, &goal, None).odds;
    assert!((odds - 2.0 / 19.0).abs() < 1e-9, "{odds}");
}

/// Dudunsparce is Active with Makuhita alone on the Bench. Run Away Draw draws 3 and shuffles
/// itself in, so Makuhita is Active with nothing to switch with: a Basic Pokémon drawn could be
/// Benched for that, and isn't alike with a card that can't (`searched` checks it). Fighting
/// Energy in hand, Corkscrew Punch {F}: certain.
#[test]
fn a_bench_that_may_run_out_wants_any_pokemon_to_switch_with() {
    const DUNSPARCE: &str = "JTG-120";
    const DUDUNSPARCE: &str = "PRE-80";
    let deck = contents(&[
        (DUNSPARCE, 1),
        (MAKUHITA, 1),
        (DUDUNSPARCE, 1),
        (FIGHTING, 1),
        (SOLROCK, 3),
        (HARIYAMA, 13),
    ]);
    let hand = [
        DUNSPARCE,
        MAKUHITA,
        DUDUNSPARCE,
        FIGHTING,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    let s = crate::cards::testing::with_on_active(&s, 0, &[DUDUNSPARCE]);
    let goal = super::can_attack::can_attack(MAKUHITA, "Corkscrew Punch");
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
}
