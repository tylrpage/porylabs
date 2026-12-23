// Energy Hand Draw Supporter (TEST-60), test-only: "Discard all Basic Energy cards from your hand, and
// draw a card for each card you discarded in this way." With only Energy in the hand it leaves what
// Carmine does ("Discard your hand and draw 5 cards"), but it reads every card of the hand first: for the
// forward search's draw groups (`solver/tests/draw_groups.rs`). No real card draws for each Energy card in
// the hand (cards.json, "draw" with "from your hand" or "in your hand", 2026-12-22).

card! {
    name: "Energy Hand Draw Supporter",
    print: "TEST-60",
    review: Draft,
    supporter: discard(Hand, Count::all()).of(basic_energy()).then(draw(1).for_each(card_discarded())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause};

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn discards_every_basic_energy_and_draws_as_many() {
        let deck = vec![
            (MAKUHITA.into(), 4),
            (ENERGY_HAND_DRAW_SUPPORTER.into(), 4),
            (FIGHTING.into(), 52),
        ];
        let [m, i, f] = [MAKUHITA, ENERGY_HAND_DRAW_SUPPORTER, FIGHTING];
        let mut s = your_turn_1_going_second(deck, &[m, m, i, f, f, m, i], 0, &[f; 6], f);
        let card = in_hand(&s, i)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(choice) = s.pause().clone() {
            s.answer(&choice.only_answer().expect("all of them")).unwrap();
        }
        // The 2 of the opening hand and the draw for turn.
        assert!(matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 0, count: 3 },
                ..
            })
        ));
        assert!(in_hand(&s, f).is_empty());
        assert_eq!(in_hand(&s, m).len(), 2);
    }
}
