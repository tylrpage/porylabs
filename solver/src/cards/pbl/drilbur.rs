// Drilbur (PBL-46), Call for Family {C}: "Search your deck for up to 2 Basic Pokémon and put
// them onto your Bench. Then, shuffle your deck."

card! {
    name: "Drilbur",
    print: "PBL-46",
    review: Draft,
    attack "Call for Family": search(Deck, basic_pokemon(), up_to(2), Bench).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Session};
    use crate::game::action::ChangeKind;

    const DRILBUR: &str = "PBL-46";
    const BUDEW: &str = "PRE-4"; // Basic
    const DREEPY: &str = "TWM-128"; // Basic
    const FLOETTE: &str = "TWM-87"; // Stage 1
    const MAKUHITA: &str = "MEG-72"; // Basic, the rest of the deck
    const FIGHTING: &str = "MEE-14";

    /// Going second, Drilbur Active with an Energy attached and `bench` Makuhita Benched.
    fn ready(bench: usize) -> Session<'static> {
        let benched = vec![MAKUHITA; bench];
        let mut s = with_in_deck(
            DRILBUR,
            &benched,
            &[FIGHTING],
            &[BUDEW, DREEPY, FLOETTE, FIGHTING],
        );
        let card = in_hand(&s, FIGHTING)[0];
        let onto = your_active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        s
    }

    fn call_for_family(s: &mut Session) {
        s.submit(Command::Attack { attack: 0 }).unwrap();
    }

    #[test]
    fn call_for_family_puts_up_to_2_basic_pokemon_onto_your_bench_then_shuffles() {
        let mut s = ready(0);
        let at = s.record().nodes.len();
        call_for_family(&mut s);
        let (mut found, min, max) = may_find(&s);
        found.dedup();
        let mut expected = [MAKUHITA, BUDEW, DREEPY].map(String::from).to_vec();
        expected.sort();
        assert_eq!(found, expected);
        assert_eq!((min, max), (0, 2));
        find(&mut s, &[BUDEW, DREEPY]);
        assert_eq!(benched(&s, 0).len(), 2);
        let changes = &s.record().nodes[at].action.changes;
        assert!(
            changes
                .iter()
                .any(|c| c.kind == ChangeKind::Shuffle { player: 0 })
        );
        assert!(
            !changes
                .iter()
                .any(|c| matches!(c.kind, ChangeKind::Damage { .. }))
        );
        assert_checks(&s);
    }

    #[test]
    fn it_may_find_nothing() {
        let mut s = ready(0);
        call_for_family(&mut s);
        find(&mut s, &[]);
        assert!(benched(&s, 0).is_empty());
        assert_checks(&s);
    }

    #[test]
    fn with_one_free_bench_space_it_finds_at_most_1() {
        let mut s = ready(4);
        call_for_family(&mut s);
        let (_, min, max) = may_find(&s);
        assert_eq!((min, max), (0, 1));
    }

    #[test]
    fn with_a_full_bench_the_attack_can_be_used_and_benches_nothing() {
        let mut s = ready(5);
        attack(&mut s, 0);
        assert_eq!(benched(&s, 0).len(), 5);
        assert_checks(&s);
    }
}
