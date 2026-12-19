//! Board picks about your Pokémon (`docs/live-import.md`, Tests): which Riolu got an
//! Energy, which evolved, which Lunatone became Active after a retreat. The first two are a
//! dependent pair. Which Lunatone used Lunar Cycle isn't asked: its limit is on the
//! player, so nothing reads which one used it.

use porylabs_solver::game::{self, ActionKind};
use porylabs_solver::import::{self, Answer, ImportInput, ImportResult};

mod common;
use common::{answer_all, cards, decklist, line_of, read};

const LOG: &str = "tests/fixtures/live/q-board-you.txt";
const DECK: &str = "tests/fixtures/live/q-board-you.deck.txt";

fn input() -> ImportInput {
    ImportInput {
        decklist: decklist(&read(DECK)),
        ..Default::default()
    }
}

fn run(log: &str, input: &ImportInput) -> ImportResult {
    let r = import::import(log, &cards(), input);
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    r
}

/// (prompt, number of options, log line) of each open question.
fn shape(r: &ImportResult) -> Vec<(String, usize, usize)> {
    r.questions
        .iter()
        .map(|q| (q.prompt.clone(), q.options.len(), q.key.line))
        .collect()
}

#[test]
fn asks_the_board_picks() {
    let log = read(LOG);
    let mut input = input();
    let r = run(&log, &input);
    let attach = line_of(
        &log,
        "Player attached Basic Fighting Energy to Riolu on the Bench.",
        1,
    );
    let evolve = line_of(&log, "Player evolved Riolu to Mega Lucario ex on the Bench.", 0);
    let promote = line_of(&log, "Player's Lunatone is now in the Active Spot.", 0);
    assert_eq!(
        shape(&r),
        vec![
            ("Which Riolu got the Basic Fighting Energy?".into(), 2, attach),
            ("Which Riolu evolved into Mega Lucario ex?".into(), 2, evolve),
            ("Which Lunatone became the Active Pokémon?".into(), 2, promote),
        ]
    );
    // Every option is a Pokémon on the board.
    for q in &r.questions {
        let state = game::fold(&r.record, Some(q.node - 1)).unwrap();
        for o in &q.options {
            let import::Pick::Instance(id) = o else {
                panic!("{q:?}")
            };
            let ps = &state.players[0];
            assert!(
                ps.active.iter().chain(&ps.bench).any(|p| p.stack[0] == *id),
                "{q:?}"
            );
        }
    }
    input.answers = answer_all(&r);
    let done = run(&log, &input);
    assert!(done.questions.is_empty(), "{:?}", done.questions);
}

#[test]
fn changing_an_earlier_answer_changes_the_later_questions() {
    // Energy on the Riolu that already had one: the two Riolu differ, so which evolved is
    // asked. On the bare one: both have one Energy, the same Pokémon, so it isn't.
    let log = read(LOG);
    let mut input = input();
    let first = run(&log, &input);
    input.answers = answer_all(&first);
    let attach = &first.questions[0];
    let other = attach
        .options
        .iter()
        .find(|o| **o != attach.current)
        .unwrap()
        .clone();
    input.answers[0] = Answer {
        key: attach.key.clone(),
        pick: other,
    };
    let r = run(&log, &input);
    // The evolve question is gone; the Lunatone answer still fits and is kept.
    assert!(r.questions.is_empty(), "{:?}", shape(&r));
    // Without the later answers, only the Lunatone question is left.
    input.answers.truncate(1);
    let r = run(&log, &input);
    let prompts: Vec<_> = r.questions.iter().map(|q| q.prompt.as_str()).collect();
    assert_eq!(prompts, vec!["Which Lunatone became the Active Pokémon?"]);
}

#[test]
fn lunar_cycle_twice_in_a_turn_is_a_contradiction() {
    // "You can't use more than 1 Lunar Cycle Ability each turn": the other Lunatone can't
    // use it either.
    let first = "Player's Lunatone used Lunar Cycle.
- Player discarded Basic Fighting Energy.
- Player drew 3 cards.
   • Basic Fighting Energy, Basic Fighting Energy, Basic Fighting Energy
";
    let log = read(LOG).replacen(first, &format!("{first}{first}"), 1);
    let r = import::import(&log, &cards(), &input());
    let stop = r.stop.expect("stops");
    assert!(
        stop.message.contains("can't use more than 1 Lunar Cycle Ability"),
        "{stop:?}"
    );
}

#[test]
fn the_lunatone_that_used_lunar_cycle_is_marked() {
    let log = read(LOG);
    let r = run(&log, &input());
    let end_turn = r
        .record
        .nodes
        .iter()
        .rposition(|n| matches!(n.action.kind, game::ActionKind::EndTurn { .. }))
        .unwrap();
    let state = game::fold(&r.record, Some(end_turn - 1)).unwrap();
    let used = game::queries::abilities_used_this_turn(&state);
    assert_eq!(used.len(), 1, "{used:?}");
    assert_eq!(state.cards[&used[0]].card.as_deref(), Some("MEG-74"));
    assert_eq!(game::queries::ability_uses_this_turn(&state), vec![(0, used[0])]);
}

