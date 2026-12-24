//! Cards leaving play by an effect (`leaves_play`, #277): an Ability or a Trainer that takes cards
//! out of play, on small boards, for more than one goal. The seam is the forward search's odds,
//! against odds worked out by hand from the card text and against the plain reference
//! (`every_word.rs`), which reads no description.

use super::can_attack::can_attack;
use super::described::{in_play, searched};
use super::every_word::{Board, Case, InPlayNow, MOST, Stuck, assert_right, run};
use super::inert::SOLROCK;
use super::*;
use crate::cards::testing::{
    FILLER_STAGE_2, HEAVY_STADIUM, ITEM_RECOVERY_POKEMON, PLAIN_STADIUM, TERA_POKEMON,
};
use crate::solver::Place;

const DUNSPARCE: &str = "JTG-120";
const DUDUNSPARCE: &str = "PRE-80";
const CYCLONE: &str = "PRE-128"; // 1 of your Pokémon and all attached cards into your hand
const CHIEN_PAO: &str = "SSP-56"; // Benched from the hand: may discard a Stadium in play
const BLOWTORCH: &str = "PFL-86"; // discard a Fire Energy: a Tool, a Special Energy or a Stadium goes
const BLOWER: &str = "SSP-182";
const HAMMER: &str = "TWM-148"; // a Special Energy of the opponent's goes
const MIST: &str = "TEF-161"; // Special Energy
const NIGHTTIME_MINE: &str = "ASC-197"; // Stadium: a Tera Pokémon's attacks cost {C} more
const WATCHTOWER: &str = "ASC-210"; // Stadium: Colorless Pokémon have no Abilities
const BLAZIKEN_EX: [&str; 3] = ["DRI-40", "JTG-23", "JTG-24"]; // attaches a Basic Energy, discard pile to 1 Pokémon
const FIRE: &str = "MEE-2";
const PSYCHIC: &str = "MEE-5";
const WONDROUS_PATCH: &str = "PFL-94"; // Basic Psychic Energy, discard pile to a Benched Psychic Pokémon
const POFFIN: &str = "ASC-184"; // up to 2 Basics with 70 HP or less, deck to the Bench
const LIGHTNING: &str = "MEE-4";
const ABRA: &str = "MEG-54"; // Basic, Retreat Cost 1
const MEOWTH_EX: &str = "POR-62"; // Benched from the hand: may search for a Supporter
const BOSS: &str = "ASC-183";
const GENESECT: &str = "SFA-40"; // with a Tool, the opponent can't play ACE SPECs
const PRECIOUS_TROLLEY: &str = "SSP-185"; // ACE SPEC: Basics from the deck to the Bench
const WATTREL: &str = "ASC-71";
const KILOWATTREL: &str = "ASC-72"; // discard a Basic Lightning Energy from it: draw until 6

fn pokemon(stack: &[&'static str], attached: &[&'static str]) -> InPlayNow {
    InPlayNow {
        stack: stack.to_vec(),
        attached: attached.to_vec(),
    }
}

