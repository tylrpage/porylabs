// Dizzying Valley (PFL-88): "Confused Pokémon (both yours and your opponent's) don't recover from that
// Special Condition when they evolve or devolve."
// Only Confused is kept: Poisoned and Burned still end. Moving to the Bench still ends it. The compendium
// has no ruling on it (searched 2026-12-24).

card! {
    name: "Dizzying Valley",
    print: "PFL-88",
    review: Draft,
    stadium: keeps_when_evolving(Confused).to(each_pokemon_in_play()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Session};
    use crate::game::action::ConditionKind::{self, Asleep, Burned, Confused, Poisoned};
    use crate::game::state::Conditions;

    const DIZZYING_VALLEY: &str = "PFL-88";
    const RIOLU: &str = "ASC-112";
    const LUCARIO: &str = "30C-83";
    const SWITCH: &str = "MEG-130";

    /// Your Active with these on it, Riolu on the Bench since last turn, the Stadium played.
    fn ready(with: &[ConditionKind], hand: &[&str], evolved: bool) -> Session<'static> {
        let hand = [&[DIZZYING_VALLEY], hand].concat();
        let mut s = with_attached_and_hand(RIOLU, &[RIOLU], &[], &hand);
        next_turn(&mut s, "MEG-72");
        let mut s = with_conditions(&s, your_active(&s), with);
        let card = in_hand(&s, DIZZYING_VALLEY)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if evolved {
            evolve(&mut s);
        }
        s
    }

    fn evolve(s: &mut Session) {
        let (card, onto) = (in_hand(s, LUCARIO)[0], your_active(s));
        s.submit(Command::Evolve { card, onto }).unwrap();
    }

    fn conditions(s: &Session) -> Conditions {
        s.state().players[0].active.as_ref().unwrap().conditions
    }

    #[test]
    fn a_confused_pokemon_that_evolves_stays_confused() {
        let s = ready(&[Confused], &[LUCARIO], true);
        assert_eq!(conditions(&s).rotation, Some(Confused));
        assert_checks(&s);
    }

    #[test]
    fn its_other_special_conditions_end() {
        let s = ready(&[Confused, Poisoned, Burned], &[LUCARIO], true);
        let kept = Conditions {
            rotation: Some(Confused),
            ..Conditions::default()
        };
        assert_eq!(conditions(&s), kept);
        let s = ready(&[Asleep], &[LUCARIO], true);
        assert_eq!(conditions(&s), Conditions::default());
        assert_checks(&s);
    }

    #[test]
    fn a_confused_pokemon_that_devolves_stays_confused() {
        let s = ready(&[], &[LUCARIO, DEVOLVE_ITEM], true);
        let mut s = with_conditions(&s, your_active(&s), &[Confused]);
        let card = in_hand(&s, DEVOLVE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // Onto itself: the one Pokémon that can devolve.
        answer_only_choices(&mut s);
        let active = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(active.stack.len(), 1, "devolved");
        assert_eq!(conditions(&s).rotation, Some(Confused));
        assert_checks(&s);
    }

    #[test]
    fn moving_to_the_bench_still_ends_it() {
        let mut s = ready(&[Confused], &[SWITCH], false);
        let card = in_hand(&s, SWITCH)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(s.state().players[0].bench[0].conditions, Conditions::default());
        assert_checks(&s);
    }

    /// In the engine's hands alone: only what stops a retreat, or makes it dearer, counts.
    #[test]
    fn evolving_helps_a_retreat_only_where_it_ends_what_stops_it() {
        for held in [false, true] {
            let hand: &[&str] = if held { &[LUCARIO] } else { &[] };
            let helps = |with: &[ConditionKind]| ready(with, hand, false).evolving_helps_retreat(0, LUCARIO);
            // Riolu and Lucario both have a Retreat Cost of 2.
            assert!(!helps(&[]), "in hand: {held}");
            assert!(!helps(&[Confused]), "in hand: {held}");
            assert!(helps(&[Asleep]), "in hand: {held}");
            assert!(helps(&[ConditionKind::Paralyzed]), "in hand: {held}");
        }
    }
}