const VENUSAUR: &str = "tests/fixtures/live/venusaur-solar-transfer.txt";

/// Which attached Energy moved (Solar Transfer) is asked as whose it was: the options are
/// the Pokémon it could have moved from, so the page asks it on the board. In the real log
/// the first Solar Transfer moves every Grass Energy to Venusaur, so whose each was is never
/// asked (the board after it is the same): here it moves two of them and the log ends
/// there, so where the other two stay shows.
#[test]
fn whose_energy_moved_is_a_board_pick() {
    let to_venusaur = "- Player attached Basic Grass Energy to Mega Venusaur ex in the Active Spot.\n";
    let full = read(VENUSAUR);
    let at = full
        .find(&to_venusaur.repeat(4))
        .expect("the first Solar Transfer");
    let log = format!("{}{}", &full[..at], to_venusaur.repeat(2));
    let input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/venusaur-solar-transfer.deck.txt")),
        ..Default::default()
    };
    let r = run(&log, &input);
    assert_eq!(r.stop, None);
    let moved = "Which Pokémon was Basic Grass Energy moved from?";
    let first = r.questions.iter().find(|q| q.prompt == moved).expect("asked");
    assert_eq!(
        first.key.line,
        line_of(&log, "Player's Mega Venusaur ex used Solar Transfer.", 0)
    );
    let state = game::fold(&r.record, Some(first.node - 1)).unwrap();
    let ps = &state.players[0];
    let cards = cards();
    let name = |id: u32| cards.of_print(state.print_of(id).unwrap()).unwrap().name.clone();
    assert!(first.options.len() >= 2, "{first:?}");
    for o in &first.options {
        let import::Pick::Instance(id) = o else {
            panic!("{first:?}")
        };
        let holder = ps
            .active
            .iter()
            .chain(&ps.bench)
            .find(|p| p.stack[0] == *id)
            .unwrap_or_else(|| panic!("not one of your Pokémon: {first:?}"));
        // A Pokémon that holds a Basic Grass Energy, and not Venusaur itself (the
        // Energy moves to it).
        assert!(
            holder.attached.iter().any(|&a| name(a) == "Basic Grass Energy"),
            "{first:?}"
        );
        assert_ne!(name(*holder.stack.last().unwrap()), "Mega Venusaur ex");
    }
    // Every answer still fits.
    let mut input = input;
    input.answers = answer_all(&r);
    assert!(run(&log, &input).questions.is_empty());
}

/// Which attached card was activated is read from its card file in the engine (#82): the
/// opponent's second Lucky Helmet (on Chikorita) is added to a real log, so two Pokémon have
/// one when it's activated, but only the Active's was damaged by an attack, so it isn't asked.
#[test]
fn only_the_card_its_card_file_fires_for_was_activated() {
    let played = "Opponent played Chikorita to the Bench.\n";
    let log = read("tests/fixtures/live/alakazam-ogerpon-meganium.txt")
        .replacen(
            played,
            &format!("{played}Opponent attached Lucky Helmet to Chikorita on the Bench.\n"),
            1,
        )
        // One card fewer in hand from then on.
        .replacen(
            "- Opponent shuffled 7 cards into their deck.",
            "- Opponent shuffled 6 cards into their deck.",
            1,
        );
    let input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/alakazam-ogerpon-meganium.deck.txt")),
        ..Default::default()
    };
    let r = run(&log, &input);
    assert_eq!(r.stop, None);
    assert!(log.contains("Opponent attached Lucky Helmet to Chikorita on the Bench."));
    let asked = common::asked_at(&r, &log, "Lucky Helmet was activated.");
    assert!(asked.is_empty(), "{asked:?}");
    // The first Helmet's Trigger action is the Active's (Teal Mask Ogerpon ex).
    let cards = cards();
    let (state, card) = (0..r.record.nodes.len())
        .find_map(|n| {
            let ActionKind::Trigger { card, .. } = r.record.nodes[n].action.kind else {
                return None;
            };
            let state = game::fold(&r.record, Some(n - 1)).unwrap();
            let print = state.print_of(card)?;
            (cards.of_print(print)?.name == "Lucky Helmet").then_some((state, card))
        })
        .expect("the Helmet's trigger");
    let name = |id: u32| cards.of_print(state.print_of(id).unwrap()).unwrap().name.clone();
    let active = state.players[1].active.as_ref().unwrap();
    assert!(active.attached.contains(&card));
    assert_eq!(name(*active.stack.last().unwrap()), "Teal Mask Ogerpon ex");
}
