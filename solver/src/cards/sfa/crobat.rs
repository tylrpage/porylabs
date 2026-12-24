// Crobat (SFA-29), Ability Shadowy Envoy: "Once during your turn, if you played Janine's Secret Art from
// your hand this turn, you may draw cards until you have 8 cards in your hand."
// Attack Poison Fang {D}{C}, damage 120: "Your opponent's Active Pokémon is now Poisoned. During Pokémon
// Checkup, put 2 damage counters on that Pokémon instead of 1." Not supported: no word puts more damage
// counters on a Poisoned Pokémon.

card! {
    name: "Crobat",
    print: "SFA-29",
    review: Draft,
    ability: once_per_turn(
        provided(you_played_this_turn(supporter().named("Janine's Secret Art"))).then(draw_until(8)),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};

    const CROBAT: [&str; 3] = ["SFA-27", "SFA-28", "SFA-29"];
    const JANINE: &str = "PRE-112";
    const LILLIE: &str = "MEG-119"; // "Shuffle your hand into your deck. Then, draw 6 cards."
    const MAKUHITA: &str = "MEG-72";

    /// Crobat Active and another Benched, with these in the hand and 6 cards that are nothing here.
    fn board(hand: &[&str]) -> Session<'static> {
        with_discard_pile(&CROBAT, &[&CROBAT], hand, &[]).0
    }

    fn play(s: &mut Session, print: &str) {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        settle(s);
    }

    fn settle(s: &mut Session) {
        loop {
            match s.pause().clone() {
                Pause::Commands(0) => return,
                Pause::Choice(choice) => s.answer(&choice.options[..choice.min as usize]).unwrap(),
                _ => s.roll().unwrap(),
            }
        }
    }

    #[test]
    fn after_janines_secret_art_each_crobat_draws_until_8_cards_are_in_hand() {
        let mut s = board(&[JANINE]);
        let (active, other) = (your_active(&s), benched(&s, 0)[0]);
        play(&mut s, JANINE);
        assert!(s.state().players[0].hand.len() < 8);
        s.submit(Command::UseAbility { pokemon: active }).unwrap();
        settle(&mut s);
        assert_eq!(s.state().players[0].hand.len(), 8);
        // Once for each of them, but there is nothing left to draw with 8 cards in hand.
        let again = Command::UseAbility { pokemon: active };
        assert_eq!(s.submit(again), Err(Reason::AbilityAlreadyUsed));
        let second = Command::UseAbility { pokemon: other };
        assert_eq!(s.submit(second), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn with_no_supporter_or_another_one_played_it_cannot_be_used() {
        let mut s = board(&[LILLIE, MAKUHITA]);
        let pokemon = your_active(&s);
        let used = |s: &mut Session| s.submit(Command::UseAbility { pokemon });
        assert_eq!(used(&mut s), Err(Reason::ConditionNotMet));
        play(&mut s, LILLIE);
        assert_eq!(used(&mut s), Err(Reason::ConditionNotMet));
    }

    #[test]
    fn it_was_played_this_turn_only() {
        let mut s = board(&[JANINE]);
        let pokemon = your_active(&s);
        play(&mut s, JANINE);
        next_turn(&mut s, MAKUHITA);
        let used = s.submit(Command::UseAbility { pokemon });
        assert_eq!(used, Err(Reason::ConditionNotMet));
    }
}
