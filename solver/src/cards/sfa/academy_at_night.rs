// Academy at Night (SFA-54): "Once during each player's turn, that player may put a card from their
// hand on top of their deck."

card! {
    name: "Academy at Night",
    print: "SFA-54",
    review: Draft,
    stadium: [],
    once_during_each_players_turn: search(Hand, any_card(), exactly(1), DeckTop),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};
    use crate::game::action::{ActionKind, ChangeKind, DeckPos};
    use crate::game::{Id, Player, project};

    const ACADEMY: &str = "SFA-54";
    const POKE_PAD: &str = "ASC-198"; // search the deck for a Pokémon and reveal it
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    fn put_down(s: &mut Session) {
        let card = in_hand(s, ACADEMY)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    fn verdict(s: &Session) -> Option<Result<(), Reason>> {
        let mut all = s.legal_commands().into_iter();
        all.find(|(c, _)| *c == Command::UseStadium).map(|(_, v)| v)
    }

    #[test]
    fn it_puts_a_card_of_the_hand_on_top_of_the_deck_and_that_card_is_drawn_next() {
        let mut s = with_in_deck(MAKUHITA, &[], &[ACADEMY, PSYCHIC, FIGHTING], &[]);
        put_down(&mut s);
        assert_eq!(verdict(&s), Some(Ok(())));
        s.submit(Command::UseStadium).unwrap();
        let (options, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((min, max), (1, 1));
        let psychic = in_hand(&s, PSYCHIC)[0];
        let fighting = in_hand(&s, FIGHTING)[0];
        assert!(options.contains(&psychic) && options.contains(&fighting));
        pick(&mut s, &[psychic]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        // The deck isn't looked at or shuffled.
        assert_eq!(
            last_changes(&s),
            [ChangeKind::ToDeck {
                cards: vec![psychic],
                pos: DeckPos::Top,
            }]
        );
        assert_eq!(s.state().players[0].deck.top, [psychic]);
        s.submit(Command::EndTurn).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, PSYCHIC), [psychic]);
        assert_checks(&s);
    }

    #[test]
    fn it_is_used_once_during_each_players_turn() {
        let mut s = with_in_deck(MAKUHITA, &[], &[ACADEMY, PSYCHIC, FIGHTING], &[]);
        put_down(&mut s);
        s.submit(Command::UseStadium).unwrap();
        let psychic = in_hand(&s, PSYCHIC);
        pick(&mut s, &psychic);
        assert_eq!(verdict(&s), Some(Err(Reason::StadiumAlreadyUsed)));
        s.submit(Command::EndTurn).unwrap();
        assert_eq!(verdict(&s), Some(Ok(())));
        assert_checks(&s);
    }

    /// Your turn 1 with `deck` cards left in the deck and Academy at Night in play, the hand's other
    /// cards benched: your hand is empty but for the turn's draw when `drawn`.
    fn few_cards(deck: usize, drawn: bool) -> Session<'static> {
        // 7 in the opening hand, 6 prizes and the turn's draw.
        let list = vec![(ACADEMY.into(), 1), (MAKUHITA.into(), 13 + deck as u32)];
        let mut hand = [MAKUHITA; 7];
        hand[6] = ACADEMY;
        let mut s = your_turn_1(list, &hand, 5, &[MAKUHITA; 6], MAKUHITA);
        put_down(&mut s);
        if !drawn {
            let cards = s.state().players[0].hand.clone();
            s = with_in_discard(&s, &cards);
        }
        s
    }

    #[test]
    fn with_no_card_in_hand_it_would_do_nothing() {
        let mut s = few_cards(3, false);
        assert_eq!(verdict(&s), Some(Err(Reason::WouldHaveNoEffect)));
        assert_eq!(s.submit(Command::UseStadium), Err(Reason::WouldHaveNoEffect));
    }

    #[test]
    fn with_an_empty_deck_the_card_is_the_whole_deck() {
        let mut s = few_cards(0, true);
        assert_eq!(s.state().players[0].deck.size(), 0);
        assert_eq!(verdict(&s), Some(Ok(())));
        s.submit(Command::UseStadium).unwrap();
        answer_only(&mut s);
        assert_eq!(s.state().players[0].deck.size(), 1);
        assert_checks(&s);
    }

    /// The prints `viewer` knows of these cards at the end of the record.
    fn known_to(s: &Session, viewer: Player, cards: &[Id]) -> Vec<Option<String>> {
        let record = project(s.record(), viewer).unwrap();
        let state = crate::game::fold(&record, Some(record.nodes.len() - 1)).unwrap();
        cards
            .iter()
            .map(|&id| state.print_of(id).map(String::from))
            .collect()
    }

    #[test]
    fn the_opponent_doesnt_see_which_card_it_was_even_with_a_card_of_the_hand_known() {
        // Poké Pad revealed Makuhita on its way to the hand.
        let mut s = with_in_deck(PSYCHIC_POKEMON, &[], &[ACADEMY, POKE_PAD, PSYCHIC], &[]);
        let card = in_hand(&s, POKE_PAD)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        find(&mut s, &[MAKUHITA]);
        let revealed = *in_hand(&s, MAKUHITA).last().unwrap();
        let other = in_hand(&s, PSYCHIC)[0];
        assert_eq!(known_to(&s, 1, &[revealed]), [Some(MAKUHITA.into())]);
        put_down(&mut s);
        for put in [revealed, other] {
            let mut s = s.clone();
            s.submit(Command::UseStadium).unwrap();
            pick(&mut s, &[put]);
            assert_eq!(s.state().players[0].deck.top, [put]);
            assert_eq!(known_to(&s, 1, &[revealed, other]), [None, None]);
            let yours = [Some(MAKUHITA.into()), Some(PSYCHIC.into())];
            assert_eq!(known_to(&s, 0, &[revealed, other]), yours);
            assert_checks(&s);
        }
    }

    const PSYCHIC_POKEMON: &str = "MEG-54"; // Abra

    #[test]
    fn using_it_is_the_players_own_action() {
        let mut s = with_in_deck(MAKUHITA, &[], &[ACADEMY, PSYCHIC], &[]);
        put_down(&mut s);
        s.submit(Command::UseStadium).unwrap();
        let psychic = in_hand(&s, PSYCHIC);
        pick(&mut s, &psychic);
        let kind = &s.record().nodes.last().unwrap().action.kind;
        assert!(matches!(kind, ActionKind::UseStadium { player: 0, .. }));
    }
}
