// Explorer's Guidance (PRE-107): "Look at the top 6 cards of your deck and put 2 of them into your
// hand. Discard the other cards."
// Cards of any kind must be taken (2013-08-15, of Computer Search,
// https://compendium.pokegym.net/ruling/968/), all there are when the deck has fewer (2024-05-23, of
// Recon Directive, https://compendium.pokegym.net/ruling/1976/).

card! {
    name: "Explorer's Guidance",
    print: "PRE-107",
    review: Draft,
    supporter: look_at_top(6, any_card(), exactly(2), Hand, Discarded),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Pick, Session};
    use crate::game::action::ChangeKind;

    const EXPLORER: &str = "PRE-107";
    const MAKUHITA: &str = "MEG-72";
    const BOSS: &str = "ASC-183";
    const FIGHTING: &str = "MEE-14";

    /// Explorer's Guidance played with `left` cards in the deck, 1 of them Boss's Orders.
    fn played(left: u32) -> Session<'static> {
        let deck = vec![
            (MAKUHITA.into(), 1),
            (EXPLORER.into(), 1),
            (BOSS.into(), 1),
            (FIGHTING.into(), 11 + left),
        ];
        let hand = [
            MAKUHITA, EXPLORER, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        assert_eq!(s.state().players[0].deck.size(), left);
        let card = in_hand(&s, EXPLORER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s
    }

    #[test]
    fn two_of_the_top_6_go_to_your_hand_and_the_others_are_discarded() {
        let mut s = played(8);
        s.call(Outcome::Cards(prints(&[
            BOSS, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ])))
        .unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!((choice.min, choice.max), (2, 2));
        let boss = |p: &&Pick| matches!(p, Pick::Card(id) if s.state().print_of(*id) == Some(BOSS));
        let one = choice.options.iter().find(boss).unwrap().clone();
        let other = choice.options.iter().find(|p| **p != one).unwrap().clone();
        s.answer(&[one, other]).unwrap();
        let me = &s.state().players[0];
        assert_eq!(in_hand(&s, BOSS).len(), 1);
        // The 4 others, and the Supporter.
        assert_eq!((me.deck.size(), me.discard.len()), (2, 5));
        assert!(!last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn with_2_cards_left_both_go_to_your_hand() {
        let mut s = played(2);
        s.roll().unwrap();
        answer_only(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        let me = &s.state().players[0];
        assert_eq!(
            (in_hand(&s, BOSS).len(), me.deck.size(), me.discard.len()),
            (1, 0, 1)
        );
        assert_checks(&s);
    }
}
