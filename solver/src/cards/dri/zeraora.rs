// Zeraora (DRI-78), Attack Thunder Raid {L}{L}{L}: "Discard all Energy from this Pokémon, and this
// attack does 210 damage to 1 of your opponent's Benched Pokémon ex. (Don't apply Weakness and
// Resistance for Benched Pokémon.)" Its other attack, Scratch {C}, 20, has no text.
// The Energy is discarded after the damage (2024-07-11,
// https://compendium.pokegym.net/ruling/2002/).

card! {
    name: "Zeraora",
    print: "DRI-78",
    review: Draft,
    attack "Thunder Raid": damage_to(210, choose(1, benched_pokemon(Opponents)).that(pokemon().ex()))
        .then(leaves_play(attached(energy(), all(), this_pokemon()), Discard)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::Session;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const ZERAORA: &str = "DRI-78";
    const LIGHTNING: &str = "MEE-4";
    const MAKUHITA: &str = "MEG-72";
    const FEZANDIPITI_EX: &str = "ASC-142"; // 210 HP
    const AIR_BALLOON: &str = "ASC-181";
    const THUNDER_RAID: u8 = 1;

    fn ready(theirs: &[&str]) -> Session<'static> {
        let yours = [ZERAORA, LIGHTNING, LIGHTNING, LIGHTNING, AIR_BALLOON];
        let s = facing_going_second(&yours, 0, theirs, theirs.len() - 1);
        with_on_active(&s, 0, &yours[1..])
    }

    #[test]
    fn it_does_210_to_a_benched_pokemon_ex_then_discards_all_its_energy() {
        let mut s = ready(&[MAKUHITA, MAKUHITA, FEZANDIPITI_EX]);
        let ex = benched(&s, 1)[1];
        let attached = s.state().players[0].active.as_ref().unwrap().attached.clone();
        assert_eq!(
            attack_choosing(&mut s, THUNDER_RAID, &[ex]),
            [
                ChangeKind::Damage {
                    pokemon: ex,
                    amount: 210
                },
                ChangeKind::Move {
                    cards: attached[..3].to_vec(),
                    to: Loc {
                        zone: Zone::Discard,
                        player: None
                    }
                },
            ]
        );
        // The Tool stays.
        let zeraora = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(zeraora.attached, attached[3..]);
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_pokemon_ex_it_still_discards_the_energy() {
        let mut s = ready(&[FEZANDIPITI_EX, MAKUHITA]);
        let attached = s.state().players[0].active.as_ref().unwrap().attached.clone();
        attack(&mut s, THUNDER_RAID);
        assert_eq!(s.state().players[0].discard, attached[..3]);
        assert_checks(&s);
    }
}
