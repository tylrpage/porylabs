//! The forward search's bound (`bound.rs`, #272): the most a position can still be worth. The
//! seam is the forward search's odds with it and without, and odds worked out by hand; that it
//! does something is seen in the positions searched. Every small board of the word and pair
//! checks is searched both ways too (`every_word.rs`, `check`).

use std::sync::{Arc, Mutex};

use super::described::question;
use super::every_word::on_threads;
use super::inert::{SOLROCK, contents};
use super::keys::{import_log, read};
use super::small_boards::all_in_hand;
use super::*;
use crate::card_data::Cards;
use crate::cards::{self, CardEffect, testing};
use crate::engine::{ChanceKind, Command, Outcome, Pause};
use crate::solver::Question;
use crate::solver::bound::Bound;
use crate::solver::describe::{Reader, Word};
use crate::solver::forward::{Found, Odds, With, forward_with};

/// The search with the bound and without it, each stopped at `most` positions.
fn both(question: &Question, most: u64) -> Option<[Odds; 2]> {
    let search = |with| match forward_with(question, with, &|n| n >= most, &mut |_| {}).unwrap() {
        Found::Odds(odds) => Some(odds),
        Found::AlreadyTrue => None,
    };
    let no_bound = With {
        no_bound: true,
        ..With::default()
    };
    Some([search(With::default())?, search(no_bound)?])
}

pub(super) fn finished(s: &Session, goal: &Goal) -> [Odds; 2] {
    let record = s.record().clone();
    let found = both(&question(&record, goal), u64::MAX).unwrap();
    assert!(found.iter().all(|odds| odds.whole));
    assert!(
        close(found[0].odds, found[1].odds),
        "{} {}",
        found[0].odds,
        found[1].odds
    );
    found
}

