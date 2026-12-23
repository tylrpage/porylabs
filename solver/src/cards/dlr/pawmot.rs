// Pawmot (DLR-39), Ability Generator's Touch: "Once during your turn, you may use this Ability. Attach a
// Basic Lightning Energy card from your discard pile to 1 of your Pokémon." Its attack, Electric Punch,
// has no text.

card! {
    name: "Pawmot",
    print: "DLR-39",
    review: Draft,
    ability: once_per_turn(attach(
        Discard,
        basic_energy().of_type(Lightning),
        exactly(1),
        all_on_1(pokemon_in_play(Yours)),
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason};

    const PAWMOT: [&str; 3] = ["DLR-37", "DLR-38", "DLR-39"];
    const MAKUHITA: &str = "MEG-72";
    const LIGHTNING: &str = "MEE-4";
    const FIRE: &str = "MEE-2";

    #[test]
    fn attaches_a_basic_lightning_energy_to_any_of_your_pokemon_once_a_turn() {
        let discarded = [LIGHTNING, FIRE, LIGHTNING];
        let (mut s, pile) = with_discard_pile(&PAWMOT, &[&[MAKUHITA]], &[], &discarded);
        let pokemon = your_active(&s);
        s.submit(Command::UseAbility { pokemon }).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (vec![pile[0]], 1, 1));
        answer_only(&mut s);
        // Itself too.
        assert_eq!(
            asked(&s, ChoiceKind::InPlay),
            (vec![pokemon, benched(&s, 0)[0]], 1, 1)
        );
        pick(&mut s, &[pokemon]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, pokemon), [pile[0]]);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon }),
            Err(Reason::AbilityAlreadyUsed)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_lightning_energy_in_the_discard_pile_it_cannot_be_used() {
        let (mut s, _) = with_discard_pile(&PAWMOT, &[], &[], &[FIRE]);
        let pokemon = your_active(&s);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon }),
            Err(Reason::WouldHaveNoEffect)
        );
    }
}
