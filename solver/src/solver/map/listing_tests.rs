//! Draw groups listed lazily (#187, ADR 0011, "A draw's groups are listed when the ranking
//! reaches its chance step"): a chance step's groups come likeliest first, one at a time
//! (#189), the ones not listed yet counted together. At every listing the listed
//! groups' chances plus the unlisted chance make 1, and once all are listed they are the
//! groups the map listed before #187 (`chance::listed_whole`: from the engine's every hand when
//! the deck is weighed), each with its chance.
//!
//! The cards, from their text: Lillie's Determination: "Shuffle your hand into your deck.
//! Then, draw 6 cards. If you have exactly 6 Prize cards remaining, draw 8 cards instead.";
//! Judge: "Each player shuffles their hand into their deck and draws 4 cards."; Enriching
//! Energy: "As long as this card is attached to a Pokémon, it provides {C} Energy. When you
//! attach this card from your hand to 1 of your Pokémon, draw 4 cards."; Riolu (PRE-50), Quick
//! Attack: "Flip a coin. If heads, this attack does 20 more damage."
//!
//! A deck the player knows nothing of the order of: every set equally likely. A deck partly
//! known: cards seen going back into it before the first look at the deck can't be prizes, so
//! the splits of the prizes are weighed (`Chance::prize_weights`).

use crate::cards::testing::*;
use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Session};
use crate::game::action::Coin;
use crate::game::record::Contents;
use crate::game::{Player, Print};
use crate::solver::tests::keys::import_log;
use crate::solver::{CardGroup, Goal, Horizon, Opened, Place, SpeedUps, open};

use super::chance::{self, Groups};
use super::graph::{At, Group, Map, Piece};

const LILLIES_DETERMINATION: &str = "MEG-119";
const JUDGE: &str = "POR-76";
const ENRICHING_ENERGY: &str = "SSP-191";
const MAKUHITA: &str = "MEG-72";
const RIOLU: &str = "MEG-76";
const HARIYAMA: &str = "MEG-73";
const LUNATONE: &str = "MEG-74";
const SOLROCK: &str = "MEG-75";
const FIGHTING: &str = "MEE-14";
const SWITCH: &str = "MEG-130";
const ULTRA_BALL: &str = "MEG-131";
const POKE_PAD: &str = "POR-81";
const AIR_BALLOON: &str = "ASC-181";
const FIGHTING_GONG: &str = "MEG-116";
const BOSSS_ORDERS: &str = "MEG-114";
const PREMIUM_POWER_PRO: &str = "MEG-124";

/// Lists `groups` one at a time: none likelier than the one before, the listed chance plus
/// the unlisted chance 1 after each. All the groups listed.
fn one_at_a_time(mut groups: Groups) -> Vec<(Outcome, f64)> {
    let mut all: Vec<(Outcome, f64)> = Vec::new();
    let mut listed = 0.0;
    loop {
        if let Some((outcome, p)) = groups.next() {
            if let Some((_, last)) = all.last() {
                assert!(p <= last * (1.0 + 1e-12), "{p} listed after {last}");
            }
            listed += p;
            all.push((outcome, p));
        }
        assert!(
            (listed + groups.unlisted() - 1.0).abs() < 1e-9,
            "listed {listed} + unlisted {} after {} groups",
            groups.unlisted(),
            all.len()
        );
        if groups.exhausted() {
            assert_eq!(groups.unlisted(), 0.0);
            return all;
        }
    }
}

/// The groups listed lazily are those listed whole, each outcome with its chance.
fn same_groups(lazy: &[(Outcome, f64)], whole: &[(Outcome, f64)]) {
    assert_eq!(lazy.len(), whole.len(), "how many groups");
    let key = |o: &Outcome| format!("{o:?}");
    let mut lazy: Vec<(String, f64)> = lazy.iter().map(|(o, p)| (key(o), *p)).collect();
    let mut whole: Vec<(String, f64)> = whole.iter().map(|(o, p)| (key(o), *p)).collect();
    lazy.sort_by(|a, b| a.0.cmp(&b.0));
    whole.sort_by(|a, b| a.0.cmp(&b.0));
    for (l, w) in lazy.iter().zip(&whole) {
        assert_eq!(l.0, w.0);
        assert!(
            (l.1 - w.1).abs() <= 1e-9 * w.1.max(l.1),
            "{}: {} lazily, {} whole",
            l.0,
            l.1,
            w.1
        );
    }
}

