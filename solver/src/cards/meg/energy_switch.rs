// Energy Switch (MEG-115): "Move a Basic Energy from 1 of your Pokémon to another of your
// Pokémon." It isn't the turn's Energy attachment (rulebook, "Attach an Energy card": once a
// turn, from the hand), and moving isn't attaching to an effect that asks for that ("Special
// Transfer is "moving" the Special Energy to another Pokemon, not "attaching" it": TPCi Rules
// Team, 2022-02-24, https://compendium.pokegym.net/ruling/1653/). It would do nothing with no Basic Energy
// attached or a single Pokémon in play (the card rule on effects that would do nothing).

card! {
    name: "Energy Switch",
    print: "MEG-115",
    review: Draft,
    item: attach(AnotherPokemon, basic_energy(), exactly(1), all_on_1(pokemon_in_play(Yours))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const ENERGY_SWITCH: &str = "MEG-115";
    const MAKUHITA: &str = "MEG-72";
    const MIST: &str = "TEF-161"; // a Special Energy
    const FIGHTING: &str = "MEE-14";
    const RIOLU: &str = "MEG-76";

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, ENERGY_SWITCH)[0];
        s.submit(Command::PlayCard { card })
    }

    fn verdict(s: &Session) -> Result<(), Reason> {
        let card = in_hand(s, ENERGY_SWITCH)[0];
        let command = Command::PlayCard { card };
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    fn attached(s: &Session) -> Vec<Id> {
        s.state().players[0].active.as_ref().unwrap().attached.clone()
    }

    fn benched(s: &Session, i: usize) -> Id {
        s.state().players[0].bench[i].stack[0]
    }

    #[test]
    fn moves_the_basic_energy_from_the_active_to_the_benched_pokemon() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[FIGHTING], &[ENERGY_SWITCH]);
        let energy = attached(&s)[0];
        let to = benched(&s, 0);
        play(&mut s).unwrap();
        // One Basic Energy, one other Pokémon: each still asked.
        assert_eq!(answer_only(&mut s).options, [Pick::Card(energy)]);
        assert_eq!(answer_only(&mut s).options, [Pick::Card(to)]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(attached(&s).is_empty());
        assert_eq!(s.state().players[0].bench[0].attached, [energy]);
        assert!(last_changes(&s).contains(&ChangeKind::Move {
            cards: vec![energy],
            to: Loc {
                zone: Zone::Attached { on: to },
                player: None,
            },
        }));
        assert_checks(&s);
    }

    #[test]
    fn the_player_chooses_the_energy_then_another_of_their_pokemon() {
        // Two different Benched Pokémon, so the second choice isn't one of duplicates.
        let mut s = with_attached_and_hand(
            MAKUHITA,
            &[MAKUHITA, RIOLU],
            &[FIGHTING, FIGHTING],
            &[ENERGY_SWITCH],
        );
        let energy = attached(&s);
        let (first, second) = (benched(&s, 0), benched(&s, 1));
        play(&mut s).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Attached,
                options: energy.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(energy[1])]).unwrap();
        // The Pokémon it's attached to isn't an option.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::InPlay,
                options: vec![Pick::Card(first), Pick::Card(second)],
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(second)]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached(&s), [energy[0]]);
        assert_eq!(s.state().players[0].bench[1].attached, [energy[1]]);
        assert!(s.state().players[0].bench[0].attached.is_empty());
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_energy_attached_it_cannot_be_played() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[], &[ENERGY_SWITCH]);
        assert_eq!(verdict(&s), Err(Reason::WouldHaveNoEffect));
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn with_one_pokemon_in_play_it_cannot_be_played() {
        let mut s = with_attached_and_hand(MAKUHITA, &[], &[FIGHTING], &[ENERGY_SWITCH]);
        assert_eq!(verdict(&s), Err(Reason::WouldHaveNoEffect));
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn with_only_a_special_energy_attached_it_cannot_be_played() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[MIST], &[ENERGY_SWITCH]);
        assert_eq!(verdict(&s), Err(Reason::WouldHaveNoEffect));
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn a_special_energy_is_never_offered() {
        let mut s = with_attached_and_hand(MAKUHITA, &[MAKUHITA], &[MIST, FIGHTING], &[ENERGY_SWITCH]);
        let [mist, fighting] = attached(&s)[..] else {
            panic!("two Energy attached")
        };
        play(&mut s).unwrap();
        // The Basic Fighting Energy is the only option, and Mist Energy stays.
        assert_eq!(answer_only(&mut s).options, [Pick::Card(fighting)]);
        answer_only(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached(&s), [mist]);
        assert_eq!(s.state().players[0].bench[0].attached, [fighting]);
        assert_checks(&s);
    }

    /// Riolu Active with Makuhita and Riolu on the Bench, Energy Switch and 2 Basic Fighting
    /// Energy in hand.
    fn riolu_board() -> Session<'static> {
        with_attached_and_hand(
            RIOLU,
            &[MAKUHITA, RIOLU],
            &[],
            &[ENERGY_SWITCH, FIGHTING, FIGHTING],
        )
    }

    #[test]
    fn two_basic_fighting_energy_on_one_riolu_are_one_option() {
        // Attached in the same action: alike in everything a rule reads (`docs/engine.md`,
        // "Duplicate options").
        let mut s = with_on_active(&riolu_board(), 0, &[FIGHTING, FIGHTING]);
        let energy = attached(&s);
        assert_eq!(energy.len(), 2);
        play(&mut s).unwrap();
        // The Energy is one option, asked: the first is moved; then where to.
        assert_eq!(answer_only(&mut s).options, [Pick::Card(energy[0])]);
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!(choice.kind, ChoiceKind::InPlay);
        s.answer(&[Pick::Card(benched(&s, 0))]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached(&s), [energy[1]]);
        assert_eq!(s.state().players[0].bench[0].attached, [energy[0]]);
        assert_checks(&s);
    }

    #[test]
    fn basic_fighting_energy_on_riolu_and_on_makuhita_are_two_options() {
        let s = riolu_board();
        let riolu = s.state().players[0].active.as_ref().unwrap().stack[0];
        let makuhita = benched(&s, 0);
        let [a, b] = in_hand(&s, FIGHTING)[..] else {
            panic!()
        };
        let onto = |card, on| ChangeKind::Move {
            cards: vec![card],
            to: Loc {
                zone: Zone::Attached { on },
                player: None,
            },
        };
        let mut s = with_changes(&s, vec![onto(a, riolu), onto(b, makuhita)]);
        play(&mut s).unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!(choice.kind, ChoiceKind::Attached);
        assert_eq!(choice.options, [Pick::Card(a), Pick::Card(b)]);
        assert!(choice.alike.is_empty());
        assert_checks(&s);
    }
}
