// Metang (TEF-114), Ability Metal Maker: "Once during your turn, you may look at the top 4 cards of your
// deck and attach any number of Basic Metal Energy cards you find there to your Pokémon in any way you
// like. Shuffle the other cards and put them on the bottom of your deck." Its attack, Beam, has no text.
// The Energy isn't attached from the hand (2024-03-21, https://compendium.pokegym.net/ruling/1950/).

card! {
    name: "Metang",
    print: "TEF-114",
    review: Draft,
    ability: once_per_turn(look_at_top(
        4,
        basic_energy().of_type(Metal),
        any_number(),
        in_any_way(pokemon_in_play(Yours)),
        OnTheBottom,
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Put, Reason, Session};
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const BELDUM: &str = "CRI-59";
    const METANG: &str = "TEF-114";
    const MAKUHITA: &str = "MEG-72";
    const METAL: &str = "MEE-8";
    const FIRE: &str = "MEE-2";

    /// Metang Active and Makuhita Benched; Metal Maker used, seeing these 4 cards.
    fn seeing(deck: &[&str], seen: &[&str]) -> (Session<'static>, [Id; 2]) {
        let s = with_in_deck(BELDUM, &[MAKUHITA], &[METANG], deck);
        let on = [your_active(&s), benched(&s, 0)[0]];
        let card = in_hand(&s, METANG)[0];
        let mut s = s.with_card_put(card, Put::Evolved(on[0]));
        s.submit(Command::UseAbility { pokemon: on[0] }).unwrap();
        s.call(Outcome::Cards(prints(seen))).unwrap();
        (s, on)
    }

    #[test]
    fn any_number_of_basic_metal_energy_go_to_your_pokemon_in_any_way() {
        let (mut s, on) = seeing(&[METAL, METAL, METAL, FIRE], &[METAL, FIRE, METAL, METAL]);
        let (found, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((found.len(), min, max), (3, 0, 3));
        pick(&mut s, &found);
        for onto in [1, 0, 1] {
            assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 1));
            pick(&mut s, &[on[onto]]);
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(on.map(|id| prints_on(&s, id).len()), [1, 2]);
        // The Fire Energy alone on the bottom, in a known place; the deck isn't shuffled.
        let deck = &s.state().players[0].deck;
        assert_eq!((deck.size(), deck.bottom.len()), (43, 1));
        assert!(!last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
        let again = Command::UseAbility { pokemon: on[0] };
        assert_eq!(s.submit(again), Err(Reason::AbilityAlreadyUsed));
    }

    #[test]
    fn with_all_4_attached_none_goes_to_the_bottom() {
        let (mut s, on) = seeing(&[METAL; 4], &[METAL; 4]);
        let (found, ..) = asked(&s, ChoiceKind::Search);
        pick(&mut s, &found);
        (0..4).for_each(|_| pick(&mut s, &on[..1]));
        assert_eq!(prints_on(&s, on[0]), [METAL; 4]);
        let deck = &s.state().players[0].deck;
        assert_eq!((deck.size(), deck.bottom.len()), (42, 0));
        assert_checks(&s);
    }

    #[test]
    fn with_no_metal_energy_among_them_nothing_is_asked() {
        let (s, on) = seeing(&[METAL, FIRE], &[FIRE, MAKUHITA, MAKUHITA, MAKUHITA]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(on.iter().all(|&id| attached_to(&s, id).is_empty()));
        assert_eq!(s.state().players[0].deck.bottom_groups, [4]);
        assert_checks(&s);
    }
}
