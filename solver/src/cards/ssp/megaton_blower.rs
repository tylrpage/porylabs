// Megaton Blower (SSP-182), ACE SPEC: "Discard all Pokémon Tools and Special Energy from all of your
// opponent's Pokémon, and discard a Stadium in play." With none of the three in play it can't be
// played; else it does as much as it can (2024-11-07,
// https://compendium.pokegym.net/ruling/2064/ and https://compendium.pokegym.net/ruling/2065/).

card! {
    name: "Megaton Blower",
    print: "SSP-182",
    review: Draft,
    item: leaves_play(
        attached(pokemon_tool().or(special_energy()), all(), every(pokemon_in_play(Opponents))),
        Discard,
    )
    .then(leaves_play(the_stadium(), Discard)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const BLOWER: &str = "SSP-182";
    const MAKUHITA: &str = "MEG-72";
    const AIR_BALLOON: &str = "ASC-181";
    const MIST_ENERGY: &str = "TEF-161";
    const FIGHTING: &str = "MEE-14";

    /// Each player's cards moved from their hand, one of a print each.
    fn moved(s: &Session, player: usize, print: &str, zone: impl Fn(Id) -> Zone) -> (Session<'static>, Id) {
        let me = &s.state().players[player];
        let mut hand = me.hand.iter().copied();
        let card = hand.find(|&id| s.state().print_of(id) == Some(print)).unwrap();
        let on = me.bench.first().or(me.active.as_ref()).unwrap().stack[0];
        let to = Loc {
            zone: zone(on),
            player: None,
        };
        (
            with_changes(
                s,
                vec![ChangeKind::Move {
                    cards: vec![card],
                    to,
                }],
            ),
            card,
        )
    }

    fn board() -> Session<'static> {
        let yours = [MAKUHITA, BLOWER, AIR_BALLOON, PLAIN_STADIUM];
        let theirs = [MAKUHITA, MAKUHITA, AIR_BALLOON, MIST_ENERGY, FIGHTING];
        let s = facing(&yours, 0, &theirs, 1);
        with_on_active(&s, 1, &[FIGHTING])
    }

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, BLOWER)[0];
        s.submit(Command::PlayCard { card })
    }

    #[test]
    fn it_discards_the_opponents_tools_and_special_energy_and_the_stadium() {
        let s = with_on_active(&board(), 0, &[AIR_BALLOON]);
        let attached = |on| Zone::Attached { on };
        let (s, tool) = moved(&s, 1, AIR_BALLOON, attached);
        let (s, mist) = moved(&s, 1, MIST_ENERGY, attached);
        let (mut s, stadium) = moved(&s, 0, PLAIN_STADIUM, |_| Zone::Stadium);
        play(&mut s).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[1].discard, [tool, mist]);
        assert!(s.state().players[0].discard.contains(&stadium));
        // Your Tool and their Basic Energy stay.
        let on = |p: usize| s.state().players[p].active.as_ref().unwrap().attached.len();
        assert_eq!((on(0), on(1)), (1, 1));
        assert_checks(&s);
    }

    /// Played by the opponent on their turn: your Tool, and the Stadium into its owner's pile.
    #[test]
    fn the_opponents_discards_yours_and_the_stadium_whoevers_it_is() {
        for owner in [0, 1] {
            let yours = [MAKUHITA, AIR_BALLOON, PLAIN_STADIUM];
            let theirs = [MAKUHITA, BLOWER, PLAIN_STADIUM];
            let s = with_on_active(&facing(&yours, 0, &theirs, 0), 0, &[AIR_BALLOON]);
            let (mut s, stadium) = moved(&s, owner, PLAIN_STADIUM, |_| Zone::Stadium);
            s.submit(Command::EndTurn).unwrap();
            while s.pause() != &Pause::Commands(1) {
                s.roll().unwrap();
            }
            let hand = s.state().players[1].hand.clone();
            let is_blower = |id: &&Id| s.state().print_of(**id) == Some(BLOWER);
            let card = *hand.iter().find(is_blower).unwrap();
            s.submit(Command::PlayCard { card }).unwrap();
            assert!(s.state().stadium.is_empty());
            assert!(s.state().players[owner].discard.contains(&stadium));
            assert!(attached_to(&s, your_active(&s)).is_empty());
            assert_checks(&s);
        }
    }

    #[test]
    fn the_stadium_alone_is_enough_and_with_none_of_the_three_it_cannot_be_played() {
        let mut s = with_on_active(&board(), 0, &[AIR_BALLOON]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        let (mut s, stadium) = moved(&s, 0, PLAIN_STADIUM, |_| Zone::Stadium);
        play(&mut s).unwrap();
        assert!(s.state().players[0].discard.contains(&stadium));
        assert_checks(&s);
    }
}