/// Each print a class of its own: the most groups a pool can have.
fn by_print(chance: &Chance) -> Vec<Vec<(Print, u32)>> {
    chance.pool.iter().map(|e| vec![e.clone()]).collect()
}

fn count(chance: &Chance) -> u32 {
    match chance.kind {
        ChanceKind::Cards { count, .. } | ChanceKind::Prizes { count, .. } => count,
        _ => panic!("not a draw: {chance:?}"),
    }
}

/// The checks on one chance step: by the map's classes (the lookup's keys) and by print.
fn check(map: &Map, s: &Session, chance: &Chance, player: Player) -> usize {
    let lazy = one_at_a_time(chance::groups(map, s, chance, player).unwrap());
    same_groups(&lazy, &chance::listed_whole(map, s, chance, player).unwrap());
    let classes = by_print(chance);
    let lazy_by_print = one_at_a_time(chance::groups_of(chance, classes.clone(), count(chance)));
    same_groups(
        &lazy_by_print,
        &chance::listed_whole_of(chance, &classes, count(chance)),
    );
    lazy_by_print.len()
}

fn active(name: &str) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name.into()],
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::Active,
    }
}

fn map_for(s: &Session, player: Player, name: &str) -> Map {
    let goal = Piece::Pokemon {
        cards: Group::of(&CardGroup {
            names: vec![name.into()],
            prints: Vec::new(),
        }),
        at: At::Active,
    };
    Map::build(s.card_data(), &super::decklist(s, player), goal)
}

/// `print` from the hand played (an Energy attached to the Active) at `node` of `game`, as the
/// player knew it there: the session paused at the chance step and the chance.
fn real_chance(game: &str, node: usize, print: &str) -> (Session<'static>, Chance, Player) {
    let cards = cards();
    let record = import_log(cards, game);
    let goal: &'static Goal = Box::leak(Box::new(active("Riolu")));
    let Ok(Opened::Search(_, s)) = open(
        cards,
        &record,
        Some(node),
        goal,
        Horizon::ThisTurn,
        None,
        SpeedUps::ALL,
        u64::MAX,
    ) else {
        panic!("{game} node {node} opens at a turn");
    };
    let player = s.state().turn_player().unwrap();
    let card = s.state().players[player as usize]
        .hand
        .iter()
        .copied()
        .find(|&id| s.state().print_of(id).is_some_and(|p| p == print))
        .unwrap_or_else(|| panic!("{print} in the hand at node {node}"));
    let mut s = s.clone();
    let played = s.submit(Command::PlayCard { card }).or_else(|_| {
        let onto = s.state().players[player as usize].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy { card, onto })
    });
    played.unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{print} draws: {:?}", s.pause());
    };
    (s, chance, player)
}

#[test]
fn lillies_determination_drawing_8_from_a_partly_known_deck_in_a_real_game() {
    // The Mega Lucario ex game, node 25 (the trial's first node, #154): Lillie's Determination
    // with 6 prizes left draws 8; the hand shuffled in can't be prized, so the deck is weighed.
    let (s, chance, player) = real_chance("mlucario-ceruledge", 25, LILLIES_DETERMINATION);
    assert_eq!(count(&chance), 8);
    assert!(chance.prize_weights().is_some());
    let map = map_for(&s, player, "Lunatone");
    // Timed by hand (`--nocapture`): the first group, all of them lazily, and the listing
    // before #187.
    let started = std::time::Instant::now();
    let mut groups = chance::groups(&map, &s, &chance, player).unwrap();
    groups.next();
    let first = started.elapsed();
    while groups.next().is_some() {}
    let lazy = started.elapsed();
    let started = std::time::Instant::now();
    chance::listed_whole(&map, &s, &chance, player).unwrap();
    println!(
        "Lillie's Determination at node 25: first group {first:?}, all lazily {lazy:?}, whole before #187 {:?}",
        started.elapsed()
    );
    let groups = check(&map, &s, &chance, player);
    assert!(groups > 1000, "{groups} groups by print");
}

