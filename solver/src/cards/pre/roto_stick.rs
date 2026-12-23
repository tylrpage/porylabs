// Roto-Stick (PRE-127): "Look at the top 4 cards of your deck. You may reveal any number of Supporter
// cards you find there and put them into your hand. Shuffle the other cards back into your deck."
// The deck is shuffled after all 4 are taken too (2026-06-04 and 2026-07-09,
// https://compendium.pokegym.net/ruling/2377/).

card! {
    name: "Roto-Stick",
    print: "PRE-127",
    review: Draft,
    item: look_at_top(4, supporter(), any_number(), Hand, ShuffledIn).reveal(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Session};
    use crate::game::action::ChangeKind;

    const ROTO_STICK: &str = "PRE-127";
    const MAKUHITA: &str = "MEG-72";
    const BOSS: &str = "ASC-183";
    const LILLIE: &str = "ASC-192";
    const FIGHTING: &str = "MEE-14";

    fn played(seen: &[&str]) -> Session<'static> {
        let deck = vec![
            (MAKUHITA.into(), 1),
            (ROTO_STICK.into(), 1),
            (BOSS.into(), 2),
            (LILLIE.into(), 2),
            (FIGHTING.into(), 54),
        ];
        let hand = [
            MAKUHITA, ROTO_STICK, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, ROTO_STICK)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.call(Outcome::Cards(prints(seen))).unwrap();
        s
    }

    #[test]
    fn all_4_supporters_may_be_taken_and_the_deck_is_still_shuffled() {
        let mut s = played(&[BOSS, BOSS, LILLIE, LILLIE]);
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!((choice.options.len(), choice.min, choice.max), (4, 0, 4));
        s.answer(&choice.options).unwrap();
        assert_eq!((in_hand(&s, BOSS).len(), in_hand(&s, LILLIE).len()), (2, 2));
        assert_eq!(s.state().players[0].deck.size(), 42);
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn any_fewer_may_be_taken() {
        let mut s = played(&[BOSS, LILLIE, FIGHTING, FIGHTING]);
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        s.answer(&choice.options[..1]).unwrap();
        assert_eq!(in_hand(&s, BOSS).len() + in_hand(&s, LILLIE).len(), 1);
        assert_eq!(s.state().players[0].deck.size(), 45);
        assert_checks(&s);
    }
}
