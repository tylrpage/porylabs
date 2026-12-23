// Kommo-o (DLR-75), Ability Beat Scales: "Once during your turn, you may use this Ability. Look at the top
// 6 cards of your deck and attach any number of Basic Energy cards you find there to your Dragon Pokémon in
// any way you like. Shuffle the other cards back into your deck." Its attack, Hammer In, has no text.

card! {
    name: "Kommo-o",
    print: "DLR-75",
    review: Draft,
    ability: once_per_turn(look_at_top(
        6,
        basic_energy(),
        any_number(),
        in_any_way(pokemon_in_play(Yours)).that(pokemon().of_type(Dragon)),
        ShuffledIn,
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Put, Session};
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const JANGMO_O: &str = "30C-110";
    const HAKAMO_O: &str = "30C-111";
    const KOMMO_O: &str = "DLR-75";
    const DREEPY: &str = "ASC-158"; // Dragon
    const MAKUHITA: &str = "MEG-72";
    const LIGHTNING: &str = "MEE-4";
    const FIGHTING: &str = "MEE-14";
    const MIST: &str = "TEF-161";

    /// Kommo-o Active, Makuhita and Dreepy Benched; Beat Scales used, seeing these cards.
    fn seeing(deck: &[&str], seen: &[&str]) -> (Session<'static>, [Id; 2]) {
        let mut s = with_in_deck(JANGMO_O, &[MAKUHITA, DREEPY], &[HAKAMO_O, KOMMO_O], deck);
        let pokemon = your_active(&s);
        for print in [HAKAMO_O, KOMMO_O] {
            let card = in_hand(&s, print)[0];
            s = s.with_card_put(card, Put::Evolved(pokemon));
        }
        let dreepy = benched(&s, 0)[1];
        s.submit(Command::UseAbility { pokemon }).unwrap();
        s.call(Outcome::Cards(prints(seen))).unwrap();
        (s, [pokemon, dreepy])
    }

    #[test]
    fn any_number_of_basic_energy_go_to_your_dragon_pokemon_and_the_others_are_shuffled_in() {
        let deck = [LIGHTNING, FIGHTING, FIGHTING, MIST];
        let seen = [LIGHTNING, FIGHTING, MIST, FIGHTING, MAKUHITA, MAKUHITA];
        let (mut s, dragons) = seeing(&deck, &seen);
        let (found, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((found.len(), min, max), (3, 0, 3));
        // One is left.
        pick(&mut s, &found[..2]);
        for onto in dragons {
            // Not Makuhita.
            assert_eq!(asked(&s, ChoiceKind::InPlay), (dragons.to_vec(), 1, 1));
            pick(&mut s, &[onto]);
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            dragons.map(|id| prints_on(&s, id)),
            [vec![LIGHTNING], vec![FIGHTING]]
        );
        let deck = &s.state().players[0].deck;
        assert_eq!((deck.size(), deck.bottom.len()), (44, 0));
        assert_eq!(last_changes(&s).last(), Some(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_energy_among_them_they_are_shuffled_in() {
        let (s, dragons) = seeing(&[MIST], &[MIST, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(dragons.iter().all(|&id| attached_to(&s, id).is_empty()));
        assert_eq!(last_changes(&s).last(), Some(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }
}
