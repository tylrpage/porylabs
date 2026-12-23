// Eevee (PRE-74), Ability Boosted Evolution: "As long as this Pokémon is in the Active Spot, it can
// evolve during your first turn or the turn you play it."
// It may evolve the turn it devolved too: the Ability overrides the rule Strange Timepiece reminds
// of (TPCi Rules Team, 2026-04-09).
// Reckless Charge {C}{C}, 30: "This Pokémon also does 10 damage to itself."

card! {
    name: "Eevee",
    print: "PRE-74",
    review: Draft,
    continuous: can_evolve_on_your_first_turn_or_the_turn_played().while_holder(in_the_active_spot()),
    attack "Reckless Charge": self_damage(10),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const EEVEE: &str = "PRE-74";
    const ESPEON: &str = "30C-69"; // Stage 1 {P}
    const TIMEPIECE: &str = "MEG-128";
    const SWITCH: &str = "30C-127";
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn evolve(s: &mut Session, onto: Id) -> Result<(), Reason> {
        let card = in_hand(s, ESPEON)[0];
        s.submit(Command::Evolve { card, onto })
    }

    #[test]
    fn in_the_active_spot_it_evolves_on_your_first_turn() {
        let going_second = with_in_deck(EEVEE, &[], &[ESPEON], &[]);
        let going_first = facing(&[EEVEE, ESPEON], 0, &[MAKUHITA], 0);
        for mut s in [going_first, going_second] {
            let eevee = your_active(&s);
            evolve(&mut s, eevee).unwrap();
            assert_checks(&s);
        }
    }

    #[test]
    fn on_the_bench_it_waits_as_any_pokemon_does() {
        let mut s = with_in_deck(MAKUHITA, &[EEVEE], &[ESPEON], &[]);
        let eevee = benched(&s, 0)[0];
        assert_eq!(evolve(&mut s, eevee), Err(Reason::FirstTurn));
    }

    #[test]
    fn played_this_turn_it_evolves_once_it_is_active() {
        let mut s = with_in_deck(MAKUHITA, &[], &[EEVEE, ESPEON, SWITCH], &[]);
        next_turn(&mut s, MAKUHITA);
        let eevee = in_hand(&s, EEVEE)[0];
        s.submit(Command::PlayBasic { card: eevee }).unwrap();
        assert_eq!(evolve(&mut s, eevee), Err(Reason::PutIntoPlayThisTurn));
        let switch = in_hand(&s, SWITCH)[0];
        s.submit(Command::PlayCard { card: switch }).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(your_active(&s), eevee);
        evolve(&mut s, eevee).unwrap();
        assert_checks(&s);
    }

    /// TPCi Rules Team, 2026-04-09, of Espeon devolved into Eevee with Strange Timepiece.
    #[test]
    fn devolved_this_turn_it_evolves_again() {
        let mut s = with_in_deck(EEVEE, &[], &[ESPEON, TIMEPIECE], &[]);
        let eevee = your_active(&s);
        evolve(&mut s, eevee).unwrap();
        let card = in_hand(&s, TIMEPIECE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        evolve(&mut s, eevee).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn reckless_charge_does_30_and_10_to_itself() {
        let mut s = with_attached(EEVEE, &[], &[FIGHTING, FIGHTING]);
        let changes = attack(&mut s, 0);
        let damage = |c: &ChangeKind| match c {
            ChangeKind::Damage { amount, .. } => Some(*amount),
            _ => None,
        };
        let all: Vec<u32> = changes.iter().filter_map(damage).collect();
        assert_eq!(all, [30, 10]);
        assert_checks(&s);
    }
}
