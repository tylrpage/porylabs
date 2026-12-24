// Ciphermaniac's Codebreaking (PRE-104): "Search your deck for 2 cards, shuffle your deck, then put
// those cards on top of it in any order."
// Any 2 cards: that the deck has cards is public, so it must take 2, or the 1 there is (owner,
// 2026-12-07, "Failing to find").

card! {
    name: "Ciphermaniac's Codebreaking",
    print: "PRE-104",
    review: Draft,
    supporter: search(Deck, any_card(), exactly(2), DeckTop),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, DeckPos};
    use crate::game::project;

    const CIPHER: &str = "PRE-104";
    const ULTRA_BALL: &str = "MEG-131"; // discard 2: search the deck for a Pokémon, then shuffle
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    fn play(s: &mut Session) {
        let card = in_hand(s, CIPHER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    /// The prints on top of your deck that are known, top first.
    fn on_top(s: &Session) -> Vec<String> {
        let top = &s.state().players[0].deck.top;
        top.iter()
            .map(|&id| s.state().print_of(id).expect("known").to_string())
            .collect()
    }

    /// The cards still to put on the deck, by print, at the choice of the next one down.
    fn to_order(s: &Session) -> Vec<(Id, String)> {
        let (cards, min, max) = asked(s, ChoiceKind::DeckOrder);
        assert_eq!((min, max), (1, 1));
        let print = |id| s.state().print_of(id).unwrap().to_string();
        cards.into_iter().map(|id| (id, print(id))).collect()
    }

    /// Puts the card of this print next, from the top down.
    fn put_next(s: &mut Session, print: &str) {
        let (id, _) = to_order(s).into_iter().find(|(_, p)| p == print).unwrap();
        pick(s, &[id]);
    }

    /// Played with a Psychic and a Fighting Energy in the deck, both found, and put with `first` on
    /// top.
    fn ordered(first: &str, second: &str) -> Session<'static> {
        let mut s = with_in_deck(MAKUHITA, &[], &[CIPHER], &[PSYCHIC, FIGHTING]);
        play(&mut s);
        let (options, min, max) = may_find(&s);
        assert_eq!((min, max), (2, 2));
        assert!(
            [PSYCHIC, FIGHTING, MAKUHITA]
                .iter()
                .all(|p| options.iter().any(|o| o == p))
        );
        find(&mut s, &[PSYCHIC, FIGHTING]);
        assert!(to_order(&s).iter().any(|(_, p)| p == second));
        put_next(&mut s, first);
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    #[test]
    fn it_puts_2_cards_on_top_in_the_order_the_player_picks() {
        for (first, second) in [(PSYCHIC, FIGHTING), (FIGHTING, PSYCHIC)] {
            let mut s = ordered(first, second);
            assert_eq!(on_top(&s), [first, second]);
            assert_checks(&s);
            // The next draw is the first, with no chance; the one after it, the second.
            for (n, print) in [(1, first), (0, second)] {
                s.submit(Command::EndTurn).unwrap();
                assert_eq!(s.pause(), &Pause::Commands(0));
                assert_eq!(in_hand(&s, print).len(), 1);
                assert_eq!(s.state().players[0].deck.top.len(), n);
            }
            assert_checks(&s);
        }
    }

    #[test]
    fn the_deck_is_shuffled_before_the_cards_go_on_it() {
        let s = ordered(PSYCHIC, FIGHTING);
        let changes = last_changes(&s);
        let at = |what: fn(&ChangeKind) -> bool| changes.iter().position(what).expect("written");
        let found = at(|c| matches!(c, ChangeKind::FromDeck { .. }));
        let shuffled = at(|c| matches!(c, ChangeKind::Shuffle { player: 0 }));
        let put = at(|c| {
            matches!(
                c,
                ChangeKind::ToDeck {
                    pos: DeckPos::Top,
                    ..
                }
            )
        });
        assert!(found < shuffled && shuffled < put, "{changes:?}");
    }

    #[test]
    fn the_cards_already_known_on_top_are_shuffled_in() {
        let s = with_in_deck(MAKUHITA, &[], &[CIPHER, PSYCHIC], &[FIGHTING, FIGHTING]);
        let cards = in_hand(&s, PSYCHIC);
        let pos = DeckPos::Top;
        let mut s = with_changes(&s, vec![ChangeKind::ToDeck { cards, pos }]);
        play(&mut s);
        find(&mut s, &[FIGHTING, FIGHTING]);
        answer_only_choices(&mut s);
        assert_eq!(on_top(&s), [FIGHTING, FIGHTING]);
        assert_checks(&s);
    }

    #[test]
    fn two_copies_of_a_card_have_one_order() {
        let mut s = with_in_deck(MAKUHITA, &[], &[CIPHER], &[PSYCHIC, PSYCHIC]);
        play(&mut s);
        find(&mut s, &[PSYCHIC, PSYCHIC]);
        answer_only(&mut s);
        answer_only_choices(&mut s);
        assert_eq!(on_top(&s), [PSYCHIC, PSYCHIC]);
        assert_checks(&s);
    }

    #[test]
    fn it_must_take_2_cards() {
        let mut s = with_in_deck(MAKUHITA, &[], &[CIPHER], &[PSYCHIC]);
        play(&mut s);
        assert_eq!(s.answer(&[]), Err(Reason::TooFew));
        assert_eq!(s.answer(&[Pick::Print(PSYCHIC.into())]), Err(Reason::TooFew));
    }

    #[test]
    fn you_know_the_two_places_and_the_opponent_doesnt() {
        let s = ordered(PSYCHIC, FIGHTING);
        let seen_by = |viewer| {
            let record = project(s.record(), viewer).unwrap();
            let state = crate::game::fold(&record, Some(record.nodes.len() - 1)).unwrap();
            let top = &state.players[0].deck.top;
            let print = |&id: &Id| state.print_of(id).map(String::from);
            top.iter().map(print).collect::<Vec<_>>()
        };
        assert_eq!(seen_by(0), [Some(PSYCHIC.into()), Some(FIGHTING.into())]);
        assert_eq!(seen_by(1), [None, None]);
    }

    #[test]
    fn a_later_shuffle_puts_them_back_among_the_others() {
        let hand = [CIPHER, ULTRA_BALL, MAKUHITA, MAKUHITA];
        let mut s = with_in_deck(MAKUHITA, &[], &hand, &[PSYCHIC, FIGHTING]);
        play(&mut s);
        find(&mut s, &[PSYCHIC, FIGHTING]);
        put_next(&mut s, PSYCHIC);
        answer_only_choices(&mut s);
        let size = s.state().players[0].deck.size();
        let card = in_hand(&s, ULTRA_BALL)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        let others = in_hand(&s, MAKUHITA)[..2].to_vec();
        pick(&mut s, &others);
        find(&mut s, &[MAKUHITA]);
        assert_eq!(on_top(&s), Vec::<String>::new());
        assert_eq!(s.state().players[0].deck.size(), size - 1);
        assert_checks(&s);
    }

    /// With `left` cards left in the deck, going second at your turn 1.
    fn with_left(left: &[&str]) -> Session<'static> {
        let mut deck = vec![(CIPHER.into(), 1), (MAKUHITA.into(), 13)];
        deck.extend(left.iter().map(|p| (p.to_string(), 1)));
        let mut hand = [MAKUHITA; 7];
        hand[1] = CIPHER;
        your_turn_1_going_second(deck, &hand, 0, &[MAKUHITA; 6], MAKUHITA)
    }

    #[test]
    fn with_1_card_left_it_takes_that_card_and_asks_no_order() {
        let mut s = with_left(&[PSYCHIC]);
        assert_eq!(s.state().players[0].deck.size(), 1);
        play(&mut s);
        assert_eq!(may_find(&s), (vec![PSYCHIC.to_string()], 1, 1));
        find(&mut s, &[PSYCHIC]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(on_top(&s), [PSYCHIC]);
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_deck_it_cannot_be_played() {
        let mut s = with_left(&[]);
        let card = in_hand(&s, CIPHER)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert!(!matches!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::PlayCard { .. }
        ));
    }
}