#[test]
fn lillies_determination_and_judge_from_a_deck_known_after_a_search_in_a_real_game() {
    // Later in the game the player has looked at their deck: its contents are known, the order
    // not, so every set is equally likely.
    for (node, print, n) in [(46, LILLIES_DETERMINATION, 8), (66, JUDGE, 4)] {
        let (s, chance, player) = real_chance("mlucario-ceruledge", node, print);
        assert_eq!(count(&chance), n);
        assert!(chance.prize_weights().is_none());
        let map = map_for(&s, player, "Lunatone");
        check(&map, &s, &chance, player);
    }
}

#[test]
fn enriching_energy_drawing_4_in_a_real_game() {
    // An Alakazam game, node 15: Enriching Energy attached draws 4 before the first look at
    // the deck, nothing of it seen going back: the unknown cards are the deck and the prizes,
    // every set equally likely. By print only: the Alakazam decklists' maps are slow to build.
    let (_, chance, _) = real_chance("alakazam-mirror", 15, ENRICHING_ENERGY);
    assert_eq!(count(&chance), 4);
    assert!(chance.prize_weights().is_none());
    let classes = by_print(&chance);
    let lazy = one_at_a_time(chance::groups_of(&chance, classes.clone(), 4));
    same_groups(&lazy, &chance::listed_whole_of(&chance, &classes, 4));
}

/// The Mega Lucario ex decklist, going second at your first turn: Makuhita Active, Riolu
/// Benched; Lillie's Determination, Judge, Enriching Energy, Switch and Ultra Ball in the hand;
/// the prizes face down.
fn your_first_turn() -> Session<'static> {
    let deck: Contents = [
        (MAKUHITA, 2),
        (RIOLU, 3),
        (HARIYAMA, 2),
        (LUNATONE, 2),
        (SOLROCK, 3),
        (LILLIES_DETERMINATION, 4),
        (JUDGE, 2),
        (ENRICHING_ENERGY, 1),
        (SWITCH, 1),
        (ULTRA_BALL, 4),
        (POKE_PAD, 4),
        (AIR_BALLOON, 2),
        (FIGHTING_GONG, 4),
        (BOSSS_ORDERS, 2),
        (PREMIUM_POWER_PRO, 4),
        (FIGHTING, 20),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let hand = [
        MAKUHITA,
        RIOLU,
        LILLIES_DETERMINATION,
        JUDGE,
        ENRICHING_ENERGY,
        SWITCH,
        ULTRA_BALL,
    ];
    let s = your_turn_1_going_second(deck, &hand, 1, &[FIGHTING; 6], FIGHTING);
    as_you_saw_it(&s, 0)
}

fn play(s: &Session<'static>, print: &str) -> (Session<'static>, Chance) {
    let mut s = s.clone();
    let card = in_hand(&s, print)[0];
    let played = s.submit(Command::PlayCard { card }).or_else(|_| {
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy { card, onto })
    });
    played.unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{print} draws: {:?}", s.pause());
    };
    (s, chance)
}

