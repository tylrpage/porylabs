// Magnetic Metal Energy (CRI-85): "As long as this card is attached to a Pokémon, it provides {M}
// Energy. The {M} Pokémon this card is attached to has no Retreat Cost."

card! {
    name: "Magnetic Metal Energy",
    print: "CRI-85",
    review: Draft,
    energy: provides(Metal),
    continuous: retreat_cost(set(&[])).when_holder(pokemon().of_type(Metal)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::continuous::retreat_cost;
    use crate::engine::{Command, Pause, Reason};

    const MAGNETIC: &str = "CRI-85";
    const GENESECT: &str = "SFA-40"; // Metal, Magnetic Blast {M}{C}{C}, Retreat Cost 1
    const ONIX: &str = "MEG-70"; // Fighting, Retreat Cost 4
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn verdict(s: &crate::engine::Session, command: &Command) -> Option<Result<(), Reason>> {
        let all = s.legal_commands();
        all.into_iter().find(|(c, _)| c == command).map(|(_, v)| v)
    }

    #[test]
    fn it_provides_metal() {
        let blast = Command::Attack { attack: 0 };
        let with = with_attached(GENESECT, &[], &[FIGHTING, FIGHTING, MAGNETIC]);
        assert_eq!(verdict(&with, &blast), Some(Ok(())));
        let without = with_attached(GENESECT, &[], &[FIGHTING, FIGHTING, FIGHTING]);
        assert_eq!(verdict(&without, &blast), Some(Err(Reason::AttackCostNotMet)));
        assert_checks(&with);
    }

    #[test]
    fn the_metal_pokemon_it_is_attached_to_has_no_retreat_cost() {
        let mut s = with_attached(GENESECT, &[MAKUHITA], &[MAGNETIC]);
        assert_eq!(retreat_cost(&s, 0), 0);
        let to = s.state().players[0].bench[0].stack[0];
        s.submit(Command::Retreat { to }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0)); // nothing to pay
        assert!(s.state().players[0].discard.is_empty());
        assert_checks(&s);
    }

    #[test]
    fn a_pokemon_of_another_type_keeps_its_retreat_cost() {
        let s = with_attached(ONIX, &[MAKUHITA], &[MAGNETIC]);
        assert_eq!(retreat_cost(&s, 0), 4);
        assert_checks(&s);
    }
}
