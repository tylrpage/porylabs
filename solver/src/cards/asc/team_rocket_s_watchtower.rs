// Team Rocket's Watchtower (ASC-210): "Colorless Pokémon in play (both yours and your opponent's)
// have no Abilities." A restriction worked out first, with the other Ability removers
// (`docs/engine.md`, "Restrictions").
// Meowth ex put onto the Bench has no Ability to use (2026-04-16,
// https://compendium.pokegym.net/ruling/2334/); a card in the hand keeps its own (2025-05-29,
// https://compendium.pokegym.net/ruling/2147/).

card! {
    name: "Team Rocket's Watchtower",
    print: "ASC-210",
    review: Draft,
    stadium: no_abilities().to(each_pokemon_in_play().that(pokemon().of_type(Colorless))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::continuous::ability_removed;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::action::{ChangeKind, Loc, Zone};

    const WATCHTOWER: &str = "ASC-210";
    const DUDUNSPARCE: [&str; 2] = ["JTG-120", "PRE-80"]; // Colorless, an Ability used from play
    const BLAZIKEN_EX: [&str; 3] = ["DRI-40", "JTG-23", "JTG-24"]; // Fire, an Ability used from play
    const MEOWTH_EX: &str = "POR-62"; // Colorless, an Ability when Benched from the hand
    const CHIEN_PAO: &str = "SSP-56"; // Water, an Ability when Benched from the hand
    const FIRE: &str = "MEE-2";
    const MAKUHITA: &str = "MEG-72";

    fn play(s: &mut Session) {
        let card = in_hand(s, WATCHTOWER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    fn ability(s: &Session) -> Option<Result<(), Reason>> {
        let pokemon = your_active(s);
        let mut all = s.legal_commands().into_iter();
        all.find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, v)| v)
    }

    #[test]
    fn a_colorless_pokemon_has_no_ability_and_another_keeps_its_own() {
        let (mut s, _) = with_discard_pile(&DUDUNSPARCE, &[], &[WATCHTOWER], &[]);
        assert_eq!(ability(&s), Some(Ok(())));
        play(&mut s);
        assert_eq!(ability(&s), Some(Err(Reason::AbilitiesRemoved)));
        assert_checks(&s);

        let (mut s, _) = with_discard_pile(&BLAZIKEN_EX, &[], &[WATCHTOWER], &[FIRE]);
        play(&mut s);
        assert_eq!(ability(&s), Some(Ok(())));
    }

    #[test]
    fn the_opponents_colorless_pokemon_lose_theirs_too() {
        for (print, removed) in [(MEOWTH_EX, Some(Reason::AbilitiesRemoved)), (CHIEN_PAO, None)] {
            let mut s = facing(&[MAKUHITA, WATCHTOWER], 0, &[print, print], 1);
            let theirs = [opponents_active(&s), benched(&s, 1)[0]];
            assert_eq!(theirs.map(|p| ability_removed(&s, p)), [None, None]);
            play(&mut s);
            let now = theirs.map(|p| ability_removed(&s, p));
            assert_eq!(now, [removed, removed], "{print}");
        }
    }

    /// The opponent's Stadium: yours too, and one Benched from the hand has none once in play.
    #[test]
    fn a_colorless_pokemon_put_onto_the_bench_has_no_ability_to_use() {
        for (print, asks) in [(MEOWTH_EX, false), (CHIEN_PAO, true)] {
            let s = facing(&[MAKUHITA, print], 0, &[MAKUHITA, WATCHTOWER], 0);
            let theirs = s.state().players[1].hand.iter().copied();
            let stadium = theirs.filter(|&id| s.state().print_of(id) == Some(WATCHTOWER));
            let change = ChangeKind::Move {
                cards: stadium.collect(),
                to: Loc {
                    zone: Zone::Stadium,
                    player: None,
                },
            };
            let mut s = with_changes(&s, vec![change]);
            let card = in_hand(&s, print)[0];
            s.submit(Command::PlayBasic { card }).unwrap();
            assert_eq!(s.pause() != &Pause::Commands(0), asks, "{print}");
        }
    }
}
