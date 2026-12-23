// Prism Energy (ASC-216): "As long as this card is attached to a Pokémon, it provides {C} Energy.
// If this card is attached to a Basic Pokémon, this card provides every type of Energy but
// provides only 1 Energy at a time."

card! {
    name: "Prism Energy",
    print: "ASC-216",
    review: Draft,
    energy: vec![provides(Colorless), provides_every_type(1).when(basic_pokemon())],
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};

    const PRISM: &str = "ASC-216";
    const MIST: &str = "TEF-161";
    const TANGELA: &str = "TWM-1"; // Basic, Vine Slap {G}{C}
    const MAKUHITA: &str = "MEG-72"; // Basic, Corkscrew Punch {F}, Confront {F}{F}
    const HARIYAMA: &str = "MEG-73"; // Stage 1

    fn verdict(s: &crate::engine::Session, attack: u8) -> Option<Result<(), Reason>> {
        let all = s.legal_commands();
        let mut all = all.into_iter();
        all.find(|(c, _)| *c == Command::Attack { attack })
            .map(|(_, v)| v)
    }

    #[test]
    fn on_a_basic_pokemon_it_pays_one_symbol_of_any_type() {
        let s = with_attached(MAKUHITA, &[], &[PRISM]);
        assert_eq!(verdict(&s, 0), Some(Ok(())));
        assert_eq!(verdict(&s, 1), Some(Err(Reason::AttackCostNotMet)));
        assert_checks(&s);
        let s = with_attached(TANGELA, &[], &[PRISM, MIST]);
        assert_eq!(verdict(&s, 1), Some(Ok(())));
    }

    #[test]
    fn once_its_pokemon_evolves_it_provides_colorless() {
        let units = |holder| {
            let card = |print| cards().of_print(print).unwrap();
            crate::cards::energy_provided(card(PRISM), card(holder))
        };
        assert!(units(MAKUHITA)[0].counts_for("Water"));
        assert_eq!(units(MAKUHITA).len(), 1);
        assert_eq!(
            units(HARIYAMA),
            [crate::cards::Unit(vec![crate::cards::dsl::Colorless])]
        );
    }
}
