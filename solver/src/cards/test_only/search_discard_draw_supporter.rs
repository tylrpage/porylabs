// Search Discard Draw Supporter (TEST-68), test-only: "Search your deck for a Pokémon, reveal it, and
// put it into your hand. Then, shuffle your deck. Discard up to 2 cards from your hand, and draw 2
// cards for each card you discarded in this way." A search whose card a later step of the same play
// can discard (#317): no Standard card searches the deck into the hand and then takes cards of any
// kind from the hand ("from your hand" in `cards.json`, 2026-12-23: every such cost comes first).

card! {
    name: "Search Discard Draw Supporter",
    print: "TEST-68",
    review: Draft,
    supporter: search(Deck, pokemon(), up_to(1), Hand)
        .reveal()
        .then(shuffle_deck())
        .then(discard(Hand, up_to(2)))
        .then(draw(2).for_each(card_discarded())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChanceKind, ChoiceKind, Command, Pause, Pick};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn the_card_found_is_discarded_and_2_are_drawn_for_each() {
        let deck: Contents = vec![
            (RIOLU.into(), 4),
            (SEARCH_DISCARD_DRAW_SUPPORTER.into(), 1),
            (FIGHTING.into(), 55),
        ];
        let mut hand = [FIGHTING; 7];
        hand[..2].copy_from_slice(&[RIOLU, SEARCH_DISCARD_DRAW_SUPPORTER]);
        let mut s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, SEARCH_DISCARD_DRAW_SUPPORTER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        while !matches!(s.pause(), Pause::Choice(c) if c.kind == ChoiceKind::Discard) {
            match s.pause().clone() {
                Pause::Choice(_) => s.answer(&[Pick::Print(RIOLU.into())]).unwrap(),
                Pause::Chance(_) => s.roll().unwrap(),
                other => panic!("{other:?}"),
            }
        }
        let riolu = in_hand(&s, RIOLU)[0];
        let energy = in_hand(&s, FIGHTING)[0];
        s.answer(&[Pick::Card(riolu), Pick::Card(energy)]).unwrap();
        assert!(
            matches!(s.pause(), Pause::Chance(c) if matches!(c.kind, ChanceKind::Cards { count: 4, .. })),
            "{:?}",
            s.pause()
        );
        s.roll().unwrap();
        assert_checks(&s);
    }
}
