// Blaziken ex (JTG-24), Ability Seething Spirit: "Once during your turn, you may attach a Basic Energy card
// from your discard pile to 1 of your Pokémon."
// Attack Smolder-sault {R}{C}, 200: "During your next turn, this Pokémon can't attack."

card! {
    name: "Blaziken ex",
    print: "JTG-24",
    review: Draft,
    ability: once_per_turn(attach(
        Discard,
        basic_energy(),
        exactly(1),
        all_on_1(pokemon_in_play(Yours)),
    )),
    attack "Smolder-sault": this_pokemon_cant_attack_next_turn(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Locked, Pause, Reason};
    use crate::game::action::ChangeKind;

    const BLAZIKEN_EX: [&str; 3] = ["DRI-40", "JTG-23", "JTG-24"];
    const MAKUHITA: &str = "MEG-72";
    const FIRE: &str = "MEE-2";
    const WATER: &str = "MEE-3";
    const MIST: &str = "TEF-161"; // Special Energy

    #[test]
    fn attaches_any_basic_energy_to_any_of_your_pokemon_once_a_turn() {
        let discarded = [MIST, FIRE, WATER];
        let (mut s, pile) = with_discard_pile(&BLAZIKEN_EX, &[&[MAKUHITA]], &[], &discarded);
        let pokemon = your_active(&s);
        s.submit(Command::UseAbility { pokemon }).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (pile[1..].to_vec(), 1, 1));
        pick(&mut s, &[pile[2]]);
        let on = benched(&s, 0)[0];
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![pokemon, on], 1, 1));
        pick(&mut s, &[on]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, on), [pile[2]]);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon }),
            Err(Reason::AbilityAlreadyUsed)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_energy_in_the_discard_pile_it_cannot_be_used() {
        let (mut s, _) = with_discard_pile(&BLAZIKEN_EX, &[], &[], &[MIST]);
        let pokemon = your_active(&s);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon }),
            Err(Reason::WouldHaveNoEffect)
        );
    }

    #[test]
    fn after_smolder_sault_it_cant_attack_during_your_next_turn() {
        let (mut s, _) = with_discard_pile(&BLAZIKEN_EX, &[], &[FIRE], &[WATER]);
        let pokemon = your_active(&s);
        s.submit(Command::UseAbility { pokemon }).unwrap();
        answer_only_choices(&mut s);
        let card = in_hand(&s, FIRE)[0];
        s.submit(Command::AttachEnergy { card, onto: pokemon }).unwrap();
        let target = opponents_active(&s);
        let damage = ChangeKind::Damage {
            pokemon: target,
            amount: 200,
        };
        s.submit(Command::Attack { attack: 0 }).unwrap();
        let hit = |n: &crate::game::record::Node| n.action.changes.iter().any(|c| c.kind == damage);
        assert!(s.record().nodes.iter().any(hit));
        assert_eq!(s.lockouts(0).pokemon, [(pokemon, Locked::AnyAttack)]);
        assert_checks(&s);
    }
}
