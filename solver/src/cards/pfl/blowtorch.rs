// Blowtorch (PFL-86): "You can use this card only if you discard a Basic Fire Energy card from your
// hand. Discard a Pokémon Tool or Special Energy card from 1 of your opponent's Pokémon, or discard
// a Stadium in play."

card! {
    name: "Blowtorch",
    print: "PFL-86",
    review: Draft,
    item: only_if(discard(Hand, 1).of(basic_energy().of_type(Fire))).then(choose_one([
        leaves_play(
            attached(
                pokemon_tool().or(special_energy()),
                1,
                choose(1, pokemon_in_play(Opponents)),
            ),
            Discard,
        ),
        leaves_play(the_stadium(), Discard),
    ])),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const BLOWTORCH: &str = "PFL-86";
    const FIRE: &str = "MEE-2";
    const MAKUHITA: &str = "MEG-72";
    const AIR_BALLOON: &str = "ASC-181";
    const MIST_ENERGY: &str = "TEF-161";

    fn board(on_theirs: &[&str]) -> Session<'static> {
        let yours = [MAKUHITA, BLOWTORCH, FIRE, PLAIN_STADIUM];
        let theirs = [MAKUHITA, MAKUHITA, AIR_BALLOON, MIST_ENERGY];
        with_on_active(&facing(&yours, 0, &theirs, 1), 1, on_theirs)
    }

    fn with_a_stadium(s: &Session) -> Session<'static> {
        let change = ChangeKind::Move {
            cards: in_hand(s, PLAIN_STADIUM),
            to: Loc {
                zone: Zone::Stadium,
                player: None,
            },
        };
        with_changes(s, vec![change])
    }

    /// Played, the Fire Energy discarded.
    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, BLOWTORCH)[0];
        s.submit(Command::PlayCard { card })
    }

    #[test]
    fn it_discards_a_tool_or_a_special_energy_from_the_pokemon_chosen() {
        for at in [0, 1] {
            let mut s = board(&[AIR_BALLOON, MIST_ENERGY]);
            let fire: Vec<Id> = in_hand(&s, FIRE);
            let theirs = opponents_active(&s);
            let on = s.state().players[1].active.as_ref().unwrap().attached.clone();
            play(&mut s).unwrap();
            // The only Pokémon with one, then which of the two.
            while s.pause() != &Pause::Commands(0) {
                let Pause::Choice(choice) = s.pause().clone() else {
                    panic!("{:?}", s.pause())
                };
                let pick = match choice.options.contains(&Pick::Card(on[at])) {
                    true => Pick::Card(on[at]),
                    false => choice.options[0].clone(),
                };
                assert!(choice.options.len() == 1 || pick == Pick::Card(on[at]));
                assert!(choice.options != [Pick::Card(theirs)] || choice.min == 1);
                s.answer(&[pick]).unwrap();
            }
            assert_eq!(s.state().players[1].discard, [on[at]]);
            assert!(s.state().players[0].discard.contains(&fire[0]));
            assert_checks(&s);
        }
    }

    #[test]
    fn it_discards_the_stadium_when_nothing_else_can_go() {
        let mut s = with_a_stadium(&board(&[]));
        play(&mut s).unwrap();
        answer_only_choices(&mut s);
        assert!(s.state().stadium.is_empty());
        assert_checks(&s);
    }

    /// With a Tool there too, the Stadium may be the one: the Tool stays.
    #[test]
    fn with_both_there_it_discards_the_stadium_or_the_tool() {
        for mode in [0, 1] {
            let mut s = with_a_stadium(&board(&[AIR_BALLOON]));
            play(&mut s).unwrap();
            // The cost first: the only Fire Energy.
            let choice = loop {
                let Pause::Choice(choice) = s.pause().clone() else {
                    panic!("{:?}", s.pause())
                };
                if choice.options.len() == 2 {
                    break choice;
                }
                s.answer(&choice.options).unwrap();
            };
            s.answer(&[choice.options[mode].clone()]).unwrap();
            answer_only_choices(&mut s);
            let tools = s.state().players[1].active.as_ref().unwrap().attached.len();
            assert_eq!((tools, s.state().stadium.len()), (mode, 1 - mode));
            assert_checks(&s);
        }
    }

    #[test]
    fn with_nothing_to_discard_or_no_fire_energy_it_cannot_be_played() {
        assert_eq!(play(&mut board(&[])), Err(Reason::WouldHaveNoEffect));

        let mut s = with_a_stadium(&board(&[]));
        let fire = in_hand(&s, FIRE);
        s = with_in_discard(&s, &fire);
        assert_eq!(play(&mut s), Err(Reason::ConditionNotMet));
    }
}
