// Cyrano (SSP-170): "Search your deck for up to 3 Pokémon ex, reveal them, and put them into
// your hand. Then, shuffle your deck."

card! {
    name: "Cyrano",
    print: "SSP-170",
    review: Draft,
    supporter: search(Deck, pokemon().ex(), up_to(3), Hand)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::record::Contents;

    const CYRANO: &str = "SSP-170";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const MEGA_LUCARIO_EX: &str = "MEG-77"; // a Mega Evolution Pokémon ex, Stage 1
    const MEOWTH_EX: &str = "POR-62"; // Basic
    const FIGHTING: &str = "MEE-14";

    fn board() -> Session<'static> {
        let deck: Contents = vec![
            (MAKUHITA.into(), 4),
            (CYRANO.into(), 4),
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (MEOWTH_EX.into(), 4),
            (FIGHTING.into(), 40),
        ];
        let hand = [MAKUHITA, CYRANO, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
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
    fn finds_up_to_3_pokemon_ex_of_any_stage() {
        let mut s = board();
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, CYRANO)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        let options = search_options(&mut s, 3);
        for other in [MAKUHITA, RIOLU, CYRANO, FIGHTING] {
            assert!(!finds(&options, other), "{other}");
        }
        let picks = [MEGA_LUCARIO_EX, MEGA_LUCARIO_EX, MEOWTH_EX].map(|p| Pick::Print(p.into()));
        s.answer(&picks).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, MEGA_LUCARIO_EX).len(), 2);
        assert_eq!(in_hand(&s, MEOWTH_EX).len(), 1);
        assert_eq!(s.state().players[0].hand.len(), hand - 1 + 3);
        assert_checks(&s);
    }

    #[test]
    fn it_may_take_fewer_or_none() {
        for picks in [vec![], vec![Pick::Print(MEOWTH_EX.into())]] {
            let mut s = board();
            let hand = s.state().players[0].hand.len();
            let card = in_hand(&s, CYRANO)[0];
            s.submit(Command::PlayCard { card }).unwrap();
            search_options(&mut s, 3);
            s.answer(&picks).unwrap();
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert_eq!(s.state().players[0].hand.len(), hand - 1 + picks.len());
            assert_checks(&s);
        }
    }
}
