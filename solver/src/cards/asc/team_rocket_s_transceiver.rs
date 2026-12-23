// Team Rocket's Transceiver (ASC-209): "Search your deck for a Supporter card that has "Team
// Rocket" in its name, reveal it, and put it into your hand. Then, shuffle your deck."

card! {
    name: "Team Rocket's Transceiver",
    print: "ASC-209",
    review: Draft,
    item: search(Deck, supporter().with_in_name("Team Rocket"), up_to(1), Hand)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::record::Contents;

    const TRANSCEIVER: &str = "ASC-209"; // itself a Team Rocket's Item
    const PETREL: &str = "ASC-207"; // Team Rocket's, a Supporter
    const GIOVANNI: &str = "ASC-204"; // Team Rocket's, a Supporter
    const FACTORY: &str = "ASC-203"; // Team Rocket's, a Stadium
    const HILDA: &str = "WHT-84"; // another Supporter
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn board() -> Session<'static> {
        let deck: Contents = vec![
            (MAKUHITA.into(), 4),
            (TRANSCEIVER.into(), 4),
            (PETREL.into(), 4),
            (GIOVANNI.into(), 4),
            (FACTORY.into(), 4),
            (HILDA.into(), 4),
            (FIGHTING.into(), 36),
        ];
        let hand = [
            MAKUHITA,
            TRANSCEIVER,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING)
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

    #[test]
    fn finds_only_a_supporter_with_team_rocket_in_its_name() {
        let mut s = board();
        let card = in_hand(&s, TRANSCEIVER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        let options = search_options(&mut s, 1);
        assert!(finds(&options, PETREL));
        assert!(finds(&options, GIOVANNI));
        // An Item and a Stadium with the words, a Supporter without them, a Pokémon.
        for other in [TRANSCEIVER, FACTORY, HILDA, MAKUHITA] {
            assert!(!finds(&options, other), "{other}");
        }
        s.answer(&[Pick::Print(PETREL.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, PETREL).len(), 1);
        assert_checks(&s);
    }

    #[test]
    fn it_may_find_nothing() {
        let mut s = board();
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, TRANSCEIVER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        search_options(&mut s, 1);
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1);
        assert_checks(&s);
    }

    /// The words count anywhere in the name, of a card of any kind, but only as whole words.
    #[test]
    fn words_in_a_name_are_whole_words_anywhere_in_it() {
        use crate::cards::dsl::{any_card, pokemon};
        let passing = |words| -> Vec<&str> {
            let has = any_card().with_in_name(words);
            let cards = real_cards().iter().filter(|c| has.passes(c));
            cards.map(|c| c.name.as_str()).collect()
        };
        assert!(passing("Nidoking").contains(&"Team Rocket's Nidoking ex"));
        assert!(passing("Team Rocket").contains(&"Team Rocket's Energy"));
        // "Mewtwo" isn't "Mew".
        assert!(!passing("Mew").contains(&"Team Rocket's Mewtwo ex"));
        // N's Pokémon and N's Trainers have "N's" in their names; "N's Pokémon" are the Pokémon.
        assert!(passing("N's").contains(&"N's Zorua") && passing("N's").contains(&"N's PP Up"));
        let ns = pokemon().of_trainer("N's");
        assert!(real_cards().iter().any(|c| c.name == "N's Zorua" && ns.passes(c)));
        assert!(!real_cards().iter().any(|c| c.name == "N's PP Up" && ns.passes(c)));
    }
}
