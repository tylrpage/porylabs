// Tatsugiri (TWM-131), Ability Attract Customers: "Once during your turn, if this Pokémon is in the
// Active Spot, you may look at the top 6 cards of your deck, reveal a Supporter card you find there,
// and put it into your hand. Shuffle the other cards back into your deck." Its attack, Surf, has no
// text.
// It may take none, though it finds one: only its player sees the cards, as in a search for a card of
// a kind (2008-05-08, https://compendium.pokegym.net/ruling/903/).

card! {
    name: "Tatsugiri",
    print: "TWM-131",
    review: Draft,
    ability: once_per_turn(
        provided(this_pokemon_is_active())
            .then(look_at_top(6, supporter(), up_to(1), Hand, ShuffledIn).reveal())
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Reason};

    const TATSUGIRI: &str = "TWM-131";
    const MAKUHITA: &str = "MEG-72";
    const BOSS: &str = "ASC-183";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn while_active_you_take_a_supporter_among_the_top_6() {
        let deck = vec![(TATSUGIRI.into(), 1), (BOSS.into(), 1), (FIGHTING.into(), 58)];
        let hand = [
            TATSUGIRI, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::UseAbility { pokemon }).unwrap();
        s.call(Outcome::Cards(prints(&[
            FIGHTING, FIGHTING, BOSS, FIGHTING, FIGHTING, FIGHTING,
        ])))
        .unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!((choice.options.len(), choice.min, choice.max), (1, 0, 1));
        s.answer(&choice.options).unwrap();
        assert_eq!(in_hand(&s, BOSS).len(), 1);
        assert_eq!(s.state().players[0].deck.size(), 45);
        assert_checks(&s);
    }

    #[test]
    fn on_the_bench_it_cannot_be_used() {
        let s = facing(&[MAKUHITA, TATSUGIRI], 1, &[MAKUHITA], 0);
        let pokemon = benched(&s, 0)[0];
        let command = Command::UseAbility { pokemon };
        assert!(
            s.legal_commands()
                .contains(&(command, Err(Reason::ConditionNotMet)))
        );
    }
}
