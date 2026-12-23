// Shaymin (DRI-10), Ability Flower Curtain: "Prevent all damage done to your Benched Pokémon that
// don't have a Rule Box by attacks from your opponent's Pokémon."
// Its attack, Smash Kick, has no text. It protects itself too while Benched, and still protects the
// others when the same attack does it enough damage to be Knocked Out (TPCi Rules Team, 2025-05-29,
// https://compendium.pokegym.net/ruling/2160/). Damage from its owner's own attacks isn't prevented
// (Sky Pillar: TPCi Rules Team, 2018-08-09, https://compendium.pokegym.net/ruling/563/), nor are
// damage counters, which aren't damage (2003-09-18, https://compendium.pokegym.net/ruling/320/).

card! {
    name: "Shaymin",
    print: "DRI-10",
    review: Draft,
    continuous: prevent_damage_from_attacks().to(your_benched_pokemon().that(pokemon().without_rule_box())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const SHAYMIN: &str = "DRI-10"; // 80 HP
    const FEZANDIPITI_EX: &str = "ASC-142"; // Cruel Arrow {C}{C}{C}: 100 to 1 of your opponent's Pokémon
    const EMOLGA: &str = "TWM-69"; // Sky Wave {C}: 10, and 10 to each Benched Pokémon
    const SKARMORY: &str = "DRI-142"; // Sonic Double {M}{M}{C}: 50 to 2 of your opponent's Pokémon
    const FLUTTER_MANE: &str = "PRE-43"; // Hex Hurl {P}{P}: 2 counters on their Bench
    const LATIAS_EX: &str = "SSP-76";
    const MAKUHITA: &str = "MEG-72";
    const METAL: &str = "MEE-8";
    const PSYCHIC: &str = "MEE-5";

    fn ready(attacker: &'static str, energy: &'static str, theirs: &[&str]) -> Session<'static> {
        let yours = [attacker, energy, energy, energy];
        let s = facing_going_second(&yours, 0, theirs, theirs.len() - 1);
        with_on_active(&s, 0, &yours[1..])
    }

    fn damage(pokemon: Id, amount: u32) -> ChangeKind {
        ChangeKind::Damage { pokemon, amount }
    }

    #[test]
    fn a_benched_pokemon_with_no_rule_box_may_be_chosen_and_takes_nothing() {
        for i in 0..2 {
            let mut s = ready(FEZANDIPITI_EX, METAL, &[MAKUHITA, SHAYMIN, MAKUHITA]);
            let on = benched(&s, 1)[i];
            assert_eq!(attack_choosing(&mut s, 0, &[on]), []);
            assert_checks(&s);
        }
    }

    #[test]
    fn the_active_and_a_benched_pokemon_with_a_rule_box_are_not_protected() {
        let theirs = [MAKUHITA, SHAYMIN, LATIAS_EX];
        let mut s = ready(FEZANDIPITI_EX, METAL, &theirs);
        let on = opponents_active(&s);
        assert_eq!(attack_choosing(&mut s, 0, &[on]), [damage(on, 100)]);
        let mut s = ready(FEZANDIPITI_EX, METAL, &theirs);
        let on = benched(&s, 1)[1];
        assert_eq!(attack_choosing(&mut s, 0, &[on]), [damage(on, 100)]);
        assert_checks(&s);
    }

    #[test]
    fn it_still_protects_the_bench_when_the_attack_knocks_it_out() {
        let s = ready(SKARMORY, METAL, &[SHAYMIN, MAKUHITA]);
        let shaymin = opponents_active(&s);
        let mut s = with_damage(&s, shaymin, 40);
        let on = benched(&s, 1)[0];
        assert_eq!(attack_choosing(&mut s, 1, &[shaymin, on]), [damage(shaymin, 50)]);
        assert_checks(&s);
    }

    #[test]
    fn its_owners_own_attack_still_damages_their_bench() {
        let s = facing_going_second(&[EMOLGA, SHAYMIN, METAL], 1, &[MAKUHITA], 0);
        let mut s = with_on_active(&s, 0, &[METAL]);
        let (theirs, shaymin) = (opponents_active(&s), benched(&s, 0)[0]);
        assert_eq!(attack(&mut s, 0), [damage(theirs, 10), damage(shaymin, 10)]);
        assert_checks(&s);
    }

    #[test]
    fn damage_counters_are_not_prevented() {
        let mut s = ready(FLUTTER_MANE, PSYCHIC, &[MAKUHITA, SHAYMIN]);
        let shaymin = benched(&s, 1)[0];
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        assert!(matches!(s.pause(), Pause::Choice(_)));
        s.answer(&[Pick::Card(shaymin), Pick::Card(shaymin)]).unwrap();
        let placed = ChangeKind::Counters {
            pokemon: shaymin,
            count: 2,
        };
        let changes = &s.record().nodes[at].action.changes;
        assert!(changes.iter().any(|c| c.kind == placed));
        assert_checks(&s);
    }
}
