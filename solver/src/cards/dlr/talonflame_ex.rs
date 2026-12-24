// Talonflame ex (DLR-88), Ability Excited Dive: "Once during your turn, if this Pokémon is in your hand,
// and if you have any Colorless Mega Evolution Pokémon ex in play, you may use this Ability. Put this
// Pokémon onto your Bench."
// Attack Talon Hunt {C}{C}, 150: "You may search your deck for up to 2 cards and put them into your hand.
// Then, shuffle your deck."
// The Mega Evolution Pokémon ex may be a Basic one (Ludicolo's Excited Heal, compendium 2241, 2025-11-13,
// https://compendium.pokegym.net/ruling/2241/). Team Rocket's Watchtower takes Abilities from Pokémon in
// play only: one in the hand keeps its own (2147, 2025-05-29, https://compendium.pokegym.net/ruling/2147/),
// and once on the Bench has none (2334, 2026-04-16, https://compendium.pokegym.net/ruling/2334/).
// Talon Hunt's search, once chosen, takes at least 1 card: it is for any card (TPCi Rules Team
// 2026-02-19, https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Talonflame ex",
    print: "DLR-88",
    review: Draft,
    ability: once_per_turn(
        provided(in_play(pokemon().of_type(Colorless).mega_evolution_ex()))
            .then(put_this_pokemon_onto_your_bench()),
    )
    .used_from_your_hand(),
    attack "Talon Hunt": you_may(search(Deck, any_card(), up_to(2), Hand).then(shuffle_deck())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::cards::{CardDef, with_instead};
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};

    const TALONFLAME_EX: &str = "DLR-88";
    const KANGASKHAN: &str = "MEG-104"; // Mega Evolution ex, Basic, Colorless
    const LATIAS: &str = "MEG-100"; // Mega Evolution ex, Basic, Dragon
    const MEOWTH_EX: &str = "POR-62"; // Colorless, not a Mega Evolution
    const MAKUHITA: &str = "MEG-72";
    const FLETCHLING: &str = "DLR-86";
    const FLETCHINDER: &str = "DLR-87";
    const DOUBLE: [&str; 2] = ["MEE-3", "MEE-3"];
    const POFFIN: &str = "TEF-144";
    const LILLIE: &str = "ASC-192";
    const WATCHTOWER: &str = "ASC-210";
    const RISKY_RUINS: &str = "MEG-127";

    /// Your Active and Bench with `hand`, going second; the rest is Makuhita.
    fn board(active: &str, bench: &[&str], hand: &[&str]) -> Session<'static> {
        with_in_deck(active, bench, hand, &[])
    }

    fn dive(pokemon: Id) -> Command {
        Command::UseAbility { pokemon }
    }

    /// What the list of commands says of `command`, if it has it.
    fn listed(s: &Session, command: &Command) -> Option<Result<(), Reason>> {
        let all = s.legal_commands();
        all.into_iter()
            .find(|(c, _)| c == command)
            .map(|(_, verdict)| verdict)
    }

    /// The command is refused with `reason`, in the list and when submitted, and writes nothing.
    fn refused(s: &mut Session, command: Command, reason: Reason) {
        assert_eq!(listed(s, &command), Some(Err(reason)));
        let nodes = s.record().nodes.len();
        assert_eq!(s.submit(command), Err(reason));
        assert_eq!(s.record().nodes.len(), nodes);
    }

    fn to_bench(card: Id) -> ChangeKind {
        ChangeKind::Move {
            cards: vec![card],
            to: Loc {
                zone: Zone::Bench,
                player: None,
            },
        }
    }

    #[test]
    fn with_a_colorless_mega_evolution_pokemon_ex_in_play_it_goes_from_your_hand_onto_your_bench() {
        for (active, bench) in [(KANGASKHAN, vec![]), (MAKUHITA, vec![KANGASKHAN])] {
            let mut s = board(active, &bench, &[TALONFLAME_EX]);
            let card = in_hand(&s, TALONFLAME_EX)[0];
            assert_eq!(listed(&s, &dive(card)), Some(Ok(())), "{active} Active");
            s.submit(dive(card)).unwrap();
            let used = ActionKind::UseAbility {
                player: 0,
                pokemon: card,
            };
            assert_eq!(s.record().nodes.last().unwrap().action.kind, used);
            assert_eq!(last_changes(&s), [to_bench(card)]);
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert_eq!(benched(&s, 0).last(), Some(&card));
            assert!(in_hand(&s, TALONFLAME_EX).is_empty());
            assert_checks(&s);
        }
    }

    #[test]
    fn with_none_in_play_it_cannot_be_used() {
        // A Mega Evolution Pokémon ex of another type; a Colorless Pokémon ex that isn't one; one in the hand.
        for (active, hand) in [
            (LATIAS, vec![TALONFLAME_EX]),
            (MEOWTH_EX, vec![TALONFLAME_EX]),
            (MAKUHITA, vec![TALONFLAME_EX, KANGASKHAN]),
        ] {
            let mut s = board(active, &[], &hand);
            let card = in_hand(&s, TALONFLAME_EX)[0];
            refused(&mut s, dive(card), Reason::ConditionNotMet);
        }
    }

    #[test]
    fn your_opponents_mega_evolution_pokemon_ex_does_not_count() {
        let mut s = facing_going_second(&[MAKUHITA, TALONFLAME_EX], 0, &[KANGASKHAN], 0);
        let card = in_hand(&s, TALONFLAME_EX)[0];
        refused(&mut s, dive(card), Reason::ConditionNotMet);
    }

    #[test]
    fn with_a_full_bench_it_cannot_be_used() {
        let mut s = board(KANGASKHAN, &[MAKUHITA; 5], &[TALONFLAME_EX]);
        let card = in_hand(&s, TALONFLAME_EX)[0];
        refused(&mut s, dive(card), Reason::WouldHaveNoEffect);
    }

    #[test]
    fn in_play_it_cannot_be_used() {
        let mut s = board(KANGASKHAN, &[], &[TALONFLAME_EX]);
        let card = in_hand(&s, TALONFLAME_EX)[0];
        s.submit(dive(card)).unwrap();
        refused(&mut s, dive(card), Reason::NotInHand);
        // On a later turn too.
        next_turn(&mut s, MAKUHITA);
        refused(&mut s, dive(card), Reason::NotInHand);
        // Evolved into the ordinary way too.
        let stack = [FLETCHLING, FLETCHINDER, TALONFLAME_EX];
        let (mut s, _) = with_discard_pile(&[KANGASKHAN], &[&stack], &[], &[]);
        let card = benched(&s, 0)[0];
        refused(&mut s, dive(card), Reason::NotInHand);
    }

    #[test]
    fn each_copy_in_your_hand_may_use_its_own() {
        let mut s = board(KANGASKHAN, &[], &[TALONFLAME_EX, TALONFLAME_EX]);
        let cards = in_hand(&s, TALONFLAME_EX);
        s.submit(dive(cards[0])).unwrap();
        s.submit(dive(cards[1])).unwrap();
        assert_eq!(benched(&s, 0), cards);
        assert_checks(&s);
    }

    /// "Once during your turn", for an effect that leaves the card in the hand (no Standard card's does): the
    /// copy that used it can't again, another can, and it can once it has left the hand and come back.
    #[test]
    fn a_card_that_stays_in_your_hand_is_used_once_a_turn() {
        use crate::cards::dsl::{draw, once_per_turn};
        use crate::cards::{CardEffect, of};
        use crate::engine::Outcome;
        let mut def = of(TALONFLAME_EX).unwrap().clone();
        let CardEffect::Pokemon(pokemon) = &mut def.effect else {
            unreachable!("a Pokémon")
        };
        pokemon.ability = Some(once_per_turn(draw(1)).used_from_your_hand());
        with_instead(Box::leak(Box::new(def)), || {
            let mut s = board(MAKUHITA, &[], &[TALONFLAME_EX, TALONFLAME_EX]);
            let cards = in_hand(&s, TALONFLAME_EX);
            s.submit(dive(cards[0])).unwrap();
            s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
            refused(&mut s, dive(cards[0]), Reason::AbilityAlreadyUsed);
            s.submit(dive(cards[1])).unwrap();
            s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
            assert_eq!(s.submit(dive(cards[1])), Err(Reason::AbilityAlreadyUsed));
            let to = |zone| {
                let to = Loc { zone, player: None };
                let cards = vec![cards[0]];
                vec![ChangeKind::Move { cards, to }]
            };
            let mut back = with_changes(&with_changes(&s, to(Zone::Discard)), to(Zone::Hand));
            assert_eq!(back.submit(dive(cards[0])), Ok(()));
            next_turn(&mut s, MAKUHITA);
            assert_eq!(s.submit(dive(cards[0])), Ok(()));
        });
    }

    /// A Pokémon that left play is a new one (owner, 2026-11-29).
    #[test]
    fn back_in_your_hand_it_may_be_used_again() {
        let mut s = board(KANGASKHAN, &[], &[TALONFLAME_EX]);
        let card = in_hand(&s, TALONFLAME_EX)[0];
        s.submit(dive(card)).unwrap();
        // A stand-in for the effect that puts it back.
        let s = with_action(&s, ActionKind::KnockOut { pokemon: card });
        let back = ChangeKind::Move {
            cards: vec![card],
            to: Loc {
                zone: Zone::Hand,
                player: None,
            },
        };
        let mut s = with_changes(&s, vec![back]);
        assert_eq!(s.submit(dive(card)), Ok(()));
        assert_eq!(benched(&s, 0), [card]);
    }

    #[test]
    fn it_is_the_only_way_onto_the_bench_from_your_hand_for_a_stage_2() {
        let mut s = board(KANGASKHAN, &[], &[TALONFLAME_EX]);
        let card = in_hand(&s, TALONFLAME_EX)[0];
        refused(&mut s, Command::PlayBasic { card }, Reason::NotBasic);
    }

    #[test]
    fn an_ability_used_in_play_is_not_one_of_the_hand() {
        let mut s = with_in_deck(MAKUHITA, &[], &[KANGASKHAN], &[]);
        let card = in_hand(&s, KANGASKHAN)[0];
        assert_eq!(listed(&s, &dive(card)), None);
        assert_eq!(s.submit(dive(card)), Err(Reason::NotInPlay));
    }

    /// Team Rocket's Watchtower: "Colorless Pokémon in play … have no Abilities."
    #[test]
    fn an_effect_that_removes_abilities_in_play_does_not_stop_it() {
        let mut s = board(KANGASKHAN, &[], &[TALONFLAME_EX, WATCHTOWER]);
        let stadium = in_hand(&s, WATCHTOWER)[0];
        s.submit(Command::PlayCard { card: stadium }).unwrap();
        let card = in_hand(&s, TALONFLAME_EX)[0];
        s.submit(dive(card)).unwrap();
        assert_eq!(benched(&s, 0), [card]);
        assert_checks(&s);
    }

    /// Risky Ruins with another text: "Whenever any player plays a Pokémon from their hand onto their
    /// Bench, place 2 damage counters on that Pokémon."
    fn when_played() -> &'static CardDef {
        use crate::cards::dsl::*;
        use crate::engine::{BenchedFrom, BenchedWhen};
        let mut def = crate::cards::of(RISKY_RUINS).unwrap().clone();
        let trigger = def.when_benched.as_mut().unwrap();
        trigger.on = put_onto_bench(pokemon()).any_players();
        trigger.on.from = BenchedFrom::PlayedFromHand;
        trigger.on.when = BenchedWhen::AnyTime;
        Box::leak(Box::new(def))
    }

    #[test]
    fn it_is_not_played_from_your_hand() {
        with_instead(when_played(), || {
            let mut s = board(KANGASKHAN, &[], &[TALONFLAME_EX, RISKY_RUINS]);
            let stadium = in_hand(&s, RISKY_RUINS)[0];
            s.submit(Command::PlayCard { card: stadium }).unwrap();
            let card = in_hand(&s, TALONFLAME_EX)[0];
            s.submit(dive(card)).unwrap();
            assert_eq!(last_changes(&s), [to_bench(card)]);
            assert_eq!(s.state().players[0].bench[0].counters, 0);
            // A Basic played from the hand is.
            let basic = in_hand(&s, MAKUHITA)[0];
            s.submit(Command::PlayBasic { card: basic }).unwrap();
            assert_eq!(s.state().players[0].bench[1].counters, 2);
        });
    }

    /// Talonflame ex Active with 2 Energy, these in the deck, and its attack used.
    fn hunting(deck: &[&str]) -> (Session<'static>, usize) {
        let hand = [&DOUBLE[..], &[TALONFLAME_EX, FLETCHINDER]].concat();
        let s = with_in_deck(FLETCHLING, &[], &hand, deck);
        let on = [&[FLETCHINDER, TALONFLAME_EX][..], &DOUBLE].concat();
        let mut s = with_on_active(&s, 0, &on);
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        (s, at)
    }

    fn changes_at(s: &Session, node: usize) -> Vec<ChangeKind> {
        let action = &s.record().nodes[node].action;
        assert!(matches!(action.kind, ActionKind::Attack { .. }), "{action:?}");
        action.changes.iter().map(|c| c.kind.clone()).collect()
    }

    #[test]
    fn talon_hunt_may_find_any_2_cards_unrevealed_and_then_shuffles() {
        let (mut s, at) = hunting(&[POFFIN, LILLIE]);
        s.answer(&[Pick::Count(0)]).unwrap();
        let (options, min, max) = may_find(&s);
        assert_eq!((min, max), (1, 2));
        for print in [POFFIN, LILLIE, MAKUHITA] {
            assert!(options.iter().any(|p| p == print), "{print} in {options:?}");
        }
        find(&mut s, &[POFFIN, LILLIE]);
        let changes = changes_at(&s, at);
        assert!(
            matches!(changes[0], ChangeKind::Damage { amount: 150, .. }),
            "{changes:?}"
        );
        assert!(
            changes.contains(&ChangeKind::Shuffle { player: 0 }),
            "{changes:?}"
        );
        let found = changes.iter().find_map(|c| match c {
            ChangeKind::FromDeck { cards, seen, .. } => Some((cards.len(), *seen)),
            _ => None,
        });
        assert_eq!(found, Some((2, None)));
        assert_eq!(in_hand(&s, POFFIN).len() + in_hand(&s, LILLIE).len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn talon_hunt_left_does_150_and_does_not_shuffle() {
        let (mut s, at) = hunting(&[]);
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((choice.kind, choice.min, choice.max), (ChoiceKind::Mode, 0, 1));
        s.answer(&[]).unwrap();
        let changes = changes_at(&s, at);
        assert!(
            matches!(changes[..], [ChangeKind::Damage { amount: 150, .. }]),
            "{changes:?}"
        );
        assert_checks(&s);
    }
}
