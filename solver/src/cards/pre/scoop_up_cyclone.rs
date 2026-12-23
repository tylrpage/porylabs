// Scoop Up Cyclone (PRE-128), ACE SPEC: "Put 1 of your Pokémon and all attached cards into your
// hand." Every stage goes to the hand (2020-04-30, of Scoop Up,
// https://compendium.pokegym.net/ruling/1163/).

card! {
    name: "Scoop Up Cyclone",
    print: "PRE-128",
    review: Draft,
    item: leaves_play(whole(choose(1, pokemon_in_play(Yours))), Hand),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::action::{ActionKind, ChangeKind, EndReason, Loc, Zone};

    const CYCLONE: &str = "PRE-128";
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73";
    const BUDEW: &str = "PRE-4";
    const FIGHTING: &str = "MEE-14";
    const AIR_BALLOON: &str = "ASC-181";

    /// Hariyama over Makuhita, with an Energy and a Tool, Active; up to 2 Benched.
    fn ready(bench: usize) -> Session<'static> {
        let yours = [
            MAKUHITA,
            MAKUHITA,
            BUDEW,
            CYCLONE,
            HARIYAMA,
            FIGHTING,
            AIR_BALLOON,
        ];
        let s = facing(&yours, bench, &[MAKUHITA], 0);
        with_on_active(&s, 0, &yours[4..])
    }

    fn play(s: &mut Session) {
        let card = in_hand(s, CYCLONE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    #[test]
    fn the_active_with_every_stage_and_card_goes_to_the_hand_and_you_choose_a_new_one() {
        let mut s = ready(2);
        let active = s.state().players[0].active.clone().unwrap();
        let bench = benched(&s, 0);
        play(&mut s);
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        let all = [active.stack[0], bench[0], bench[1]].map(Pick::Card);
        assert_eq!(
            (choice.kind, choice.options, choice.min, choice.max),
            (ChoiceKind::InPlay, all.to_vec(), 1, 1)
        );
        s.answer(&[all[0].clone()]).unwrap();
        // The Item leaves the hand first.
        let cards = [active.stack, active.attached].concat();
        assert_eq!(
            last_changes(&s)[1],
            ChangeKind::Move {
                cards: cards.clone(),
                to: Loc {
                    zone: Zone::Hand,
                    player: None
                }
            }
        );
        assert!(cards.iter().all(|id| s.state().players[0].hand.contains(id)));
        s.answer(&[Pick::Card(bench[1])]).unwrap();
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack, [bench[1]]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }

    #[test]
    fn a_pokemon_played_again_is_new_it_cannot_evolve_that_turn() {
        let yours = [
            MAKUHITA, MAKUHITA, CYCLONE, HARIYAMA, FIGHTING, FIGHTING, FIGHTING,
        ];
        let deck = vec![
            (MAKUHITA.into(), 2),
            (CYCLONE.into(), 1),
            (HARIYAMA.into(), 1),
            (FIGHTING.into(), 56),
        ];
        let mut s = your_turn_1_going_second(deck, &yours, 1, &[FIGHTING; 6], FIGHTING);
        next_turn(&mut s, FIGHTING);
        let onto = benched(&s, 0)[0];
        let card = in_hand(&s, HARIYAMA)[0];
        let evolve = Command::Evolve { card, onto };
        assert!(s.legal_commands().contains(&(evolve.clone(), Ok(()))));
        play(&mut s);
        s.answer(&[Pick::Card(onto)]).unwrap();
        s.submit(Command::PlayBasic { card: onto }).unwrap();
        assert!(!s.legal_commands().contains(&(evolve, Ok(()))));
        assert_checks(&s);
    }

    #[test]
    fn with_your_only_pokemon_you_have_none_left_and_lose() {
        let mut s = ready(0);
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        play(&mut s);
        s.answer(&[Pick::Card(active)]).unwrap();
        assert_eq!(s.pause(), &Pause::Ended);
        assert_eq!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::EndGame {
                winner: Some(1),
                reason: EndReason::NoPokemon
            }
        );
        assert_checks(&s);
    }
}
