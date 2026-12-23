// Sigilyph (WHT-38), Attack Reflect {C}: "During your opponent's next turn, this Pokémon takes 40 less
// damage from attacks (after applying Weakness and Resistance)."
// Attack Telekinesis {P}{C}{C}: "This attack does 70 damage to 1 of your opponent's Pokémon. This
// attack's damage isn't affected by Weakness or Resistance."

card! {
    name: "Sigilyph",
    print: "WHT-38",
    review: Draft,
    attack "Reflect": during_opponents_next_turn(damage_taken(-40)),
    attack "Telekinesis": not_affected_by_weakness_or_resistance()
        .then(damage_to(70, choose(1, pokemon_in_play(Opponents)))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Session};
    use crate::game::action::ChangeKind;

    const SIGILYPH: &str = "WHT-38"; // 120 HP
    const MAKUHITA: &str = "MEG-72"; // Weakness Psychic
    const KANGASKHAN_EX: &str = "MEG-104";
    const FEZANDIPITI_EX: &str = "ASC-142"; // Cruel Arrow {C}{C}{C}: 100
    const PSYCHIC: &str = "MEE-5";

    fn ready(theirs: &[&str]) -> Session<'static> {
        let yours = [SIGILYPH, PSYCHIC, PSYCHIC, PSYCHIC];
        let s = facing_going_second(&yours, 0, theirs, 1);
        with_on_active(&s, 0, &yours[1..])
    }

    #[test]
    fn telekinesis_does_70_to_the_active_or_a_benched_pokemon_whatever_its_weakness() {
        for active in [true, false] {
            let mut s = ready(&[MAKUHITA, MAKUHITA]);
            let on = if active {
                opponents_active(&s)
            } else {
                benched(&s, 1)[0]
            };
            assert_eq!(
                attack_choosing(&mut s, 1, &[on]),
                [ChangeKind::Damage {
                    pokemon: on,
                    amount: 70
                }]
            );
            assert_checks(&s);
        }
    }

    #[test]
    fn after_reflect_it_takes_40_less_on_the_opponents_next_turn() {
        let theirs = [FEZANDIPITI_EX, KANGASKHAN_EX, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = with_on_active(&ready(&theirs), 1, &theirs[2..]);
        let sigilyph = s.state().players[0].active.as_ref().unwrap().stack[0];
        attack(&mut s, 0);
        while !matches!(s.pause(), crate::engine::Pause::Commands(1)) {
            s.roll().unwrap();
        }
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        answer_only_choices(&mut s);
        let hit = ChangeKind::Damage {
            pokemon: sigilyph,
            amount: 60,
        };
        assert_eq!(s.record().nodes[at].action.changes[0].kind, hit);
    }
}