/// Solrock and 7 cards that can't help in the deck.
fn board(pokemon: Vec<InPlayNow>, hand: &[&'static str]) -> Board {
    Board {
        pokemon,
        hand: hand.to_vec(),
        deck: [&[SOLROCK][..], &[FILLER_STAGE_2; 7]].concat(),
        ..Board::default()
    }
}

fn active(print: &str) -> Goal {
    in_play(print, Place::Active)
}

fn attached(print: &str) -> Goal {
    Goal::EnergyAttached {
        pokemon: Some(name(print)),
        energy: Vec::new(),
        at_least: 1,
    }
}

/// Each goal has the odds given, and the plain reference's.
fn has(board: Board, goals: &[(Goal, f64)]) {
    let s = board.build();
    for (goal, odds) in goals {
        let found = searched(&s, goal, None);
        assert!(
            (found.odds - odds).abs() < 1e-9,
            "{goal:?}: {} not {odds}",
            found.odds
        );
    }
    let case = Case {
        cards: Vec::new(),
        stuck: Stuck::No,
        moved: None,
        board,
        goals: goals.iter().map(|(goal, _)| goal.clone()).collect(),
    };
    assert_right(&run(&[case], 1, false, MOST));
}

/// Dudunsparce alone in play draws 3 of the 8 cards and leaves: only with Riolu Benched first is
/// the game not lost.
#[test]
fn an_ability_that_takes_your_last_pokemon_out_of_play_wants_another_benched_first() {
    let alone = || vec![pokemon(&[DUNSPARCE, DUDUNSPARCE], &[])];
    has(
        board(alone(), &[RIOLU]),
        &[(in_hand(SOLROCK, 1), 3.0 / 8.0), (active(RIOLU), 1.0)],
    );
    has(board(alone(), &[]), &[(in_hand(SOLROCK, 1), 0.0)]);
}

/// Scoop Up Cyclone puts Hariyama alone in play into the hand, once Riolu is on the Bench.
#[test]
fn an_item_that_takes_your_last_pokemon_out_of_play_wants_another_benched_first() {
    let alone = || vec![pokemon(&[MAKUHITA, HARIYAMA], &[FIGHTING])];
    has(
        board(alone(), &[CYCLONE, RIOLU]),
        &[
            (in_hand(HARIYAMA, 1), 1.0),
            (in_hand(FIGHTING, 1), 1.0),
            (active(RIOLU), 1.0),
            (attached(RIOLU), 1.0),
        ],
    );
    has(
        board(alone(), &[CYCLONE]),
        &[(in_hand(HARIYAMA, 1), 0.0), (in_hand(FIGHTING, 1), 0.0)],
    );
}

/// The Active leaves for another, the Energy comes back to be attached, and Meowth ex can be
/// played again.
#[test]
fn a_pokemon_back_in_the_hand_frees_its_spot_its_cards_and_its_ability() {
    has(
        board(
            vec![pokemon(&[MAKUHITA], &[]), pokemon(&[RIOLU], &[])],
            &[CYCLONE],
        ),
        &[(active(RIOLU), 1.0), (in_hand(MAKUHITA, 1), 1.0)],
    );
    has(
        board(
            vec![pokemon(&[RIOLU], &[]), pokemon(&[MAKUHITA], &[FIGHTING])],
            &[CYCLONE],
        ),
        &[(attached(RIOLU), 1.0), (in_hand(FIGHTING, 1), 1.0)],
    );
    let mut with_boss = board(
        vec![pokemon(&[RIOLU], &[]), pokemon(&[MEOWTH_EX], &[])],
        &[CYCLONE],
    );
    with_boss.deck.push(BOSS);
    has(
        with_boss,
        &[(in_hand(BOSS, 1), 1.0), (in_hand(MEOWTH_EX, 1), 1.0)],
    );
}

/// The Stadium makes Abra's Retreat Cost 1 more than the one Energy pays: an Ability, an Item with a
/// cost or an ACE SPEC takes it away.
#[test]
fn a_stadium_in_the_way_leaves_by_an_ability_or_an_item() {
    for hand in [
        &[CHIEN_PAO, FIGHTING][..],
        &[BLOWTORCH, FIRE, FIGHTING],
        &[BLOWER, FIGHTING],
    ] {
        let mut heavy = board(vec![pokemon(&[ABRA], &[]), pokemon(&[RIOLU], &[])], hand);
        heavy.stadium = Some(HEAVY_STADIUM);
        has(heavy, &[(active(RIOLU), 1.0), (attached(RIOLU), 1.0)]);
    }
    // The one Energy is the Item's cost.
    let mut heavy = board(
        vec![pokemon(&[ABRA], &[]), pokemon(&[RIOLU], &[])],
        &[BLOWTORCH, FIRE],
    );
    heavy.stadium = Some(HEAVY_STADIUM);
    has(heavy, &[(active(RIOLU), 0.0), (attached(RIOLU), 1.0)]);
}

/// What takes the Stadium away, each with the cards its own text needs.
const CLEARS: [&[&str]; 3] = [&[CHIEN_PAO], &[BLOWTORCH, FIRE], &[BLOWER]];

/// The Tera Pokémon's {C}{C} attack costs 1 more with the Stadium in play, and one Energy is attached a
/// turn. With another Stadium in play nothing is in the way.
#[test]
fn a_stadium_that_raises_an_attacks_cost_leaves() {
    let attack = &cards().of_print(TERA_POKEMON).unwrap().attacks[0].name;
    let with = |stadium, hand: Vec<&'static str>| Board {
        stadium: Some(stadium),
        ..board(vec![pokemon(&[TERA_POKEMON], &[FIGHTING])], &hand)
    };
    let goal = || can_attack(TERA_POKEMON, attack);
    has(with(NIGHTTIME_MINE, vec![FIGHTING]), &[(goal(), 0.0)]);
    has(with(PLAIN_STADIUM, vec![FIGHTING]), &[(goal(), 1.0)]);
    for clears in CLEARS {
        let hand = [clears, &[FIGHTING]].concat();
        has(with(NIGHTTIME_MINE, hand), &[(goal(), 1.0)]);
    }
}

