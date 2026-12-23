// Eelektrik (ASC-60), Ability Dynamotor: "Once during your turn, you may attach a Basic Lightning Energy
// card from your discard pile to 1 of your Benched Pokémon." Its attack, Electric Ball, has no text.

card! {
    name: "Eelektrik",
    print: "ASC-60",
    review: Draft,
    ability: once_per_turn(attach(
        Discard,
        basic_energy().of_type(Lightning),
        exactly(1),
        all_on_1(benched_pokemon(Yours)),
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason};

    const TYNAMO: &str = "ASC-59";
    const EELEKTRIK: &str = "ASC-60";
    const MAKUHITA: &str = "MEG-72";
    const LIGHTNING: &str = "MEE-4";
    const FIRE: &str = "MEE-2";

    #[test]
    fn each_eelektrik_attaches_a_basic_lightning_energy_to_a_benched_pokemon_once_a_turn() {
        // "Once during your turn" is for each one (TPCi Rules Team, 2026-01-22,
        // https://compendium.pokegym.net/ruling/2284/).
        let bench: [&[&str]; 2] = [&[TYNAMO, EELEKTRIK], &[MAKUHITA]];
        let discarded = [FIRE, LIGHTNING, LIGHTNING];
        let (mut s, pile) = with_discard_pile(&[TYNAMO, EELEKTRIK], &bench, &[], &discarded);
        let (active, on) = (your_active(&s), benched(&s, 0));
        s.submit(Command::UseAbility { pokemon: active }).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (vec![pile[1]], 1, 1));
        answer_only(&mut s);
        // A Pokémon of any type, on the Bench only.
        assert_eq!(asked(&s, ChoiceKind::Benched), (on.clone(), 1, 1));
        pick(&mut s, &[on[1]]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: active }),
            Err(Reason::AbilityAlreadyUsed)
        );
        s.submit(Command::UseAbility { pokemon: on[0] }).unwrap();
        answer_only(&mut s);
        pick(&mut s, &[on[1]]);
        assert_eq!(attached_to(&s, on[1]), pile[1..]);
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_pokemon_or_no_basic_lightning_energy_it_cannot_be_used() {
        for (bench, discarded) in [(&[][..], LIGHTNING), (&[&[MAKUHITA][..]][..], FIRE)] {
            let (mut s, _) = with_discard_pile(&[TYNAMO, EELEKTRIK], bench, &[], &[discarded]);
            let pokemon = your_active(&s);
            assert_eq!(
                s.submit(Command::UseAbility { pokemon }),
                Err(Reason::WouldHaveNoEffect)
            );
        }
    }
}
