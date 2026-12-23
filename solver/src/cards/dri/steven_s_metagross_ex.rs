// Steven's Metagross ex (DRI-145), Ability X-Boot: "Once during your turn, you may search your deck for a
// Basic Psychic Energy card, a Basic Metal Energy card, or 1 of each and attach them to your Psychic
// Pokémon and Metal Pokémon in any way you like. Then, shuffle your deck."
// Its attack Metal Stomp has no text.

card! {
    name: "Steven's Metagross ex",
    print: "DRI-145",
    review: Draft,
    ability: once_per_turn(
        attach(
            Deck,
            basic_energy().of_type(Psychic).or(basic_energy().of_type(Metal)),
            up_to(2),
            in_any_way(pokemon_in_play(Yours)).that(pokemon().of_type(Psychic).or(pokemon().of_type(Metal))),
        )
        .of_different_types()
        .then(shuffle_deck()),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, DeckPos};

    const METAGROSS: [&str; 3] = ["DRI-143", "DRI-144", "DRI-145"]; // Metal
    const ABRA: &str = "MEG-54"; // Psychic
    const MAKUHITA: &str = "MEG-72"; // Fighting
    const PSYCHIC: &str = "MEE-5";
    const METAL: &str = "MEE-8";
    const FIRE: &str = "MEE-2";

    /// X-Boot used by the Active, Abra and Makuhita on the Bench, `deck` put back into the deck.
    fn used(deck: &[&str]) -> Session<'static> {
        let bench: [&[&str]; 2] = [&[ABRA], &[MAKUHITA]];
        let (s, pile) = with_discard_pile(&METAGROSS, &bench, &[], deck);
        let into = ChangeKind::ToDeck {
            cards: pile,
            pos: DeckPos::Top,
        };
        let mut s = with_changes(&s, vec![into, ChangeKind::Shuffle { player: 0 }]);
        let pokemon = your_active(&s);
        s.submit(Command::UseAbility { pokemon }).unwrap();
        s
    }

    fn may_get(s: &Session) -> [Id; 2] {
        [your_active(s), benched(s, 0)[0]]
    }

    #[test]
    fn one_of_each_goes_to_your_psychic_and_metal_pokemon_in_any_way() {
        for first in [0, 1] {
            for second in [0, 1] {
                let mut s = used(&[PSYCHIC, PSYCHIC, METAL, FIRE]);
                let cards = [PSYCHIC, PSYCHIC, METAL].map(String::from).to_vec();
                assert_eq!(may_find(&s), (cards, 0, 2));
                find(&mut s, &[PSYCHIC, METAL]);
                let on = may_get(&s);
                for onto in [first, second] {
                    assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 1));
                    pick(&mut s, &[on[onto]]);
                }
                assert_eq!(s.pause(), &Pause::Commands(0));
                let on_active = [first, second].iter().filter(|&&i| i == 0).count();
                assert_eq!(attached_to(&s, on[0]).len(), on_active);
                assert_eq!(attached_to(&s, on[1]).len(), 2 - on_active);
                assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
                assert_checks(&s);
            }
        }
    }

    #[test]
    fn it_finds_1_of_a_type_and_that_one_is_attached() {
        for energy in [PSYCHIC, METAL] {
            let mut s = used(&[energy, energy]);
            let two = [Pick::Print(energy.into()), Pick::Print(energy.into())];
            assert!(s.answer(&two).is_err());
            find(&mut s, &[energy]);
            let abra = may_get(&s)[1];
            pick(&mut s, &[abra]);
            assert_eq!(prints_on(&s, abra), [energy]);
            assert!(in_hand(&s, energy).is_empty());
            assert_checks(&s);
        }
    }

    #[test]
    fn it_may_find_nothing_and_is_used_once_a_turn() {
        let mut s = used(&[PSYCHIC]);
        find(&mut s, &[]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        let pokemon = your_active(&s);
        assert!(s.submit(Command::UseAbility { pokemon }).is_err());
        assert_checks(&s);
    }
}
