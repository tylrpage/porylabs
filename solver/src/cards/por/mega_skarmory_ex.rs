// Mega Skarmory ex (POR-55), Attack Sonic Ripper {M}{M}{C}: "Shuffle all Energy attached to this
// Pokémon into your deck, and this attack does 220 damage to 1 of your opponent's Pokémon. (Don't
// apply Weakness and Resistance for Benched Pokémon.)"
// The Energy leaves after the damage (2024-07-11, https://compendium.pokegym.net/ruling/2002/).

card! {
    name: "Mega Skarmory ex",
    print: "POR-55",
    review: Draft,
    attack "Sonic Ripper": damage_to(220, choose(1, pokemon_in_play(Opponents)))
        .then(leaves_play(attached(energy(), all(), this_pokemon()), Deck)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::action::{ChangeKind, DeckPos};

    const SKARMORY: &str = "POR-55";
    const METAL: &str = "MEE-8";
    const MAKUHITA: &str = "MEG-72";
    const FEZANDIPITI_EX: &str = "ASC-142"; // 210 HP

    #[test]
    fn it_does_220_to_the_pokemon_chosen_then_shuffles_all_its_energy_into_the_deck() {
        for (at, print) in [(0, MAKUHITA), (1, FEZANDIPITI_EX)] {
            let yours = [SKARMORY, METAL, METAL, METAL];
            let s = facing_going_second(&yours, 0, &[MAKUHITA, FEZANDIPITI_EX], 1);
            let mut s = with_on_active(&s, 0, &yours[1..]);
            let target = [opponents_active(&s), benched(&s, 1)[0]][at];
            assert_eq!(s.state().print_of(target), Some(print));
            let cards = s.state().players[0].active.as_ref().unwrap().attached.clone();
            assert_eq!(
                attack_choosing(&mut s, 0, &[target]),
                [
                    ChangeKind::Damage {
                        pokemon: target,
                        amount: 220
                    },
                    ChangeKind::ToDeck {
                        cards,
                        pos: DeckPos::Pool
                    },
                    ChangeKind::Shuffle { player: 0 },
                ]
            );
            assert_checks(&s);
        }
    }
}
