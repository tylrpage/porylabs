//! What a played command read (ticket M6c 33, `docs/engine.md`, "What a command read"): the
//! cards it names, the cards picked in its choices, and every card whose print its check or
//! its effect looked at. A choice's options are not reads; only its picks are.

use crate::cards::testing::*;
use crate::engine::{Command, Outcome, Pause, Pick, Session};
use crate::game::Id;
use crate::game::record::Contents;

const FIGHTING_GONG: &str = "MEG-116";
const ULTRA_BALL: &str = "MEG-131";
const LUNATONE: &str = "MEG-74";
const SOLROCK: &str = "MEG-75";
const RARE_CANDY: &str = "MEG-125";
const ABRA: &str = "MEG-54";
const KADABRA: &str = "MEG-55";
const ALAKAZAM: &str = "MEG-56";
const ALAKAZAM_TWM: &str = "TWM-82"; // Stage 2, evolves from Kadabra
const RIOLU: &str = "MEG-76";
const MAKUHITA: &str = "MEG-72";
const HARIYAMA: &str = "MEG-73";
const MEGA_LUCARIO_EX: &str = "MEG-77";
const KANGASKHAN: &str = "MEG-104";
const FIGHTING: &str = "MEE-14";
const PSYCHIC: &str = "MEE-5";

fn deck() -> Contents {
    vec![
        (RIOLU.into(), 4),
        (MAKUHITA.into(), 4),
        (HARIYAMA.into(), 4),
        (MEGA_LUCARIO_EX.into(), 2),
        (LUNATONE.into(), 2),
        (SOLROCK.into(), 2),
        (ABRA.into(), 2),
        (KADABRA.into(), 2),
        (ALAKAZAM_TWM.into(), 2),
        (FIGHTING_GONG.into(), 2),
        (ULTRA_BALL.into(), 2),
        (RARE_CANDY.into(), 2),
        (FIGHTING.into(), 16),
        (PSYCHIC.into(), 14),
    ]
}

const PRIZES: [&str; 6] = [PSYCHIC; 6];

fn sorted(mut ids: Vec<Id>) -> Vec<Id> {
    ids.sort_unstable();
    ids
}

fn hand(s: &Session) -> Vec<Id> {
    s.state().players[0].hand.clone()
}

fn active(s: &Session) -> Id {
    s.state().players[0].active.as_ref().unwrap().stack[0]
}