#[test]
fn the_three_draws_with_nothing_known_and_partly_known() {
    let s = your_first_turn();
    let check_board = |s: &Session<'static>, chance: &Chance| {
        let map = map_for(s, 0, "Riolu");
        check(&map, s, chance, 0);
    };
    // Enriching Energy attached: nothing seen went back, every set of the unknown cards
    // equally likely.
    let (at, chance) = play(&s, ENRICHING_ENERGY);
    assert_eq!(count(&chance), 4);
    assert!(chance.prize_weights().is_none());
    check_board(&at, &chance);
    // Lillie's Determination (6 prizes left: 8) and Judge (4) shuffle the hand in: weighed.
    for (print, n) in [(LILLIES_DETERMINATION, 8), (JUDGE, 4)] {
        let (at, chance) = play(&s, print);
        assert_eq!(count(&chance), n);
        assert!(chance.prize_weights().is_some(), "{print}");
        check_board(&at, &chance);
    }
    // Enriching Energy drawn by Lillie's Determination, then attached: a draw of 4 from the
    // weighed deck.
    let (mut at, _) = play(&s, LILLIES_DETERMINATION);
    let drawn: Vec<Print> = [
        ENRICHING_ENERGY,
        RIOLU,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        POKE_PAD,
        SWITCH,
        JUDGE,
    ]
    .map(String::from)
    .to_vec();
    at.call(Outcome::Cards(drawn)).unwrap();
    let (at, chance) = play(&at, ENRICHING_ENERGY);
    assert_eq!(count(&chance), 4);
    assert!(chance.prize_weights().is_some());
    check_board(&at, &chance);
}

#[test]
fn a_coin_flip_is_listed_too() {
    // Riolu (PRE-50) uses Quick Attack: its flip is a chance step of two groups, heads and
    // tails, each 1/2, listed like any other.
    const QUICK_RIOLU: &str = "PRE-50";
    let s = facing_going_second(&[QUICK_RIOLU, FIGHTING], 0, &[MAKUHITA], 0);
    let mut s = with_on_active(&s, 0, &[FIGHTING]);
    s.submit(Command::Attack { attack: 0 }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("a flip: {:?}", s.pause());
    };
    assert_eq!(chance.kind, ChanceKind::CoinFlip);
    let map = map_for(&s, 0, "Riolu");
    let mut groups = chance::groups(&map, &s, &chance, 0).unwrap();
    assert!(!groups.exhausted());
    assert_eq!(groups.unlisted(), 1.0);
    let lazy = one_at_a_time(chance::groups(&map, &s, &chance, 0).unwrap());
    assert_eq!(
        lazy,
        [
            (Outcome::Coin(Coin::Heads), 0.5),
            (Outcome::Coin(Coin::Tails), 0.5)
        ]
    );
    assert_eq!(lazy, chance::listed_whole(&map, &s, &chance, 0).unwrap());
    // One at a time: the other unlisted, worth its 1/2.
    assert!(groups.next().is_some());
    assert_eq!(groups.unlisted(), 0.5);
}

/// Each group by its count of each of `classes`, its chance summed (two outcomes with the same
/// counts are one group), sorted.
fn by_counts(groups: &[(Outcome, f64)], classes: &[Vec<(Print, u32)>]) -> Vec<(Vec<u32>, f64)> {
    let mut out: std::collections::BTreeMap<Vec<u32>, f64> = std::collections::BTreeMap::new();
    for (outcome, p) in groups {
        let Outcome::Cards(prints) = outcome else {
            panic!("a draw's outcomes are cards");
        };
        let mut counts = vec![0; classes.len()];
        for print in prints {
            let c = classes
                .iter()
                .position(|c| c.iter().any(|(q, _)| q == print))
                .expect("a pool print has a class");
            counts[c] += 1;
        }
        *out.entry(counts).or_default() += p;
    }
    out.into_iter().collect()
}

#[test]
fn a_prizes_chance_split_all_the_way_gives_the_lookups_groups_in_a_real_game() {
    // The Mega Lucario ex game, node 23 (ADR 0012): Fighting Gong is the first look at the
    // deck. Its `Prizes` chance starts with Riolu kept apart (the class "Riolu is Active"'s
    // ceiling reads), every other card counted together: a group per count of Riolu prized.
    // Each group split by every lookup class lists the lookup's groups within it, each with
    // its chance given the group's; together they are the lookup's groups, each with its
    // chance.
    let (s, chance, player) = real_chance("mlucario-ceruledge", 23, FIGHTING_GONG);
    assert!(matches!(chance.kind, ChanceKind::Prizes { .. }));
    let map = map_for(&s, player, "Riolu");
    let groups = split_all_the_way(&map, &s, &chance, player, RIOLU);
    let riolu_prized = chance
        .pool
        .iter()
        .find(|(p, _)| p == RIOLU)
        .map_or(0, |(_, n)| *n)
        + 1;
    assert_eq!(groups as u32, riolu_prized.min(count(&chance) + 1));
}

