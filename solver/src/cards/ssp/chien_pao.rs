// Chien-Pao (SSP-56), Ability Snow Sink: "When you play this Pokémon from your hand onto your Bench
// during your turn, you may discard a Stadium in play."
// Attack Icicle Loop {W}{W}{C}, 120: "Put an Energy attached to this Pokémon into your hand." It
// comes after the damage (2024-07-11, https://compendium.pokegym.net/ruling/2002/).
// With no Stadium in play the Ability isn't offered (it would do nothing), as for Dudunsparce.

card! {
    name: "Chien-Pao",
    print: "SSP-56",
    review: Draft,
    ability: Ability::from(Script::from(leaves_play(the_stadium(), Discard)))
        .when_played_from_hand_to_bench()
        .may(),
    attack "Icicle Loop": leaves_play(attached(energy(), 1, this_pokemon()), Hand),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::action::{ChangeKind, Loc, Zone};

    const CHIEN_PAO: &str = "SSP-56";
    const WATER: &str = "MEE-3";
    const PSYCHIC: &str = "MEE-5";
    const MAKUHITA: &str = "MEG-72";

    /// Chien-Pao in your hand, and a Stadium in play: `player`'s, or none.
    fn with_stadium(player: Option<usize>) -> Session<'static> {
        let s = facing(
            &[MAKUHITA, CHIEN_PAO, PLAIN_STADIUM],
            0,
            &[MAKUHITA, PLAIN_STADIUM],
            0,
        );
        let Some(player) = player else { return s };
        let hand = &s.state().players[player].hand;
        let stadium = hand
            .iter()
            .find(|&&id| s.state().print_of(id) == Some(PLAIN_STADIUM));
        let change = ChangeKind::Move {
            cards: vec![*stadium.unwrap()],
            to: Loc {
                zone: Zone::Stadium,
                player: None,
            },
        };
        with_changes(&s, vec![change])
    }

    #[test]
    fn played_onto_the_bench_it_may_discard_the_stadium_whoevers_it_is() {
        for player in [0, 1] {
            let mut s = with_stadium(Some(player));
            let stadium = s.state().stadium.clone();
            let card = in_hand(&s, CHIEN_PAO)[0];
            s.submit(Command::PlayBasic { card }).unwrap();
            s.answer(&[Pick::Card(card)]).unwrap();
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert!(s.state().stadium.is_empty());
            assert_eq!(s.state().players[player].discard, stadium);
            assert!(s.state().players[1 - player].discard.is_empty());
            assert_checks(&s);
        }
    }

    #[test]
    fn declined_the_stadium_stays_and_with_none_it_is_not_offered() {
        let mut s = with_stadium(Some(1));
        let card = in_hand(&s, CHIEN_PAO)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(s.state().stadium.len(), 1);

        let mut s = with_stadium(None);
        let card = in_hand(&s, CHIEN_PAO)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn icicle_loop_does_120_then_puts_the_energy_chosen_into_your_hand() {
        let yours = [CHIEN_PAO, WATER, WATER, PSYCHIC];
        let s = facing_going_second(&yours, 0, &[MAKUHITA, MAKUHITA], 1);
        let mut s = with_on_active(&s, 0, &yours[1..]);
        let target = opponents_active(&s);
        let on = s.state().players[0].active.as_ref().unwrap().attached.clone();
        assert_eq!(
            attack_choosing(&mut s, 0, &[on[2]]),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 120
                },
                ChangeKind::Move {
                    cards: vec![on[2]],
                    to: Loc {
                        zone: Zone::Hand,
                        player: None
                    }
                },
            ]
        );
        assert_eq!(in_hand(&s, PSYCHIC), [on[2]]);
        assert_checks(&s);
    }
}