/// A search shows the whole deck (its options), but reads only the card it picks: Fighting
/// Gong (ASC-187), "Search your deck for a Basic Fighting Energy card or a Basic Fighting
/// Pokémon, reveal it, and put it into your hand."
#[test]
fn a_search_reads_only_the_card_it_picks() {
    let opening = [RIOLU, FIGHTING_GONG, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1(deck(), &opening, 0, &PRIZES, PSYCHIC);
    let gong = in_hand(&s, FIGHTING_GONG)[0];
    s.submit(Command::PlayCard { card: gong }).unwrap();
    let Pause::Choice(search) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert!(search.options.contains(&Pick::Print(RIOLU.into())));
    // Waiting for the pick: only the card played so far, none of the hand's other cards.
    assert_eq!(s.reads(), [gong]);

    s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    let riolu = in_hand(&s, RIOLU)[0];
    assert_eq!(s.reads(), [gong, riolu]);
}

/// "You can use this card only if you discard 2 other cards from your hand. Search your deck
/// for a Pokémon, reveal it, and put it into your hand." The discard choice lists every other
/// card; only the 2 discarded are read, then the Pokémon picked.
#[test]
fn ultra_ball_reads_its_two_discards_and_its_pick_not_the_cards_it_could_discard() {
    let opening = [
        MAKUHITA, HARIYAMA, RIOLU, FIGHTING, FIGHTING, ULTRA_BALL, HARIYAMA,
    ];
    let mut s = your_turn_1(deck(), &opening, 0, &PRIZES, FIGHTING);
    let ball = in_hand(&s, ULTRA_BALL)[0];
    let energy = in_hand(&s, FIGHTING);
    s.submit(Command::PlayCard { card: ball }).unwrap();
    let Pause::Choice(discard) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert!(discard.options.len() > 2);
    s.answer(&[Pick::Card(energy[0]), Pick::Card(energy[1])]).unwrap();
    s.answer(&[Pick::Print(MEGA_LUCARIO_EX.into())]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    let lucario = in_hand(&s, MEGA_LUCARIO_EX)[0];
    assert_eq!(s.reads(), [ball, energy[0], energy[1], lucario]);
}

/// With exactly 2 other cards the discard is still asked, its one allowed answer both: both
/// are read as picked.
#[test]
fn ultra_ball_with_exactly_two_other_cards_reads_both() {
    let opening = [MAKUHITA, MAKUHITA, MAKUHITA, RIOLU, RIOLU, ULTRA_BALL, HARIYAMA];
    let mut s = your_turn_1(deck(), &opening, 4, &PRIZES, FIGHTING);
    let ball = in_hand(&s, ULTRA_BALL)[0];
    let hariyama = in_hand(&s, HARIYAMA)[0];
    let energy = in_hand(&s, FIGHTING)[0];
    assert_eq!(hand(&s).len(), 3);
    s.submit(Command::PlayCard { card: ball }).unwrap();
    answer_only(&mut s);
    s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
    let riolu = *in_hand(&s, RIOLU).last().unwrap();
    assert_eq!(sorted(s.reads()), sorted(vec![ball, hariyama, energy, riolu]));
}

/// A test over the hand reads every card it tests: Lunatone's Lunar Cycle (ASC-105), "if you
/// have Solrock in play, you may discard a Basic Fighting Energy card from your hand in order
/// to use this Ability. Draw 3 cards." Whether the hand holds a Basic Fighting Energy depends
/// on each card in it; the condition reads the Pokémon in play it tests for Solrock. The 3
/// cards drawn are not read.
#[test]
fn a_test_over_the_hand_reads_every_card_it_tests() {
    let opening = [LUNATONE, SOLROCK, FIGHTING, FIGHTING, MAKUHITA, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1(deck(), &opening, 1, &PRIZES, PSYCHIC);
    let lunatone = active(&s);
    let solrock = s.state().players[0].bench[0].stack[0];
    let before = hand(&s);
    s.submit(Command::UseAbility { pokemon: lunatone }).unwrap();
    answer_only(&mut s); // The two Basic Fighting Energy are one option.
    s.call(Outcome::Cards(prints(&[RIOLU, PSYCHIC, FIGHTING])))
        .unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    // The check also tests the Pokémon in play for a restriction that removes Abilities (the
    // opponent's Active here: Flutter Mane's Midnight Fluttering works from there).
    let theirs = s.state().players[1].active.as_ref().unwrap().stack[0];
    let mut expected = vec![lunatone, solrock, theirs];
    expected.extend(&before);
    assert_eq!(sorted(s.reads()), sorted(expected));
}

/// A condition over the hand reads the cards it tested: Rare Candy (MEG-125), "If you have a
/// Stage 2 card in your hand that evolves from that Pokémon, put that card onto the Basic
/// Pokémon to evolve it". The check tests every card in the hand, then the Basic and the
/// Stage 2 are named.
#[test]
fn a_condition_over_the_hand_reads_the_cards_it_tested() {
    let opening = [
        ABRA,
        RARE_CANDY,
        ALAKAZAM_TWM,
        MAKUHITA,
        PSYCHIC,
        FIGHTING,
        KADABRA,
    ];
    let mut s = your_turn_1(deck(), &opening, 0, &PRIZES, FIGHTING);
    next_turn(&mut s, FIGHTING);
    let abra = active(&s);
    let candy = in_hand(&s, RARE_CANDY)[0];
    let before = hand(&s);
    s.submit(Command::PlayCard { card: candy }).unwrap();
    answer_only_choices(&mut s); // The one Basic, the one Stage 2.
    assert_eq!(s.pause(), &Pause::Commands(0));
    let mut expected = vec![abra];
    expected.extend(&before);
    assert_eq!(sorted(s.reads()), sorted(expected));
}

/// The turn's Energy attachment reads the Energy and the Pokémon, nothing else in the hand.
#[test]
fn the_energy_attachment_reads_the_energy_and_the_pokemon_only() {
    let opening = [MAKUHITA, FIGHTING, PSYCHIC, RIOLU, HARIYAMA, ULTRA_BALL, FIGHTING];
    let mut s = your_turn_1(deck(), &opening, 0, &PRIZES, PSYCHIC);
    let makuhita = active(&s);
    let energy = in_hand(&s, FIGHTING)[0];
    s.submit(Command::AttachEnergy {
        card: energy,
        onto: makuhita,
    })
    .unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    let reads = s.reads();
    assert!(reads.contains(&energy) && reads.contains(&makuhita), "{reads:?}");
    let hand_read: Vec<Id> = reads.iter().copied().filter(|id| hand(&s).contains(id)).collect();
    assert_eq!(hand_read, Vec::<Id>::new());
}

/// A count of every card, of no kind, looks at no print: Alakazam's Powerful Hand (MEG-56),
/// "Place 2 damage counters on your opponent's Active Pokémon for each card in your hand."
#[test]
fn a_count_of_no_kind_reads_no_card_it_counts() {
    let s = facing_going_second(&[ABRA, KADABRA, ALAKAZAM, PSYCHIC], 0, &[KANGASKHAN], 0);
    let mut s = with_on_active(&s, 0, &[KADABRA, ALAKAZAM, PSYCHIC]);
    let before = hand(&s);
    assert_eq!(before.len(), 4);
    attack(&mut s, 0);
    let reads = s.reads();
    assert!(before.iter().all(|id| !reads.contains(id)), "{reads:?}");
}

/// A rejected command reads nothing: the last command's reads stay.
#[test]
fn a_rejected_command_keeps_the_last_reads() {
    let opening = [MAKUHITA, FIGHTING, PSYCHIC, RIOLU, HARIYAMA, ULTRA_BALL, FIGHTING];
    let mut s = your_turn_1(deck(), &opening, 0, &PRIZES, PSYCHIC);
    let makuhita = active(&s);
    let energy = in_hand(&s, FIGHTING);
    s.submit(Command::AttachEnergy {
        card: energy[0],
        onto: makuhita,
    })
    .unwrap();
    let reads = s.reads();
    assert!(
        s.submit(Command::AttachEnergy {
            card: energy[1],
            onto: makuhita,
        })
        .is_err()
    );
    assert_eq!(s.reads(), reads);
}
