// Fezandipiti ex (ASC-142), Ability Flip the Script: "Once during your turn, if any of your Pokémon
// were Knocked Out during your opponent's last turn, you may draw 3 cards. You can't use more than
// 1 Flip the Script Ability each turn."
// Attack Cruel Arrow {C}{C}{C}: "This attack does 100 damage to 1 of your opponent's Pokémon.
// (Don't apply Weakness and Resistance for Benched Pokémon.)"
// A Knock Out in Pokémon Checkup is between turns, not during your opponent's turn (Teammates:
// "Poison damage takes place in between turns", TPCi Rules Team, 2015-02-05,
// https://compendium.pokegym.net/ruling/1184/). With an empty deck the Ability can't be used
// (owner, 2026-11-28).

card! {
    name: "Fezandipiti ex",
    print: "ASC-142",
    review: Draft,
    ability: once_per_turn(provided(knocked_out_during_opponents_last_turn()).then(draw(3)))
        .only_one_per_turn_named("Flip the Script"),
    attack "Cruel Arrow": damage_to(100, choose(1, pokemon_in_play(Opponents))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, ConditionKind};

    const FEZANDIPITI_EX: &str = "ASC-142";
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const MEWTWO: &str = "SCR-59"; // 130 HP, Weakness Darkness
    const PIKACHU_EX: &str = "PRE-28"; // Tail Whap {C}: 30
    const DARKNESS: &str = "MEE-7";
    const FIGHTING: &str = "MEE-14";

    /// Fezandipiti ex Active with {D}{D}{D} against `theirs`, all but the first Benched.
    fn ready(theirs: &[&str]) -> Session<'static> {
        let yours = [FEZANDIPITI_EX, DARKNESS, DARKNESS, DARKNESS];
        let s = facing_going_second(&yours, 0, theirs, theirs.len() - 1);
        with_on_active(&s, 0, &yours[1..])
    }

    fn damage(pokemon: Id, amount: u32) -> ChangeKind {
        ChangeKind::Damage { pokemon, amount }
    }

    #[test]
    fn cruel_arrow_chooses_1_of_the_opponents_pokemon_active_or_benched() {
        let mut s = ready(&[MEWTWO, MAKUHITA, MEWTWO]);
        s.submit(Command::Attack { attack: 0 }).unwrap();
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        let all: Vec<Pick> = std::iter::once(opponents_active(&s))
            .chain(benched(&s, 1))
            .map(Pick::Card)
            .collect();
        assert_eq!(choice.kind, ChoiceKind::InPlay);
        assert_eq!((choice.min, choice.max, &choice.options), (1, 1, &all));
    }

    #[test]
    fn a_benched_pokemon_takes_100_without_weakness_and_the_active_200_with_it() {
        let mut s = ready(&[MEWTWO, MEWTWO]);
        let on = benched(&s, 1)[0];
        assert_eq!(attack_choosing(&mut s, 0, &[on]), [damage(on, 100)]);
        assert_checks(&s);
        let mut s = ready(&[MEWTWO, MEWTWO]);
        let on = opponents_active(&s);
        assert_eq!(attack_choosing(&mut s, 0, &[on]), [damage(on, 200)]);
        assert_checks(&s);
    }

    #[test]
    fn a_benched_pokemon_knocked_out_gives_its_prize_card_and_the_active_stays() {
        let mut s = ready(&[MEWTWO, MAKUHITA]);
        let (active, on) = (opponents_active(&s), benched(&s, 1)[0]);
        let at = s.record().nodes.len();
        attack_choosing(&mut s, 0, &[on]);
        let kinds: Vec<&ActionKind> = s.record().nodes[at + 1..]
            .iter()
            .map(|n| &n.action.kind)
            .collect();
        assert_eq!(kinds[0], &ActionKind::KnockOut { pokemon: on });
        assert_eq!(kinds[1], &ActionKind::TakePrizes { player: 0, count: 1 });
        assert!(!kinds.iter().any(|k| matches!(k, ActionKind::Promote { .. })));
        assert_eq!(opponents_active(&s), active);
        assert_checks(&s);
    }

    /// You go first with Makuhita Active (`damage` on it, Poisoned if `poisoned`) and `benched`
    /// Fezandipiti ex Benched. On their turn 1 Pikachu ex uses Tail Whap; at your turn 2.
    fn after_their_attack(damage: u32, poisoned: bool, benched: usize) -> Session<'static> {
        let yours = [MAKUHITA, FEZANDIPITI_EX, FEZANDIPITI_EX];
        let s = facing(&yours[..=benched], benched, &[PIKACHU_EX, FIGHTING], 0);
        let s = with_on_active(&s, 1, &[FIGHTING]);
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        let mut s = with_damage(&s, active, damage);
        if poisoned {
            s = with_conditions(&s, active, &[ConditionKind::Poisoned]);
        }
        s.submit(Command::EndTurn).unwrap();
        s.roll().unwrap(); // their draw
        s.submit(Command::Attack { attack: 0 }).unwrap();
        loop {
            match s.pause().clone() {
                Pause::Commands(0) => return s,
                Pause::Choice(choice) => s.answer(&choice.options[..choice.min as usize]).unwrap(),
                _ => s.roll().unwrap(),
            }
        }
    }

    /// Your Fezandipiti ex in play.
    fn yours(s: &Session) -> Vec<Id> {
        let me = &s.state().players[0];
        let all = me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]);
        all.filter(|&id| s.state().print_of(id) == Some(FEZANDIPITI_EX))
            .collect()
    }

    fn cannot_be_used(s: &mut Session, pokemon: Id, why: Reason) {
        let command = Command::UseAbility { pokemon };
        let nodes = s.record().nodes.len();
        assert!(s.legal_commands().contains(&(command.clone(), Err(why))));
        assert_eq!(s.submit(command), Err(why));
        assert_eq!(s.record().nodes.len(), nodes);
    }

    #[test]
    fn after_a_knock_out_on_their_turn_flip_the_script_draws_3_once_a_turn_for_all_of_them() {
        // 60 damage and Tail Whap's 30: Makuhita's 80 HP.
        let mut s = after_their_attack(60, false, 2);
        let [one, other] = yours(&s)[..] else { panic!() };
        let hand = s.state().players[0].hand.len();
        s.submit(Command::UseAbility { pokemon: one }).unwrap();
        while !matches!(s.pause(), Pause::Commands(0)) {
            s.roll().unwrap();
        }
        assert_eq!(s.state().players[0].hand.len(), hand + 3);
        cannot_be_used(&mut s, other, Reason::NamedAbilityUsed);
        assert_checks(&s);
    }

    #[test]
    fn with_no_knock_out_on_their_turn_it_cannot_be_used() {
        let mut s = after_their_attack(0, false, 1);
        let pokemon = yours(&s)[0];
        cannot_be_used(&mut s, pokemon, Reason::ConditionNotMet);
    }

    #[test]
    fn a_knock_out_in_checkup_does_not_count() {
        // 30, Poison's 10 before their turn, Tail Whap's 30, then Poison's 10 after it.
        let mut s = after_their_attack(30, true, 1);
        let knocked_out =
            |n: &crate::game::record::Node| matches!(n.action.kind, ActionKind::KnockOut { .. });
        assert!(s.record().nodes.iter().any(knocked_out));
        let pokemon = yours(&s)[0];
        cannot_be_used(&mut s, pokemon, Reason::ConditionNotMet);
    }
}