/// Dudunsparce has no Ability with the Stadium in play. Without it, it draws 3 of the 8 cards.
#[test]
fn a_stadium_that_takes_an_ability_away_leaves() {
    let with = |hand: &[&'static str]| Board {
        stadium: Some(WATCHTOWER),
        ..board(
            vec![pokemon(&[RIOLU], &[]), pokemon(&[DUNSPARCE, DUDUNSPARCE], &[])],
            hand,
        )
    };
    has(with(&[]), &[(in_hand(SOLROCK, 1), 0.0)]);
    for clears in CLEARS {
        has(with(clears), &[(in_hand(SOLROCK, 1), 3.0 / 8.0)]);
    }
    // Meowth ex has none either, once it is on the Bench.
    let mut meowth = with(&[MEOWTH_EX]);
    meowth.deck.push(BOSS);
    has(meowth, &[(in_hand(BOSS, 1), 0.0)]);
    let mut meowth = with(&[CHIEN_PAO, MEOWTH_EX]);
    meowth.deck.push(BOSS);
    has(meowth, &[(in_hand(BOSS, 1), 1.0)]);
}

/// Nothing is in the way: Blowtorch's cost puts the second Energy where Blaziken ex attaches it from.
/// With nothing for its effect to discard it can't be played, so the cost isn't paid.
#[test]
fn a_play_that_only_helps_by_its_cost() {
    let with = |stadium, on_theirs: Vec<&'static str>| Board {
        stadium,
        on_theirs,
        ..board(vec![pokemon(&BLAZIKEN_EX, &[])], &[BLOWTORCH, FIRE, FIRE])
    };
    let two = || Goal::EnergyAttached {
        pokemon: Some(name(BLAZIKEN_EX[2])),
        energy: Vec::new(),
        at_least: 2,
    };
    has(with(Some(PLAIN_STADIUM), vec![]), &[(two(), 1.0)]);
    has(with(None, vec![MIST]), &[(two(), 1.0)]);
    has(with(None, vec![]), &[(two(), 0.0)]);
}

/// What the Hammer discards isn't in the way of anything. Out of the hand it lets Kilowattrel draw one
/// more: 5 of the 8 cards with only the turn's draw in hand, not 4.
#[test]
fn a_play_that_only_helps_by_leaving_the_hand() {
    let with = |on_theirs: Vec<&'static str>| Board {
        on_theirs,
        ..board(
            vec![
                pokemon(&[RIOLU], &[]),
                pokemon(&[WATTREL, KILOWATTREL], &[LIGHTNING]),
            ],
            &[HAMMER],
        )
    };
    has(with(vec![MIST]), &[(in_hand(SOLROCK, 1), 5.0 / 8.0)]);
    has(with(vec![]), &[(in_hand(SOLROCK, 1), 4.0 / 8.0)]);
}

/// The opponent's Genesect has a Tool, so no ACE SPEC can be played until it is discarded.
#[test]
fn an_opponents_tool_in_the_way_leaves() {
    let with = |hand: &[&'static str]| {
        let mut b = board(vec![pokemon(&[RIOLU], &[])], hand);
        b.theirs = Some(GENESECT);
        b
    };
    let solrock = || in_play(SOLROCK, Place::InPlay);
    has(with(&[PRECIOUS_TROLLEY]), &[(solrock(), 0.0)]);
    has(
        with(&[PRECIOUS_TROLLEY, BLOWTORCH, FIRE]),
        &[(solrock(), 1.0), (in_hand(SOLROCK, 1), 0.0)],
    );
}

/// The Energy attached this turn pays for the Ability, which draws until 6 cards are in hand: 5 of the
/// 8 with the turn's draw in hand.
#[test]
fn an_energy_leaving_as_a_cost_is_attached_first() {
    let with = |hand: &[&'static str], on: &[&'static str]| {
        board(
            vec![pokemon(&[RIOLU], &[]), pokemon(&[WATTREL, KILOWATTREL], on)],
            hand,
        )
    };
    has(
        with(&[LIGHTNING], &[]),
        &[(in_hand(SOLROCK, 1), 5.0 / 8.0), (attached(KILOWATTREL), 1.0)],
    );
    has(with(&[FIGHTING], &[]), &[(in_hand(SOLROCK, 1), 0.0)]);
    has(with(&[], &[LIGHTNING]), &[(in_hand(SOLROCK, 1), 5.0 / 8.0)]);
}

