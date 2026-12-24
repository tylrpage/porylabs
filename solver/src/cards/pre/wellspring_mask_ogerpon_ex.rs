// Wellspring Mask Ogerpon ex (PRE-27), Attack Sob {C}, 20: "During your opponent's next turn, the
// Defending Pokémon can't retreat."
// Attack Torrential Pump {W}{C}{C}, 100: "You may shuffle 3 Energy attached to this Pokémon into your
// deck. If you do, this attack also does 120 damage to 1 of your opponent's Benched Pokémon. (Don't apply
// Weakness and Resistance for Benched Pokémon.)"
// With fewer than 3 Energy attached they are all shuffled in and the 120 is done, but some have to be; the
// Energy leaves after the damage (TPCi Rules Team 2024-09-12, https://compendium.pokegym.net/ruling/2031/).

card! {
    name: "Wellspring Mask Ogerpon ex",
    print: "PRE-27",
    review: Draft,
    attack "Sob": defending_cant_retreat_next_turn(),
    attack "Torrential Pump": you_may(leaves_play(attached(energy(), 3, this_pokemon()), Deck))
        .if_you_do(damage_to(120, choose(1, benched_pokemon(Opponents)))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Outcome, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, DeckPos};

    const OGERPON: &str = "PRE-27";
    const WATER: &str = "MEE-3";
    const MAKUHITA: &str = "MEG-72";
    const FEZANDIPITI_EX: &str = "ASC-142"; // 210 HP
    const AIR_BALLOON: &str = "ASC-181";
    const SOB: u8 = 0;
    const TORRENTIAL_PUMP: u8 = 1;

    /// Ogerpon Active with `energy` Water Energy, going second, against these (the first Active).
    fn ready(energy: usize, theirs: &[&str]) -> Session<'static> {
        let on = vec![WATER; energy];
        let yours = [&[OGERPON][..], &on].concat();
        let s = facing_going_second(&yours, 0, theirs, theirs.len() - 1);
        with_on_active(&s, 0, &on)
    }

    fn pump(s: &mut Session) -> Id {
        s.submit(Command::Attack {
            attack: TORRENTIAL_PUMP,
        })
        .unwrap();
        opponents_active(s)
    }

    fn may_take(s: &Session) -> bool {
        *s.pause()
            == Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Mode,
                options: vec![Pick::Count(0)],
                min: 0,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            })
    }

    /// The changes of the attack.
    fn attack_changes(s: &Session) -> Vec<ChangeKind> {
        let mut nodes = s.record().nodes.iter().rev();
        let attack = nodes.find(|n| matches!(n.action.kind, ActionKind::Attack { .. }));
        let changes = &attack.unwrap().action.changes;
        changes.iter().map(|c| c.kind.clone()).collect()
    }

    fn hit(pokemon: Id, amount: u32) -> ChangeKind {
        ChangeKind::Damage { pokemon, amount }
    }

    #[test]
    fn taken_it_does_120_to_a_benched_pokemon_and_shuffles_3_energy_into_the_deck() {
        let mut s = ready(4, &[FEZANDIPITI_EX, FEZANDIPITI_EX, OGERPON]);
        let bench = benched(&s, 1);
        let ogerpon = your_active(&s);
        let energy = attached_to(&s, ogerpon);
        let active = pump(&mut s);
        assert!(may_take(&s), "{:?}", s.pause());
        s.answer(&[Pick::Count(0)]).unwrap();
        assert_eq!(asked(&s, ChoiceKind::InPlay), (bench.clone(), 1, 1));
        pick(&mut s, &[bench[1]]);
        let (_, min, max) = asked(&s, ChoiceKind::Attached);
        assert_eq!((min, max), (3, 3));
        pick(&mut s, &energy[..3]);
        assert_eq!(
            attack_changes(&s),
            [
                hit(active, 100),
                hit(bench[1], 120),
                ChangeKind::ToDeck {
                    cards: energy[..3].to_vec(),
                    pos: DeckPos::Pool,
                },
                ChangeKind::Shuffle { player: 0 },
            ]
        );
        assert_eq!(attached_to(&s, ogerpon), energy[3..]);
        assert_checks(&s);
    }

    #[test]
    fn left_it_does_100_and_keeps_its_energy() {
        let mut s = ready(3, &[FEZANDIPITI_EX, FEZANDIPITI_EX]);
        let energy = attached_to(&s, your_active(&s));
        let active = pump(&mut s);
        assert!(may_take(&s), "{:?}", s.pause());
        s.answer(&[]).unwrap();
        assert_eq!(attack_changes(&s), [hit(active, 100)]);
        assert_eq!(attached_to(&s, your_active(&s)), energy);
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_pokemon_the_energy_may_still_be_shuffled_in() {
        let mut s = ready(3, &[FEZANDIPITI_EX]);
        let energy = attached_to(&s, your_active(&s));
        let active = pump(&mut s);
        s.answer(&[Pick::Count(0)]).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(
            attack_changes(&s),
            [
                hit(active, 100),
                ChangeKind::ToDeck {
                    cards: energy,
                    pos: DeckPos::Pool,
                },
                ChangeKind::Shuffle { player: 0 },
            ]
        );
        assert_checks(&s);
    }

    /// Attack Discount Item (its attacks cost {C}{C} less) leaves {W}.
    #[test]
    fn with_2_energy_attached_both_go_and_the_120_is_done() {
        let yours = [OGERPON, WATER, WATER, ATTACK_DISCOUNT_ITEM];
        let s = facing_going_second(&yours, 0, &[FEZANDIPITI_EX, FEZANDIPITI_EX], 1);
        let mut s = with_on_active(&s, 0, &[WATER, WATER]);
        let card = in_hand(&s, ATTACK_DISCOUNT_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        let energy = attached_to(&s, your_active(&s));
        let bench = benched(&s, 1)[0];
        let active = pump(&mut s);
        assert!(may_take(&s), "{:?}", s.pause());
        s.answer(&[Pick::Count(0)]).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(
            attack_changes(&s),
            [
                hit(active, 100),
                hit(bench, 120),
                ChangeKind::ToDeck {
                    cards: energy,
                    pos: DeckPos::Pool,
                },
                ChangeKind::Shuffle { player: 0 },
            ]
        );
        assert_checks(&s);
    }

    #[test]
    fn after_sob_the_defending_pokemon_cannot_retreat() {
        let s = facing_going_second(&[OGERPON, WATER], 0, &[MAKUHITA, MAKUHITA, AIR_BALLOON], 1);
        let s = with_on_active(&s, 0, &[WATER]);
        let mut s = with_on_active(&s, 1, &[AIR_BALLOON]);
        let to = benched(&s, 1)[0];
        let active = opponents_active(&s);
        assert_eq!(attack(&mut s, SOB)[0], hit(active, 20));
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.submit(Command::Retreat { to }), Err(Reason::RetreatLockedOut));
        assert_checks(&s);
    }
}
