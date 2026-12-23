// Team Rocket's Petrel (ASC-207): "Search your deck for a Trainer card, reveal it, and put it
// into your hand. Then, shuffle your deck."

card! {
    name: "Team Rocket's Petrel",
    print: "ASC-207",
    review: Draft,
    supporter: search(Deck, trainer_card(), up_to(1), Hand)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::record::Contents;

    const PETREL: &str = "ASC-207";
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";
    const MIST: &str = "TEF-161"; // Special Energy
    const RARE_CANDY: &str = "MEG-125"; // Item
    const AIR_BALLOON: &str = "ASC-181"; // Pokémon Tool
    const HILDA: &str = "WHT-84"; // Supporter
    const NIGHTTIME_MINE: &str = "ASC-197"; // Stadium

    fn board() -> Session<'static> {
        let deck: Contents = vec![
            (MAKUHITA.into(), 4),
            (PETREL.into(), 4),
            (RARE_CANDY.into(), 4),
            (AIR_BALLOON.into(), 4),
            (HILDA.into(), 4),
            (NIGHTTIME_MINE.into(), 4),
            (MIST.into(), 4),
            (FIGHTING.into(), 32),
        ];
        let hand = [MAKUHITA, PETREL, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING)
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
    fn finds_any_kind_of_trainer_card_and_puts_it_into_the_hand() {
        for trainer in [RARE_CANDY, AIR_BALLOON, HILDA, NIGHTTIME_MINE] {
            let mut s = board();
            let card = in_hand(&s, PETREL)[0];
            s.submit(Command::PlayCard { card }).unwrap();
            let options = search_options(&mut s, 1);
            assert!(finds(&options, trainer), "{trainer}");
            // Not a Pokémon, nor an Energy, Basic or Special.
            for other in [MAKUHITA, FIGHTING, MIST] {
                assert!(!finds(&options, other), "{other}");
            }
            s.answer(&[Pick::Print(trainer.into())]).unwrap();
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert_eq!(in_hand(&s, trainer).len(), 1);
            assert_checks(&s);
        }
    }

    #[test]
    fn it_may_find_nothing() {
        let mut s = board();
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, PETREL)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        search_options(&mut s, 1);
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1);
        assert_checks(&s);
    }
}
