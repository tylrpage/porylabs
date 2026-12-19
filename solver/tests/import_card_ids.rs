//! PTCG Live's log export "with Pokémon IDs": every card it names carries its ID
//! ("(sv6-5_38) Fezandipiti ex"), which settles its print (docs/live-import.md, Live IDs).

use std::collections::BTreeSet;

use porylabs_solver::game::{self, ActionKind};
use porylabs_solver::import::{self, ImportInput, Pick, log};

mod common;
use common::{cards, decklist, read};

/// A real game exported with IDs (owner, 2026-12-18), usernames replaced.
const LOG: &str = "tests/fixtures/live/mrayquaza-meganium-ids.txt";
/// Reconstructed from the log (the cards it shows, padded with Energy), not the list played.
const DECK: &str = "tests/fixtures/live/mrayquaza-meganium-ids.deck.txt";

fn input() -> ImportInput {
    ImportInput {
        decklist: decklist(&read(DECK)),
        ..Default::default()
    }
}

/// The log as an export without IDs would write it.
fn without_ids(text: &str) -> String {
    text.lines().map(|l| log::strip_ids(l).0 + "\n").collect()
}

#[test]
fn ids_are_read_off_the_names() {
    assert_eq!(
        log::strip_ids("Player played (me1_8) Chikorita to the Bench."),
        (
            "Player played Chikorita to the Bench.".to_string(),
            vec!["me1_8".to_string()]
        )
    );
    assert_eq!(
        log::strip_ids("   • (sv6-5_38) Fezandipiti ex, (me1_12_ph) Celebi"),
        (
            "   • Fezandipiti ex, Celebi".to_string(),
            vec!["sv6-5_38".to_string(), "me1_12_ph".to_string()]
        )
    );
    // Brackets that aren't an ID stay.
    assert_eq!(
        log::strip_ids("Player (the best) won.").0,
        "Player (the best) won."
    );
}

#[test]
fn an_id_names_its_print() {
    let cards = cards();
    let print = |id: &str| cards.of_live_id(id).map(|c| c.name.as_str());
    assert_eq!(print("sv6-5_38"), Some("Fezandipiti ex"));
    assert_eq!(print("me1_12_ph"), Some("Celebi"));
    assert_eq!(cards.of_live_id("me2-5_9").map(|c| c.id.as_str()), Some("ASC-9"));
    assert_eq!(cards.of_live_id("me1_9").map(|c| c.id.as_str()), Some("MEG-9"));
    assert_eq!(print("mee_10"), Some("Basic Fire Energy"));
    assert_eq!(print("zz9_1"), None);
}

/// The opponent's prints of `name` in the finished record.
fn opponents_prints(r: &import::ImportResult, name: &str) -> BTreeSet<String> {
    let cards = cards();
    let end = game::fold(&r.record, r.record.main_line_end()).unwrap();
    end.cards
        .values()
        .filter(|c| c.owner == 1)
        .filter_map(|c| c.card.clone())
        .filter(|p| cards.of_print(p).is_some_and(|c| c.name == name))
        .collect()
}

#[test]
fn ids_settle_every_print() {
    let r = import::import(&read(LOG), &cards(), &input());
    assert_eq!(r.stop, None);
    assert!(game::check(&r.record).is_empty(), "{:?}", game::check(&r.record));
    assert!(r.prints.is_empty(), "{:?}", r.prints);
    // Only which copy did what is left: the two Teal Mask Ogerpon ex share a print.
    for q in &r.questions {
        assert!(!q.options.iter().any(|o| matches!(o, Pick::Print(_))), "{q:?}");
        assert!(q.prompt.contains("Teal Mask Ogerpon ex"), "{}", q.prompt);
    }
    // Celebi has two texts (MEG-12, SCR-4), and so do Chikorita and Bayleef (MEG, ASC): the
    // IDs name them, and the two Bayleef that evolved are one of each.
    assert_eq!(
        opponents_prints(&r, "Celebi"),
        BTreeSet::from(["MEG-12".to_string()])
    );
    assert_eq!(
        opponents_prints(&r, "Chikorita"),
        BTreeSet::from(["MEG-8".to_string()])
    );
    assert_eq!(
        opponents_prints(&r, "Bayleef"),
        BTreeSet::from(["MEG-9".to_string(), "ASC-9".to_string()])
    );
}

#[test]
fn without_ids_the_prints_are_asked() {
    let r = import::import(&without_ids(&read(LOG)), &cards(), &input());
    assert_eq!(r.stop, None);
    let asked: BTreeSet<&str> = r.prints.iter().map(|p| p.name.as_str()).collect();
    for name in ["Bayleef", "Chikorita"] {
        assert!(asked.contains(name), "{asked:?}");
    }
}

#[test]
fn an_id_the_decklist_lacks_stops_the_import() {
    // Your Chien-Pao is SSP-56 in the log; a list whose Chien-Pao has the other text can't be
    // it, even though the name fits.
    let cards = cards();
    let logged = cards.of_print("SSP-56").unwrap();
    let other = cards
        .named("Chien-Pao")
        .into_iter()
        .find(|c| c.id != logged.id)
        .expect("two Chien-Pao texts");
    let mut input = input();
    for (p, _) in &mut input.decklist {
        if p == "SSP-56" {
            *p = other.id.clone();
        }
    }
    let stop = import::import(&read(LOG), &cards, &input).stop.expect("stopped");
    assert!(stop.message.contains("Chien-Pao"), "{}", stop.message);
    // Without the IDs the other text fits.
    assert_eq!(
        import::import(&without_ids(&read(LOG)), &cards, &input).stop,
        None
    );
}

#[test]
fn a_stadium_over_area_zero_discards_down_to_five() {
    // Forest of Vitality replaced Area Zero Underdepths with 8 on your Bench: Live logs
    // "Opponent played a card." and the 3 you discarded, as part of the Stadium's play.
    let r = import::import(&read(LOG), &cards(), &input());
    assert_eq!(r.stop, None);
    let cards = cards();
    let forest = (0..r.record.nodes.len())
        .find(|&i| {
            let ActionKind::PlayCard { card, .. } = r.record.nodes[i].action.kind else {
                return false;
            };
            let state = game::fold(&r.record, Some(i)).unwrap();
            state
                .print_of(card)
                .and_then(|p| cards.of_print(p))
                .is_some_and(|c| c.name == "Forest of Vitality")
        })
        .expect("Forest of Vitality played");
    let before = game::fold(&r.record, Some(forest - 1)).unwrap();
    let after = game::fold(&r.record, Some(forest)).unwrap();
    assert_eq!(
        (before.players[0].bench.len(), after.players[0].bench.len()),
        (8, 5)
    );
    let mut gone: Vec<&str> = after.players[0]
        .discard
        .iter()
        .filter(|id| !before.players[0].discard.contains(id))
        .filter_map(|&id| after.print_of(id).and_then(|p| cards.of_print(p)))
        .map(|c| c.name.as_str())
        .collect();
    gone.sort();
    assert_eq!(
        gone,
        [
            "Area Zero Underdepths",
            "Fezandipiti ex",
            "Meowth ex",
            "Meowth ex"
        ]
    );
}