/// Your turn 1 going second, `active` Active, Poké Pad and the test-only Draw 4 Supporter in hand;
/// 3 Riolu, a Poké Pad and Psychic Energy among the 12 cards not seen, 6 of them prizes.
fn before_the_first_search(active: &'static str) -> Session<'static> {
    let deck = contents(&[
        (active, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (POKE_PAD, 2),
        (PSYCHIC, 13),
    ]);
    let mut hand = [PSYCHIC; 7];
    hand[..3].copy_from_slice(&[active, DRAW_4_SUPPORTER, POKE_PAD]);
    let prizes = [RIOLU, RIOLU, RIOLU, PSYCHIC, PSYCHIC, PSYCHIC];
    your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC)
}

/// The same once Poké Pad was played and showed that all 3 Riolu are prizes.
fn every_riolu_prized(active: &'static str) -> Session<'static> {
    let mut s = before_the_first_search(active);
    let card = testing::in_hand(&s, POKE_PAD)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    loop {
        match s.pause().clone() {
            Pause::Commands(0) => return s,
            Pause::Chance(chance) if matches!(chance.kind, ChanceKind::Prizes { .. }) => {
                let prizes = [RIOLU, RIOLU, RIOLU, PSYCHIC, PSYCHIC, PSYCHIC];
                s.call(Outcome::Cards(prints(&prizes))).unwrap();
            }
            Pause::Chance(_) => s.roll().unwrap(),
            Pause::Choice(_) => s.answer(&[]).unwrap(),
            other => panic!("{other:?}"),
        }
    }
}

/// Poké Pad finds a Riolu unless all 3 are among the 6 prizes: 1 - C(9, 3) / C(12, 6) = 10/11.
/// Nothing does better, so the search is done once that line is found.
#[test]
fn a_play_that_fails_only_when_every_copy_is_prized_ends_the_search() {
    let [with, without] = finished(&before_the_first_search(SOLROCK), &in_hand(RIOLU, 1));
    assert!(close(with.odds, 10.0 / 11.0), "{}", with.odds);
    let positions = [with.work.positions, without.work.positions];
    assert!(positions[0] < positions[1], "{positions:?}");
}

/// Every Riolu is prized and no play here takes a Prize card: 0%, before any play is tried. Were
/// Draw 4's draw described as taking a Prize card too, the position would be searched (the engine
/// still only draws).
#[test]
fn every_copy_of_a_wanted_card_prized_is_a_final_0() {
    let s = every_riolu_prized(SOLROCK);
    let goal = in_hand(RIOLU, 1);
    let [with, without] = finished(&s, &goal);
    assert_eq!((with.odds, without.odds), (0.0, 0.0));
    assert_eq!(with.work.positions, 1);
    assert!(without.work.positions > 1);

    let draw = cards::of(&cards().of_print(DRAW_4_SUPPORTER).unwrap().id).unwrap();
    let CardEffect::Supporter(script) = &draw.effect else {
        unreachable!()
    };
    for step in &script.steps {
        let reader = Reader {
            from_prizes: Some(Word::of(step)),
            ..Reader::default()
        };
        let with = With {
            reader,
            ..With::default()
        };
        let record = s.record().clone();
        let found = forward_with(&question(&record, &goal), with, &|_| false, &mut |_| {});
        let Ok(Found::Odds(odds)) = found else {
            panic!("no odds")
        };
        assert_eq!(odds.odds, 0.0);
        assert!(odds.work.positions > 1);
    }

    let decklist = s.record().start.players[0].deck.contents.clone().unwrap();
    let bound = Bound::new(cards(), &goal, 0, &decklist).unwrap();
    assert_eq!(bound.at(s.state(), &[], None), 0.0);
    assert_eq!(bound.at(s.state(), &prints(&[PSYCHIC]), None), 0.0);
    assert_eq!(bound.at(s.state(), &prints(&[RIOLU]), None), 1.0);
}

/// Real games, every goal of one or two of these cards at every third node both searches finish:
/// the same odds, in no more positions, and some are only finished with it.
#[test]
fn real_nodes_have_the_same_finished_odds_without_the_bound() {
    const GAMES: [(&str, &[&str]); 2] = [
        ("mlucario-ceruledge", &["Riolu", "Mega Lucario ex", "Lunatone"]),
        ("alakazam-mlucario", &["Abra", "Alakazam", "Dunsparce"]),
    ];
    let records = GAMES.map(|(game, _)| import_log(cards(), game));
    let mut asked = Vec::new();
    for ((_, names), record) in GAMES.iter().zip(&records) {
        for node in (0..record.nodes.len()).step_by(3) {
            asked.extend(names.iter().map(|name| (record, node, all_in_hand(&[name]))));
            asked.push((record, node, all_in_hand(&names[..2])));
        }
    }
    let seen = Mutex::new((0, 0, 0));
    on_threads(&asked, &|(record, node, goal)| {
        let question = Question {
            node: Some(*node),
            ..question(record, goal)
        };
        // Not every node is a position of the player's own turn.
        let Ok(Found::Odds(_)) = forward_with(&question, With::default(), &|_| true, &mut |_| {}) else {
            return;
        };
        let [with, without] = both(&question, 2_000).unwrap();
        let what = format!("node {node}, {goal:?}");
        seen.lock().unwrap().2 += (with.whole && !without.whole) as u32;
        if with.whole && without.whole {
            assert!(
                close(with.odds, without.odds),
                "{what}: {} {}",
                with.odds,
                without.odds
            );
            assert!(with.work.positions <= without.work.positions, "{what}");
            let mut seen = seen.lock().unwrap();
            seen.0 += 1;
            seen.1 += (with.work.positions < without.work.positions) as u32;
        }
    });
    let (compared, sooner, only) = seen.into_inner().unwrap();
    println!("{compared} compared, {sooner} in fewer positions with it; {only} more finished only with it");
    // Where it saves most, the search without it doesn't finish within the cap.
    assert!(compared > 50 && sooner + only > 0, "{compared}, {sooner}, {only}");
}

/// A question asked with the bound and without it, by hand.
struct Asked {
    what: String,
    /// The card data, if it isn't the site's now.
    cards: Option<String>,
    record: Arc<Record>,
    node: Option<usize>,
    goal: Goal,
    most: u64,
}

/// A report's job, as the page sent it (`tests/fixtures/reports/`).
fn from_job(what: &str, job: &str) -> Asked {
    let file: serde_json::Value =
        serde_json::from_str(&read(&format!("tests/fixtures/reports/{job}.job.json"))).unwrap();
    let text = |field: &str| file["job"][field].as_str().unwrap();
    Asked {
        what: what.into(),
        cards: Some(text("cards").into()),
        record: Arc::new(Record::from_json(text("record")).unwrap()),
        node: file["job"]["node"].as_u64().map(|node| node as usize),
        goal: serde_json::from_str(text("goal")).unwrap(),
        most: 200_000,
    }
}

/// What the bound saves: the two questions `docs/forward-search.md` says it pays on, and goals of one or
/// two cards at every node of two real games, each with it and without it. It prints the totals and writes a
/// row for each question to `target/bound.tsv`, so that two versions of the solver can be compared on the same questions.
#[test]
#[ignore = "measuring by hand: a few minutes in release"]
fn what_the_bound_saves_on_real_nodes() {
    let mut asked = vec![
        from_job(
            "Lucario 26, 2 Riolu and Makuhita",
            "lucario-node-26-ultra-ball-prizes",
        ),
        from_job("Lucario 23, Riolu", "lucario-node-23-riolu-many-groups"),
    ];
    for (game, names) in [
        ("mlucario-ceruledge", ["Riolu", "Mega Lucario ex", "Lunatone"]),
        ("alakazam-mlucario", ["Abra", "Alakazam", "Dunsparce"]),
    ] {
        let record = Arc::new(import_log(cards(), game));
        for node in 0..record.nodes.len() {
            let one = names.iter().map(std::slice::from_ref);
            asked.extend(one.chain([&names[..2]]).map(|goal| Asked {
                what: format!("{game} {node}, {}", goal.join(" and ")),
                cards: None,
                record: record.clone(),
                node: Some(node),
                goal: all_in_hand(goal),
                most: 10_000,
            }));
        }
    }
    let rows = Mutex::new(Vec::new());
    on_threads(&asked, &|asked| {
        let own = asked.cards.as_ref().map(|json| Cards::from_json(json).unwrap());
        let question = Question {
            cards: own.as_ref().unwrap_or(cards()),
            node: asked.node,
            ..question(&asked.record, &asked.goal)
        };
        // Not every node is a position of the player's own turn.
        let Ok(Found::Odds(_)) = forward_with(&question, With::default(), &|_| true, &mut |_| {}) else {
            return;
        };
        let timed = |with: With| {
            let began = std::time::Instant::now();
            let found = forward_with(&question, with, &|n| n >= asked.most, &mut |_| {}).unwrap();
            let Found::Odds(odds) = found else { unreachable!() };
            (odds, began.elapsed().as_secs_f64())
        };
        let off = |no_bound, always_to_pay| With {
            no_bound,
            always_to_pay,
            ..With::default()
        };
        // As it is; without the bound; and with cards to pay with in every pass, not only the last.
        let found = [
            timed(off(false, false)),
            timed(off(true, false)),
            timed(off(false, true)),
        ];
        let finished = || found.iter().map(|(odds, _)| odds).filter(|odds| odds.whole);
        assert!(
            finished().all(|odds| close(odds.odds, finished().next().unwrap().odds)),
            "{}",
            asked.what
        );
        rows.lock().unwrap().push((asked.what.clone(), found));
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = String::from(
        "question\todds\twhole\tpositions\tseconds\twithout\twhole\tpositions\tseconds\talways\twhole\tpositions\tseconds\n",
    );
    for (what, found) in &rows {
        let of = |(odds, seconds): &(Odds, f64)| {
            format!(
                "{:.6}\t{}\t{}\t{seconds:.4}",
                odds.odds, odds.whole, odds.work.positions
            )
        };
        out += &format!("{what}\t{}\n", found.each_ref().map(of).join("\t"));
    }
    std::fs::write("target/bound.tsv", out).unwrap();
    let total = |which: usize| {
        let each = rows.iter().map(|(_, found)| &found[which]);
        each.fold((0, 0.0), |(n, t), (odds, seconds)| {
            (n + odds.work.positions, t + seconds)
        })
    };
    let sooner = rows
        .iter()
        .filter(|(_, [with, without, _])| with.0.work.positions < without.0.work.positions);
    println!(
        "{} asked, {} in fewer positions with it: {:?} with, {:?} without, {:?} with cards to pay with in every pass",
        rows.len(),
        sooner.count(),
        total(0),
        total(1),
        total(2)
    );
}
