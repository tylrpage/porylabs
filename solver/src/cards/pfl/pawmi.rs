// Pawmi (PFL-32), Attack Growl {L}: "During your opponent's next turn, attacks used by the Defending
// Pokémon do 30 less damage (before applying Weakness and Resistance)."
// Its other attack, Tiny Charge, has no text. It names no Pokémon the damage is done to, so it takes
// 30 from damage to a Benched Pokémon and from damage the attacker does to itself too (Moonblast:
// TPCi Rules Team, 2023-03-30, https://compendium.pokegym.net/ruling/1822/).

card! {
    name: "Pawmi",
    print: "PFL-32",
    review: Draft,
    attack "Growl": during_opponents_next_turn(damage_done(-30)).on_the_defending_pokemon(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};
    use crate::game::action::ChangeKind;

    const PAWMI: &str = "PFL-32"; // 60 HP
    const FEZANDIPITI_EX: &str = "ASC-142"; // Cruel Arrow {C}{C}{C}: 100 to 1 of your opponent's Pokémon
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73"; // Wild Press {F}{F}{F}: 210, and 70 to itself
    const LIGHTNING: &str = "MEE-4";
    const FIGHTING: &str = "MEE-14";

    /// You go first; on their turn 1 Pawmi uses Growl on your Active, which has `yours` on it.
    fn after_growl(active: &'static str, yours: &[&'static str]) -> Session<'static> {
        let hand: Vec<&str> = [active].iter().chain(yours).copied().collect();
        let s = facing(&hand, 0, &[PAWMI, MAKUHITA, LIGHTNING], 1);
        let s = with_on_active(&s, 0, yours);
        let mut s = with_on_active(&s, 1, &[LIGHTNING]);
        s.submit(Command::EndTurn).unwrap();
        s.roll().unwrap();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        while !matches!(s.pause(), Pause::Commands(0)) {
            s.roll().unwrap();
        }
        s
    }

    #[test]
    fn after_growl_damage_to_a_benched_pokemon_is_30_less() {
        let mut s = after_growl(FEZANDIPITI_EX, &[FIGHTING; 3]);
        let on = benched(&s, 1)[0];
        let hit = ChangeKind::Damage {
            pokemon: on,
            amount: 70,
        };
        assert_eq!(attack_choosing(&mut s, 0, &[on]), [hit]);
        assert_checks(&s);
    }

    #[test]
    fn after_growl_damage_the_attacker_does_to_itself_is_30_less() {
        // (210 − 30) × 2 for Pawmi's Weakness; 70 − 30 to itself.
        let mut s = after_growl(MAKUHITA, &[HARIYAMA, FIGHTING, FIGHTING, FIGHTING]);
        let (hariyama, theirs) = (
            s.state().players[0].active.as_ref().unwrap().stack[0],
            opponents_active(&s),
        );
        let damage = |pokemon, amount| ChangeKind::Damage { pokemon, amount };
        assert_eq!(attack(&mut s, 0), [damage(theirs, 360), damage(hariyama, 40)]);
        assert_checks(&s);
    }
}
