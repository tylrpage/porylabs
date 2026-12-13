//! Draw groups listed lazily and counted (#187, ADR 0011, "A draw's groups are listed when the
//! ranking reaches its chance step"): a big draw never stalls the answer. A chance step's
//! groups are listed when the ranking reaches it, likeliest first, one at a time (#189), each one
//! position; until then they count the goal's ceiling at the chance step's position.
//!
//! The cards, from their text: Lillie's Determination: "Shuffle your hand into your deck.
//! Then, draw 6 cards. If you have exactly 6 Prize cards remaining, draw 8 cards instead.";
//! Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon."; Air Balloon: "The
//! Retreat Cost of the Pokémon this card is attached to is {C}{C} less."; Ultra Ball: "You can
//! use this card only if you discard 2 other cards from your hand. Search your deck for a
//! Pokémon, reveal it, and put it into your hand. Then, shuffle your deck."; Makuhita (MEG-72),
//! Basic, Retreat Cost 2; Riolu (MEG-76), Basic. A player can retreat once a turn (rulebook).

use super::in_play_piece::in_play;
use super::line_rules::question;
use super::*;
use crate::cards::testing::as_you_saw_it;
use crate::engine::Session;
use crate::solver::map::{Limits, MapAnswer, Stop, WIDTH, map_answer_with};
use crate::solver::{Place, Question, Thinning};

const SWITCH: &str = "MEG-130";
const AIR_BALLOON: &str = "ASC-181";
const FIGHTING_GONG: &str = "MEG-116";
const PREMIUM_POWER_PRO: &str = "MEG-124";
const JUDGE: &str = "POR-76";
const SOLROCK: &str = "MEG-75";
const LUNATONE: &str = "MEG-74";

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

fn range(s: &Session, width: f64, max_positions: u64) -> MapAnswer {
    let goal = riolu_active();
    map_answer_with(
        &Question {
            thinning: Thinning::All,
            ..question(s.record(), &goal)
        },
        Limits {
            width,
            max_positions,
            group_ceilings: true,
        },
    )
    .unwrap()
}

/// Going second at your first turn, as you saw it (prizes face down): Makuhita Active with no
/// Energy, nothing Benched; Lillie's Determination and 5 Hariyama in the hand, a Hariyama
/// drawn. Riolu only in the deck, so the only way is Lillie's Determination drawing 8 (6
/// prizes left), from a deck weighed by the hand shuffled into it.
fn lillies_board(list: &[(&'static str, u32)]) -> Session<'static> {
    let mut all: Vec<(&str, u32)> = vec![(MAKUHITA, 1), (LILLIES_DETERMINATION, 1), (HARIYAMA, 12)];
    for &(print, n) in list {
        match all.iter_mut().find(|(p, _)| *p == print) {
            Some(entry) => entry.1 += n,
            None => all.push((print, n)),
        }
    }
    let hand = [
        MAKUHITA,
        LILLIES_DETERMINATION,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let deck = all.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let s = crate::cards::testing::your_turn_1_going_second(deck, &hand, 0, &[HARIYAMA; 6], HARIYAMA);
    as_you_saw_it(&s, 0)
}

#[test]
fn a_draw_of_8_from_a_deck_of_many_prints_answers_within_the_budget() {
    // The Mega Lucario ex decklist's prints around it: 60 cards, 16 prints.
    let s = lillies_board(&[
        (RIOLU, 3),
        (SOLROCK, 3),
        (LUNATONE, 2),
        (SWITCH, 1),
        (AIR_BALLOON, 2),
        (ULTRA_BALL, 4),
        (POKE_PAD, 4),
        (FIGHTING_GONG, 4),
        (BOSSS_ORDERS, 2),
        (PREMIUM_POWER_PRO, 4),
        (JUDGE, 2),
        (LILLIES_DETERMINATION, 3),
        (FIGHTING, 11),
        (HARIYAMA, 1),
    ]);
    let budget = 20_000;
    let started = std::time::Instant::now();
    let a = range(&s, WIDTH, budget);
    println!(
        "draw of 8, 16 prints: {:.2}% to {:.2}%, {:?}, {} positions ({} listing), {:?}",
        a.floor * 100.0,
        a.ceiling * 100.0,
        a.stop,
        a.positions,
        a.listing_positions,
        started.elapsed()
    );
    assert!(matches!(a.stop, Stop::Budget | Stop::Width), "{}", a.dump);
    // The budget is checked before each step: one listing, following or valuing past it.
    assert!(a.positions < budget + 1_000, "{}", a.dump);
    assert!(a.listing_positions > 0, "{}", a.dump);
    assert!(a.dump.contains("for the groups listed"), "{}", a.dump);
    assert!(a.floor < a.ceiling && a.ceiling < 1.0, "{}", a.dump);
    // Lillie's Determination's groups not listed yet are left out, counted together.
    let lillies = a
        .left_out
        .iter()
        .find(|l| l.line == "Lillie's Determination")
        .unwrap_or_else(|| panic!("{}", a.dump));
    assert!(lillies.unlisted > 0.0, "{}", a.dump);
}

#[test]
fn a_draw_of_8_holds_the_reference_inside_its_range_at_every_budget() {
    // A small deck the reference search can finish: Riolu, Switch and Air Balloon among the
    // 19 cards unseen once the hand is shuffled in.
    let s = lillies_board(&[(RIOLU, 1), (SWITCH, 1), (AIR_BALLOON, 1), (HARIYAMA, 4)]);
    let reference = odds_at(s.record(), s.record().main_line_end(), &riolu_active());
    // Lillie's Determination shuffling the hand in is a case the catalogue can't read yet (a
    // hole, #180), so the range stops with it, its ceiling the goal's at the node.
    let full = range(&s, 0.0, u64::MAX);
    assert_eq!(full.stop, Stop::NotJudged, "{}", full.dump);
    assert!(full.listing_positions > 0);
    let mut last = (0.0, 1.0);
    for budget in 0..=full.positions {
        let a = range(&s, 0.0, budget);
        assert!(
            a.floor <= reference + 1e-9 && reference <= a.ceiling + 1e-9,
            "budget {budget}: {reference} outside {}..{}\n{}",
            a.floor,
            a.ceiling,
            a.dump
        );
        assert!(
            a.floor >= last.0 - 1e-12 && a.ceiling <= last.1 + 1e-12,
            "budget {budget}"
        );
        last = (a.floor, a.ceiling);
    }
}
