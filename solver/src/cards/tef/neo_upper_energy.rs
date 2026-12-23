// Neo Upper Energy (TEF-162), ACE SPEC: "As long as this card is attached to a Pokémon, it provides
// {C} Energy. If this card is attached to a Stage 2 Pokémon, this card provides every type of
// Energy but provides only 2 Energy at a time."

card! {
    name: "Neo Upper Energy",
    print: "TEF-162",
    review: Draft,
    energy: vec![provides(Colorless), provides_every_type(2).when(pokemon().of_stage(Stage2))],
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;

    const NEO_UPPER: &str = "TEF-162";

    fn units(holder: &str) -> Vec<crate::cards::Unit> {
        let card = |print| cards().of_print(print).unwrap();
        crate::cards::energy_provided(card(NEO_UPPER), card(holder))
    }

    #[test]
    fn on_a_stage_2_pokemon_it_provides_2_of_any_types() {
        let two = units("ASC-160"); // Dragapult ex
        assert_eq!(two.len(), 2);
        let cost = |symbols: [&str; 2]| symbols.map(String::from);
        assert!(crate::cards::pays_cost(&two, &cost(["Fire", "Psychic"])));
        assert!(crate::cards::pays_cost(&two, &cost(["Water", "Water"])));
    }

    #[test]
    fn on_a_basic_or_a_stage_1_pokemon_it_provides_one_colorless() {
        for holder in ["ASC-158", "ASC-159"] {
            assert_eq!(
                units(holder),
                [crate::cards::Unit(vec![crate::cards::dsl::Colorless])]
            );
        }
    }
}
