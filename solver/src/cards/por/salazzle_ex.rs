// Salazzle ex (POR-16), Attack Nasty Plot {R}: "Search your deck for up to 2 cards and put them into your
// hand. Then, shuffle your deck."
// Any card, so at least 1, in an attack too (TPCi Rules Team 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/).
// Attack Dire Nails {R}{R}, 100: "Your opponent's Active Pokémon is now Burned and Poisoned. Switch this
// Pokémon with 1 of your Benched Pokémon."

card! {
    name: "Salazzle ex",
    print: "POR-16",
    review: Draft,
    attack "Nasty Plot": search(Deck, any_card(), up_to(2), Hand).then(shuffle_deck()),
    attack "Dire Nails": opponents_active_is_now(Burned)
        .then(opponents_active_is_now(Poisoned))
        .then(switch_active()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Session};
    use crate::game::action::ChangeKind;

    const SALANDIT: &str = "ASC-34";
    const SALAZZLE_EX: &str = "POR-16";
    const FIRE: &str = "MEE-2";
    const MAKUHITA: &str = "MEG-72";
    const POFFIN: &str = "TEF-144";
    const LILLIE: &str = "ASC-192";
    const NASTY_PLOT: Command = Command::Attack { attack: 0 };
    const DIRE_NAILS: Command = Command::Attack { attack: 1 };

    /// Salazzle ex Active with 2 Fire Energy, `bench` Benched and these in the deck.
    fn board(bench: &[&str], deck: &[&str]) -> Session<'static> {
        let s = with_in_deck(SALANDIT, bench, &[SALAZZLE_EX, FIRE, FIRE], deck);
        with_on_active(&s, 0, &[SALAZZLE_EX, FIRE, FIRE])
    }

    #[test]
    fn nasty_plot_takes_1_or_2_of_any_card_unrevealed_and_shuffles() {
        for found in [&[POFFIN][..], &[POFFIN, LILLIE]] {
            let mut s = board(&[], &[POFFIN, LILLIE]);
            let at = s.record().nodes.len();
            s.submit(NASTY_PLOT).unwrap();
            let (options, min, max) = may_find(&s);
            assert_eq!((min, max), (1, 2));
            for print in [POFFIN, LILLIE, MAKUHITA] {
                assert!(options.iter().any(|p| p == print), "{print} in {options:?}");
            }
            assert!(s.answer(&[]).is_err(), "taking nothing is refused");
            find(&mut s, found);
            for print in found {
                assert_eq!(in_hand(&s, print).len(), 1, "{print}");
            }
            let changes = &s.record().nodes[at].action.changes;
            let is = |of: fn(&ChangeKind) -> bool| changes.iter().any(|c| of(&c.kind));
            assert!(
                is(|c| matches!(c, ChangeKind::FromDeck { seen: None, .. })),
                "{changes:?}"
            );
            assert!(
                is(|c| matches!(c, ChangeKind::Shuffle { player: 0 })),
                "{changes:?}"
            );
            assert_checks(&s);
        }
    }

    #[test]
    fn dire_nails_does_100_burns_poisons_and_switches() {
        let mut s = board(&[MAKUHITA, SALANDIT], &[]);
        let salazzle = your_active(&s);
        let bench = benched(&s, 0);
        let at = s.record().nodes.len();
        s.submit(DIRE_NAILS).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Benched), (bench.clone(), 1, 1));
        pick(&mut s, &[bench[1]]);
        let changes = &s.record().nodes[at].action.changes;
        assert!(
            matches!(changes[0].kind, ChangeKind::Damage { amount: 100, .. }),
            "{changes:?}"
        );
        assert_eq!(your_active(&s), bench[1]);
        assert!(benched(&s, 0).contains(&salazzle));
        assert_checks(&s);
    }

    #[test]
    fn dire_nails_leaves_a_pokemon_that_survives_burned_and_poisoned_with_no_bench_to_switch() {
        const MEGA_KANGASKHAN_EX: &str = "MEG-104"; // 300 HP
        let hand = [SALANDIT, SALAZZLE_EX, FIRE, FIRE];
        let s = facing_going_second(&hand, 0, &[MEGA_KANGASKHAN_EX], 0);
        let mut s = with_on_active(&s, 0, &[SALAZZLE_EX, FIRE, FIRE]);
        let salazzle = your_active(&s);
        s.submit(DIRE_NAILS).unwrap();
        let conditions = opponents_conditions(&s);
        assert!(conditions.burned && conditions.poisoned, "{conditions:?}");
        assert!(!matches!(s.pause(), Pause::Choice(_)), "{:?}", s.pause());
        assert_eq!(your_active(&s), salazzle);
        assert_checks(&s);
    }
}