#[test]
fn a_draw_split_all_the_way_gives_the_lookups_groups_in_a_real_game() {
    // ADR 0012 for draws (#192): Lillie's Determination drawing 8 at node 25 (the deck weighed:
    // the hand shuffled in can't be prized) and at node 46 (the deck's contents known), and
    // Judge drawing 4 at node 66, each keyed first by the class the goal's ceiling reads
    // ("Lunatone is Active": Lunatone; at node 66, where no Lunatone is left unseen, "Solrock
    // is Active": Solrock), every other card counted together: a group per count of it drawn.
    // Each group split by every lookup class lists the lookup's groups within it, each with
    // its chance given the group's; together they are the lookup's groups, each with its
    // chance.
    for (node, print, name, kept) in [
        (25, LILLIES_DETERMINATION, "Lunatone", LUNATONE),
        (46, LILLIES_DETERMINATION, "Lunatone", LUNATONE),
        (66, JUDGE, "Solrock", SOLROCK),
    ] {
        let (s, chance, player) = real_chance("mlucario-ceruledge", node, print);
        assert!(matches!(chance.kind, ChanceKind::Cards { .. }));
        let map = map_for(&s, player, name);
        let groups = split_all_the_way(&map, &s, &chance, player, kept);
        let copies = chance.pool.iter().find(|(p, _)| p == kept).map_or(0, |(_, n)| *n);
        assert!(copies > 0, "node {node}: {name} in the pool");
        assert_eq!(groups as u32, (copies + 1).min(count(&chance) + 1), "node {node}");
    }
}

/// The chance step's coarse groups keyed first by `kept` (as the class the goal's ceiling
/// reads), each split by every lookup class: the sub-groups of each sum to 1 given it, and
/// together, each with its chance times its group's, they are the lookup's groups. How many
/// coarse groups there were.
fn split_all_the_way(map: &Map, s: &Session, chance: &Chance, player: Player, kept: &str) -> usize {
    let kept: Vec<Vec<Print>> = vec![
        chance
            .pool
            .iter()
            .filter(|(p, _)| p == kept)
            .map(|(p, _)| p.clone())
            .collect(),
    ];
    let mut coarse = chance::coarse_groups(map, s, chance, player, &|_| kept.clone()).unwrap();
    let key = coarse.coarse.clone().unwrap();
    let mut coarse_listed = Vec::new();
    let mut split = Vec::new();
    while let Some((outcome, p, counts)) = coarse.next_counted() {
        coarse_listed.push((outcome, p));
        let finer = key.split_all();
        assert!(finer.fine());
        let mut within = 0.0;
        for (sub, q) in one_at_a_time(chance::split_groups(chance, &key, &counts, p, finer)) {
            within += q;
            split.push((sub, p * q));
        }
        assert!(
            (within - 1.0).abs() < 1e-9,
            "a group's sub-groups sum to {within}"
        );
    }
    let lookup = chance::listed_whole(map, s, chance, player).unwrap();
    let classes: Vec<Vec<(Print, u32)>> = key
        .lookup
        .iter()
        .map(|c| {
            chance
                .pool
                .iter()
                .filter(|(p, _)| c.contains(p))
                .cloned()
                .collect()
        })
        .collect();
    let (split, lookup) = (by_counts(&split, &classes), by_counts(&lookup, &classes));
    assert_eq!(split.len(), lookup.len(), "how many groups");
    for ((a, p), (b, q)) in split.iter().zip(&lookup) {
        assert_eq!(a, b);
        assert!(
            (p - q).abs() <= 1e-9 * p.max(*q),
            "{a:?}: {p} split, {q} by the lookup"
        );
    }
    coarse_listed.len()
}