/// What discards one of the opponent's Tools, whatever else it may take, as the line rules read it.
#[test]
fn the_line_rules_read_every_effect_that_discards_an_opponents_tool() {
    use crate::cards::dsl::*;
    use crate::solver::facts::discards_tools;
    let of = |filter, whose, to| leaves_play(attached(filter, 1, every(pokemon_in_play(whose))), to);
    assert!(discards_tools(&of(pokemon_tool(), Opponents, Discard)));
    assert!(discards_tools(&of(
        pokemon_tool().or(special_energy()),
        Opponents,
        Discard
    )));
    assert!(discards_tools(&of(
        special_energy().or(pokemon_tool()),
        Opponents,
        Discard
    )));
    assert!(!discards_tools(&of(energy(), Opponents, Discard)));
    assert!(!discards_tools(&of(pokemon_tool(), Yours, Discard)));
    assert!(!discards_tools(&of(pokemon_tool(), Opponents, Hand)));
}

/// "a Pokémon Tool or a {R} Energy": the Tool stays among what may leave, and so does a Special
/// Energy that is {R} only where it is attached.
#[test]
fn either_half_of_an_or_may_leave() {
    use crate::cards::dsl::*;
    let cards = crate::cards::testing::cards();
    let passes = |filter: Filter, print: &str| {
        let effect = leaves_play(attached(filter, all(), this_pokemon()), Discard);
        let does = crate::solver::describe::describe(&effect);
        does.moves
            .iter()
            .any(|m| m.cards.passes(cards.of_print(print).unwrap()))
    };
    const PRISM: &str = "ASC-216"; // every type, but only on a Basic Pokémon
    const AIR_BALLOON: &str = "ASC-181";
    for either in [
        pokemon_tool().or(energy().of_type(Fire)),
        energy().of_type(Fire).or(pokemon_tool()),
    ] {
        assert!(passes(either.clone(), AIR_BALLOON), "{either:?}");
        assert!(passes(either.clone(), PRISM), "{either:?}");
    }
    assert!(passes(basic_energy().or(energy().of_type(Fire)), PRISM));
    assert!(!passes(basic_energy().of_type(Fire), PRISM));
}

/// A cost the engine couldn't judge would leave a card never playable: the card file says so at once.
#[test]
#[should_panic(expected = "can't tell whether this cost can be paid")]
fn a_cost_the_engine_cannot_judge_panics() {
    use crate::cards::dsl::*;
    let cost = leaves_play(attached(energy(), 1, every(pokemon_in_play(Yours))), Discard);
    let _ = provided(stadium_in_play("Lively Stadium")).only_if(cost);
}

/// A card put into play is in the hand once the Item takes the Pokémon it is with: the Energy that
/// Wondrous Patch attaches from the discard pile, and the Basic that Buddy-Buddy Poffin puts onto the
/// Bench from the deck. Two more Pokémon are in play, so none is wanted for its own sake. An Energy
/// that stays in play isn't in the hand.
#[test]
fn a_card_put_into_play_is_taken_on_to_the_hand() {
    let on_board = |hand: &[&'static str]| Board {
        discard: vec![PSYCHIC],
        ..board(
            vec![
                pokemon(&[RIOLU], &[]),
                pokemon(&[ABRA], &[]),
                pokemon(&[RIOLU], &[]),
            ],
            hand,
        )
    };
    has(
        on_board(&[WONDROUS_PATCH, CYCLONE]),
        &[(in_hand(PSYCHIC, 1), 1.0), (attached(ABRA), 1.0)],
    );
    has(on_board(&[WONDROUS_PATCH]), &[(in_hand(PSYCHIC, 1), 0.0)]);
    let mut poffin = on_board(&[POFFIN, CYCLONE]);
    poffin.deck[0] = DUNSPARCE;
    has(poffin, &[(in_hand(DUNSPARCE, 1), 1.0)]);
}

/// The Item takes the Pokémon back to the hand and the Pokémon's Ability takes the Item back, over
/// and over: nothing new comes of it, and the search ends.
#[test]
fn a_loop_of_plays_that_changes_nothing_ends() {
    let looping = board(
        vec![pokemon(&[RIOLU], &[]), pokemon(&[ITEM_RECOVERY_POKEMON], &[])],
        &[CYCLONE],
    );
    has(
        looping,
        &[
            (in_hand(SOLROCK, 1), 0.0),
            (in_hand(ITEM_RECOVERY_POKEMON, 1), 1.0),
        ],
    );
}
