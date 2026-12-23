// Pokégear 3.0 (BLK-84): "Look at the top 7 cards of your deck. You may reveal a Supporter card you
// find there and put it into your hand. Shuffle the other cards back into your deck."

card! {
    name: "Pokégear 3.0",
    print: "BLK-84",
    review: Draft,
    item: look_at_top(7, supporter(), up_to(1), Hand, ShuffledIn).reveal(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Pick, Session};
    use crate::game::action::{ChangeKind, DeckPos, Loc, Zone};
    use crate::game::record::Viewer;

    const POKEGEAR: &str = "BLK-84";
    const MAKUHITA: &str = "MEG-72";
    const BOSS: &str = "ASC-183";
    const LILLIE: &str = "ASC-192";
    const FIGHTING: &str = "MEE-14";

    /// Pokégear 3.0 played, `seen` the cards it looks at.
    fn played(seen: &[&str]) -> Session<'static> {
        let deck = vec![
            (MAKUHITA.into(), 10),
            (POKEGEAR.into(), 1),
            (BOSS.into(), 2),
            (LILLIE.into(), 2),
            (FIGHTING.into(), 45),
        ];
        let hand = [
            MAKUHITA, POKEGEAR, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, POKEGEAR)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.call(Outcome::Cards(prints(seen))).unwrap();
        s
    }

    #[test]
    fn a_supporter_among_the_7_is_revealed_and_goes_to_your_hand_and_the_others_are_shuffled_in() {
        let mut s = played(&[BOSS, LILLIE, MAKUHITA, MAKUHITA, FIGHTING, FIGHTING, FIGHTING]);
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!((choice.options.len(), choice.min, choice.max), (2, 0, 1));
        let Pick::Card(boss) = choice.options[0] else {
            panic!("{:?}", choice.options)
        };
        s.answer(&[Pick::Card(boss)]).unwrap();
        let changes = last_changes(&s);
        let revealed = ChangeKind::Reveal {
            cards: [(boss, BOSS.to_string())].into(),
            to: Viewer::All,
        };
        let taken = ChangeKind::Move {
            cards: vec![boss],
            to: Loc {
                zone: Zone::Hand,
                player: None,
            },
        };
        assert_eq!(changes[2..4], [revealed, taken]);
        assert!(matches!(&changes[4], ChangeKind::ToDeck { cards, pos: DeckPos::Pool } if cards.len() == 6));
        assert_eq!(changes[5], ChangeKind::Shuffle { player: 0 });
        assert_eq!(in_hand(&s, BOSS), [boss]);
        assert_eq!(s.state().players[0].deck.size(), 45);
        assert_checks(&s);
    }

    #[test]
    fn you_may_take_none() {
        let mut s = played(&[BOSS, MAKUHITA, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING]);
        s.answer(&[]).unwrap();
        assert!(in_hand(&s, BOSS).is_empty());
        assert_eq!(s.state().players[0].deck.size(), 46);
        assert_checks(&s);
    }

    #[test]
    fn with_no_supporter_among_them_all_are_shuffled_in() {
        let s = played(&[MAKUHITA; 7]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].deck.size(), 46);
        assert_eq!(
            last_changes(&s)
                .last()
                .map(|c| matches!(c, ChangeKind::Move { .. })),
            Some(true)
        );
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }
}
