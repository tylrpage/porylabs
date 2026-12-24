// May Discard Item (TEST-74), test-only: "Draw a card. You may discard a Basic Energy card from your
// hand. If you do, draw 2 cards." An optional step of a Trainer (#310). No Trainer in Standard has one the
// engine can run yet (cards.json, "you may" with "If you do" in a Trainer's rules, 2026-12-23: only
// Scramble Switch SSP-186, which moves Energy).

card! {
    name: "May Discard Item",
    print: "TEST-74",
    review: Draft,
    item: draw(1).then(you_may(discard(Hand, 1).of(basic_energy())).if_you_do(draw(2))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Pick, Session};

    const MAKUHITA: &str = "MEG-72";
    const PSYCHIC: &str = "MEE-5";

    /// The Item played, `drawn` drawn; the rest of the hand is Makuhita.
    fn played(drawn: &str) -> Session<'static> {
        let mut s = with_in_deck(MAKUHITA, &[], &[MAY_DISCARD_ITEM], &[PSYCHIC]);
        let card = in_hand(&s, MAY_DISCARD_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.call(Outcome::Cards(prints(&[drawn]))).unwrap();
        s
    }

    #[test]
    fn taken_it_discards_the_energy_and_draws_2() {
        let mut s = played(PSYCHIC);
        let energy = in_hand(&s, PSYCHIC);
        let hand = s.state().players[0].hand.len();
        s.answer(&[Pick::Count(0)]).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Discard), (energy.clone(), 1, 1));
        pick(&mut s, &energy);
        s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
        assert_eq!(s.state().players[0].hand.len(), hand + 1);
        assert!(s.state().players[0].discard.contains(&energy[0]));
        assert_checks(&s);
    }

    #[test]
    fn left_it_discards_and_draws_nothing_more() {
        let mut s = played(PSYCHIC);
        let hand = s.state().players[0].hand.clone();
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand, hand);
        assert_eq!(s.state().players[0].discard.len(), 1);
        assert_checks(&s);
    }

    /// "Up to 2" may be none in an attack, and then it wasn't done.
    #[test]
    #[should_panic = "the engine can't tell whether this was done"]
    fn if_you_do_takes_only_a_step_that_was_done_once_taken() {
        use crate::cards::dsl::{Hand, discard, draw, up_to, you_may};
        you_may(discard(Hand, up_to(2))).if_you_do(draw(2));
    }

    #[test]
    fn with_no_energy_to_discard_it_isnt_offered() {
        let s = played(MAKUHITA);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].discard.len(), 1);
        assert_checks(&s);
    }
}
