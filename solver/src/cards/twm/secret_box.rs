// Secret Box (TWM-163), ACE SPEC: "You can use this card only if you discard 3 other cards from
// your hand. Search your deck for an Item card, a Pokémon Tool card, a Supporter card, and a
// Stadium card, reveal them, and put them into your hand. Then, shuffle your deck."

card! {
    name: "Secret Box",
    print: "TWM-163",
    review: Draft,
    item: only_if(discard(Hand, 3))
        .then(search(Deck, item(), up_to(1), Hand).reveal())
        .then(search(Deck, pokemon_tool(), up_to(1), Hand).reveal())
        .then(search(Deck, supporter(), up_to(1), Hand).reveal())
        .then(search(Deck, stadium_card(), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::record::Contents;

    const SECRET_BOX: &str = "TWM-163";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";
    const RARE_CANDY: &str = "MEG-125"; // Item
    const AIR_BALLOON: &str = "ASC-181"; // Pokémon Tool
    const HILDA: &str = "WHT-84"; // Supporter
    const NIGHTTIME_MINE: &str = "ASC-197"; // Stadium
    /// One of each kind, in the order the card names them.
    const FOUND: [&str; 4] = [RARE_CANDY, AIR_BALLOON, HILDA, NIGHTTIME_MINE];

    /// Your turn 1 with Secret Box and `others` more cards in hand, one of them the Fighting
    /// Energy drawn.
    fn board(others: usize) -> Session<'static> {
        let deck: Contents = vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (SECRET_BOX.into(), 1),
            (RARE_CANDY.into(), 4),
            (AIR_BALLOON.into(), 4),
            (HILDA.into(), 4),
            (NIGHTTIME_MINE.into(), 4),
            (FIGHTING.into(), 35),
        ];
        let hand = [MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, RIOLU, RIOLU, SECRET_BOX];
        let s = your_turn_1(deck, &hand, 6 - others, &[FIGHTING; 6], FIGHTING);
        assert_eq!(s.state().players[0].hand.len(), 1 + others);
        s
    }

    /// Your first deck search resolves the Prize cards before it asks.
    fn roll_chances(s: &mut Session) {
        while let Pause::Chance(_) = s.pause() {
            s.roll().unwrap();
        }
    }

    /// The search's options, after its count is checked: from 0 (the deck is hidden) to `max`.
    fn search_options(s: &mut Session, max: usize) -> Vec<Pick> {
        roll_chances(s);
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(
            (choice.kind, choice.min, choice.max),
            (ChoiceKind::Search, 0, max as u32)
        );
        choice.options.clone()
    }

    fn finds(options: &[Pick], print: &str) -> bool {
        options.contains(&Pick::Print(print.into()))
    }

    /// Plays Secret Box and pays its cost with every other card but one of 4.
    fn paid() -> Session<'static> {
        let mut s = board(4);
        let card = in_hand(&s, SECRET_BOX)[0];
        let others: Vec<_> = s.state().players[0]
            .hand
            .iter()
            .copied()
            .filter(|&c| c != card)
            .collect();
        s.submit(Command::PlayCard { card }).unwrap();
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((choice.min, choice.max), (3, 3));
        assert!(!choice.options.contains(&Pick::Card(card)));
        let picks: Vec<Pick> = others[1..].iter().map(|&c| Pick::Card(c)).collect();
        s.answer(&picks).unwrap();
        for c in &others[1..] {
            assert!(s.state().players[0].discard.contains(c));
        }
        s
    }

    #[test]
    fn discards_3_and_finds_an_item_a_tool_a_supporter_and_a_stadium() {
        let mut s = paid();
        for kind in FOUND {
            let options = search_options(&mut s, 1);
            for print in FOUND.into_iter().chain([MAKUHITA, FIGHTING]) {
                assert_eq!(finds(&options, print), print == kind, "{print} for {kind}");
            }
            s.answer(&[Pick::Print(kind.into())]).unwrap();
        }
        roll_chances(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        for print in FOUND {
            assert_eq!(in_hand(&s, print).len(), 1, "{print}");
        }
        assert_eq!(s.state().players[0].hand.len(), 1 + 4);
        assert_checks(&s);
    }

    #[test]
    fn each_search_may_find_nothing() {
        for left_out in FOUND {
            let mut s = paid();
            for kind in FOUND {
                search_options(&mut s, 1);
                let pick = (kind != left_out).then(|| Pick::Print(kind.into()));
                s.answer(pick.as_slice()).unwrap();
            }
            roll_chances(&mut s);
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert!(in_hand(&s, left_out).is_empty());
            assert_eq!(s.state().players[0].hand.len(), 1 + 3);
            assert_checks(&s);
        }
    }

    #[test]
    fn with_only_2_other_cards_in_hand_it_cannot_be_played() {
        let mut s = board(2);
        let card = in_hand(&s, SECRET_BOX)[0];
        assert_eq!(s.submit(Command::PlayCard { card }), Err(Reason::ConditionNotMet));
        assert_checks(&s);
    }

    #[test]
    fn with_3_other_cards_in_hand_all_3_are_discarded() {
        let mut s = board(3);
        let card = in_hand(&s, SECRET_BOX)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // The whole hand is its one allowed answer.
        answer_only(&mut s);
        assert_eq!(s.state().players[0].discard.len(), 3);
        assert!(s.state().players[0].hand.is_empty());
        search_options(&mut s, 1);
    }
}
