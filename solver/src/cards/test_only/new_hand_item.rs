// New Hand Item (TEST-61), test-only: "Discard your hand and draw 3 cards." Carmine's words on an Item,
// so that a turn may have several and their order matters: for the forward search
// (`solver/tests/draw_groups.rs`). In Standard only Supporters and attacks say so (cards.json, "discard your
// hand", 2026-12-22).

card! {
    name: "New Hand Item",
    print: "TEST-61",
    review: Draft,
    item: discard_your_hand().then(draw(3)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause};

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn discards_the_hand_and_draws_3() {
        let deck = vec![
            (MAKUHITA.into(), 4),
            (NEW_HAND_ITEM.into(), 4),
            (FIGHTING.into(), 52),
        ];
        let [m, i, f] = [MAKUHITA, NEW_HAND_ITEM, FIGHTING];
        let mut s = your_turn_1(deck, &[m, m, i, f, f, m, i], 0, &[f; 6], f);
        let card = in_hand(&s, i)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(choice) = s.pause().clone() {
            s.answer(&choice.only_answer().expect("the whole hand")).unwrap();
        }
        assert!(s.state().players[0].hand.is_empty());
        assert!(matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 0, count: 3 },
                ..
            })
        ));
    }
}
