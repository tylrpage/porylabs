// N's Zekrom (ASC-155), Shred {C}{C}{C}, 70: "This attack's damage isn't affected by any
// effects on your opponent's Active Pokémon."
// Rampaging Thunder {R}{L}{L}{C}, 250: "During your next turn, this Pokémon can't use attacks."

card! {
    name: "N's Zekrom",
    print: "ASC-155",
    review: Draft,
    attack "Shred": not_affected_by_effects_on_opponents_active(),
    attack "Rampaging Thunder": this_pokemon_cant_attack_next_turn(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Locked, Outcome, Reason, Session};
    use crate::game::action::ChangeKind;

    const ZEKROM: &str = "ASC-155";
    const FIRE: &str = "MEE-2";
    const LIGHTNING: &str = "MEE-4";
    const MAKUHITA: &str = "MEG-72";

    const SHRED: u8 = 0;
    const RAMPAGING_THUNDER: u8 = 1;

    fn verdict(s: &Session, attack: u8) -> Result<(), Reason> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack })
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    /// Going second, N's Zekrom Active with {R}{L}{L}{C}, their Active holding a Tool that
    /// prevents all damage from attacks.
    fn against_a_guard() -> Session<'static> {
        let yours = [ZEKROM, FIRE, LIGHTNING, LIGHTNING, FIRE];
        let s = facing_going_second(&yours, 0, &[MAKUHITA, GUARD_TOOL], 0);
        let s = with_on_active(&s, 1, &[GUARD_TOOL]);
        with_on_active(&s, 0, &[FIRE, LIGHTNING, LIGHTNING, FIRE])
    }

    #[test]
    fn shreds_damage_isnt_affected_by_a_prevention_on_their_active() {
        let mut s = against_a_guard();
        let target = opponents_active(&s);
        assert_eq!(
            attack(&mut s, SHRED),
            [ChangeKind::Damage {
                pokemon: target,
                amount: 70
            }]
        );
        assert_checks(&s);
    }

    #[test]
    fn rampaging_thunder_is_affected_by_it() {
        let mut s = against_a_guard();
        assert_eq!(attack(&mut s, RAMPAGING_THUNDER), []);
        assert_checks(&s);
    }

    #[test]
    fn after_rampaging_thunder_it_cant_attack_during_your_next_turn() {
        let energy = [FIRE, LIGHTNING, LIGHTNING, FIRE];
        let s = with_attached_and_hand(ZEKROM, &[], &[], &energy);
        let mut s = with_on_active(&s, 0, &energy);
        let zekrom = your_active(&s);
        let target = opponents_active(&s);
        assert!(attack(&mut s, RAMPAGING_THUNDER).contains(&ChangeKind::Damage {
            pokemon: target,
            amount: 250
        }));
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(s.lockouts(0).pokemon, [(zekrom, Locked::AnyAttack)]);
        for attack in [SHRED, RAMPAGING_THUNDER] {
            assert_eq!(verdict(&s, attack), Err(Reason::AttackLockedOut));
        }
        next_turn(&mut s, MAKUHITA);
        assert_eq!(verdict(&s, SHRED), Ok(()));
        assert_checks(&s);
    }
}
