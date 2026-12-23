// Delibird (DLR-79), Ability Energizing Present: "Once during your turn, if this Pokémon is in the
// Active Spot, you may use this Ability. Look at the top 6 cards of your deck, reveal an Energy card
// you find there, and put it into your hand. Shuffle the other cards and put them on the bottom of your
// deck." Its attack, Beat, has no text.
// It may take none, though it finds one: only its player sees the cards, as in a search for a card of
// a kind (2008-05-08, https://compendium.pokegym.net/ruling/903/).

card! {
    name: "Delibird",
    print: "DLR-79",
    review: Draft,
    ability: once_per_turn(
        provided(this_pokemon_is_active())
            .then(look_at_top(6, energy(), up_to(1), Hand, OnTheBottom).reveal())
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Reason};
    use crate::game::action::ChangeKind;

    const DELIBIRD: &str = "DLR-79";
    const MAKUHITA: &str = "MEG-72";
    const BOSS: &str = "ASC-183";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn while_active_you_take_an_energy_among_the_top_6_and_the_others_go_to_the_bottom() {
        let deck = vec![
            (DELIBIRD.into(), 1),
            (BOSS.into(), 4),
            (MAKUHITA.into(), 40),
            (FIGHTING.into(), 15),
        ];
        let hand = [
            DELIBIRD, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[MAKUHITA; 6], MAKUHITA);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::UseAbility { pokemon }).unwrap();
        s.call(Outcome::Cards(prints(&[
            MAKUHITA, MAKUHITA, BOSS, BOSS, MAKUHITA, FIGHTING,
        ])))
        .unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!((choice.options.len(), choice.min, choice.max), (1, 0, 1));
        s.answer(&choice.options).unwrap();
        assert_eq!(in_hand(&s, FIGHTING).len(), 1);
        // One group of 5 in no known order, and no shuffle of the deck.
        let deck = &s.state().players[0].deck;
        assert_eq!((deck.size(), deck.count, &deck.bottom_groups), (45, 40, &vec![5]));
        assert!(!last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn on_the_bench_it_cannot_be_used() {
        let s = facing(&[MAKUHITA, DELIBIRD], 1, &[MAKUHITA], 0);
        let pokemon = benched(&s, 0)[0];
        let command = Command::UseAbility { pokemon };
        assert!(
            s.legal_commands()
                .contains(&(command, Err(Reason::ConditionNotMet)))
        );
    }
}
