// Hand Reset Search Item (TEST-53), test-only: "Discard your hand. Then, search your deck for a
// Basic Pokémon, reveal it, and put it into your hand. Then, shuffle your deck." A search whose
// play takes every card of the hand, with no choice: the map of ways' tests make a way's needs
// in another order with it (ticket M6c 40). No real card file has a discard that must take a
// card another play just put in the hand with no choice (Ultra Ball's 2 other cards are a
// choice; the discards with a filter, Lunar Cycle and Flaring Magic, are draws).

card! {
    name: "Hand Reset Search Item",
    print: "TEST-53",
    review: Draft,
    item: discard_your_hand()
        .then(search(Deck, basic_pokemon(), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";
    const SWITCH: &str = "MEG-130";

    #[test]
    fn it_discards_the_hand_then_takes_a_basic_pokemon_from_the_deck() {
        let deck: Contents = vec![
            (RIOLU.into(), 4),
            (SWITCH.into(), 2),
            (HAND_RESET_SEARCH_ITEM.into(), 1),
            (FIGHTING.into(), 53),
        ];
        let hand = [
            RIOLU,
            HAND_RESET_SEARCH_ITEM,
            SWITCH,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let mut s = s;
        let card = in_hand(&s, HAND_RESET_SEARCH_ITEM)[0];
        let before: Vec<_> = s.state().players[0].hand.clone();
        s.submit(Command::PlayCard { card }).unwrap();
        // Every other card of the hand is discarded first (the one allowed answer, asked);
        // then a Basic Pokémon is taken: only Riolu passes.
        assert_eq!(answer_only(&mut s).kind, ChoiceKind::Discard);
        while let Pause::Chance(_) = s.pause() {
            s.roll().unwrap();
        }
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(choice.kind, ChoiceKind::Search);
        assert!(
            choice.options.iter().all(|p| p == &Pick::Print(RIOLU.into())),
            "{choice:?}"
        );
        s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        let discard = &s.state().players[0].discard;
        for id in before.iter().filter(|&&id| id != card) {
            assert!(discard.contains(id), "{id} discarded");
        }
        assert_eq!(in_hand(&s, RIOLU).len(), 1);
        assert_eq!(s.state().players[0].hand.len(), 1);
        assert_checks(&s);
    }
}
