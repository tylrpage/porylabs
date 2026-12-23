// Forest of Vitality (ASC-188): "Each player's {G} Pokémon can evolve into {G} Pokémon during the
// turn they play those Pokémon, except during their first turn."
// Bulbasaur into Ivysaur into Mega Venusaur ex in one turn, and not on a player's first turn (TPCi
// Rules Team, Mega Evolution FAQ, 2025-09-25: "on the turn it comes into play", so one an effect
// puts into play counts too).

card! {
    name: "Forest of Vitality",
    print: "ASC-188",
    review: Draft,
    stadium: can_evolve_the_turn_played(pokemon().of_type(Grass))
        .to(each_pokemon_in_play().that(pokemon().of_type(Grass))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const FOREST: &str = "ASC-188";
    const OTHER_STADIUM: &str = "ASC-197"; // Nighttime Mine
    const BULBASAUR: &str = "MEG-1";
    const IVYSAUR: &str = "MEG-2"; // Stage 1
    const MEGA_VENUSAUR_EX: &str = "MEG-3"; // Stage 2
    const EEVEE: &str = "DLR-78"; // {C}, no Ability
    const LEAFEON: &str = "PRE-5"; // Stage 1 {G}, from Eevee
    const KARRABLAST: &str = "JTG-9"; // {G}, no Ability
    const ESCAVALIER: &str = "BLK-60"; // Stage 1 {M}, from Karrablast
    const RARE_CANDY: &str = "MEG-125";
    const POFFIN: &str = "ASC-184"; // Buddy-Buddy Poffin
    const SNIVY: &str = "BLK-1"; // {G}, 70 HP
    const SERVINE: &str = "BLK-2"; // Stage 1 {G}
    const MAKUHITA: &str = "MEG-72";

    /// Your turn 2 going second (the first turn you can evolve), Makuhita Active, `hand` in hand.
    fn turn_2(hand: &[&str]) -> Session<'static> {
        let mut s = with_in_deck(MAKUHITA, &[], hand, &[]);
        next_turn(&mut s, MAKUHITA);
        s
    }

    fn play(s: &mut Session, print: &str) {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    fn bench(s: &mut Session, print: &str) -> Id {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        card
    }

    fn evolve(s: &mut Session, print: &str, onto: Id) -> Result<(), Reason> {
        let card = in_hand(s, print)[0];
        s.submit(Command::Evolve { card, onto })
    }

    #[test]
    fn a_basic_evolves_to_its_stage_2_the_turn_it_is_played() {
        let mut s = turn_2(&[FOREST, BULBASAUR, IVYSAUR, MEGA_VENUSAUR_EX]);
        play(&mut s, FOREST);
        let bulbasaur = bench(&mut s, BULBASAUR);
        evolve(&mut s, IVYSAUR, bulbasaur).unwrap();
        evolve(&mut s, MEGA_VENUSAUR_EX, bulbasaur).unwrap();
        assert_eq!(s.state().players[0].bench[0].stack.len(), 3);
        assert_checks(&s);
    }

    #[test]
    fn it_works_for_a_pokemon_played_before_it() {
        let mut s = turn_2(&[FOREST, BULBASAUR, IVYSAUR]);
        let bulbasaur = bench(&mut s, BULBASAUR);
        assert_eq!(
            evolve(&mut s, IVYSAUR, bulbasaur),
            Err(Reason::PutIntoPlayThisTurn)
        );
        play(&mut s, FOREST);
        evolve(&mut s, IVYSAUR, bulbasaur).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn not_on_either_players_first_turn() {
        let going_second = with_in_deck(BULBASAUR, &[], &[FOREST, IVYSAUR], &[]);
        let going_first = facing(&[BULBASAUR, FOREST, IVYSAUR], 0, &[MAKUHITA], 0);
        for mut s in [going_first, going_second] {
            // A Stadium may be played on the first turn.
            play(&mut s, FOREST);
            let bulbasaur = your_active(&s);
            assert_eq!(evolve(&mut s, IVYSAUR, bulbasaur), Err(Reason::FirstTurn));
        }
    }

    #[test]
    fn once_it_leaves_play_the_next_evolution_waits() {
        let mut s = turn_2(&[FOREST, BULBASAUR, IVYSAUR, MEGA_VENUSAUR_EX]);
        play(&mut s, FOREST);
        let bulbasaur = bench(&mut s, BULBASAUR);
        evolve(&mut s, IVYSAUR, bulbasaur).unwrap();
        let forest = s.state().stadium.clone();
        let mut s = with_in_discard(&s, &forest);
        assert_eq!(
            evolve(&mut s, MEGA_VENUSAUR_EX, bulbasaur),
            Err(Reason::PutIntoPlayThisTurn)
        );
    }

    #[test]
    fn both_pokemon_have_to_be_grass() {
        let mut s = turn_2(&[FOREST, EEVEE, LEAFEON, KARRABLAST, ESCAVALIER]);
        play(&mut s, FOREST);
        // {C} into {G}, and {G} into {M}.
        for (basic, stage_1) in [(EEVEE, LEAFEON), (KARRABLAST, ESCAVALIER)] {
            let onto = bench(&mut s, basic);
            assert_eq!(evolve(&mut s, stage_1, onto), Err(Reason::PutIntoPlayThisTurn));
        }
    }

    #[test]
    fn a_pokemon_put_into_play_by_an_effect_may_evolve_too() {
        let mut s = with_in_deck(MAKUHITA, &[], &[FOREST, POFFIN, SERVINE], &[SNIVY]);
        next_turn(&mut s, MAKUHITA);
        play(&mut s, FOREST);
        let card = in_hand(&s, POFFIN)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        find(&mut s, &[SNIVY]);
        let snivy = benched(&s, 0)[0];
        evolve(&mut s, SERVINE, snivy).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn a_pokemon_devolved_this_turn_still_cannot_evolve() {
        let mut s = turn_2(&[FOREST, BULBASAUR, IVYSAUR]);
        play(&mut s, FOREST);
        let bulbasaur = bench(&mut s, BULBASAUR);
        evolve(&mut s, IVYSAUR, bulbasaur).unwrap();
        let ivysaur = *s.state().players[0].bench[0].stack.last().unwrap();
        // As an effect that devolves it leaves it: Ivysaur back in the hand.
        let back = ChangeKind::Move {
            cards: vec![ivysaur],
            to: Loc {
                zone: Zone::Hand,
                player: None,
            },
        };
        let mut s = with_changes(&s, vec![back]);
        assert_eq!(evolve(&mut s, IVYSAUR, bulbasaur), Err(Reason::DevolvedThisTurn));
    }

    /// "the text on Rare Candy specifically prevents it" (TPCi Rules Team, 2023-03-30, of Adaptive
    /// Evolution; the same of the Stadium Broken Time-Space, 2011-06-09).
    #[test]
    fn rare_candys_own_limits_stand() {
        let mut s = turn_2(&[FOREST, BULBASAUR, RARE_CANDY, MEGA_VENUSAUR_EX]);
        play(&mut s, FOREST);
        bench(&mut s, BULBASAUR);
        let card = in_hand(&s, RARE_CANDY)[0];
        assert_eq!(s.submit(Command::PlayCard { card }), Err(Reason::ConditionNotMet));
        // On one from an earlier turn it works as ever.
        next_turn(&mut s, MAKUHITA);
        s.submit(Command::PlayCard { card }).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(s.state().players[0].bench[0].stack.len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn it_works_whoever_played_it() {
        let s = facing_going_second(&[MAKUHITA, BULBASAUR, IVYSAUR], 0, &[MAKUHITA, FOREST], 0);
        // The opponent's own, from their hand.
        let theirs = s.state().players[1].hand.iter();
        let forest = *theirs
            .clone()
            .find(|&&id| s.state().print_of(id) == Some(FOREST))
            .unwrap();
        let put = ChangeKind::Move {
            cards: vec![forest],
            to: Loc {
                zone: Zone::Stadium,
                player: None,
            },
        };
        let mut s = with_changes(&s, vec![put]);
        s.submit(Command::EndTurn).unwrap();
        while s.pause() != &Pause::Commands(0) {
            match s.pause() {
                Pause::Chance(_) => s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap(),
                _ => s.submit(Command::EndTurn).unwrap(),
            }
        }
        let bulbasaur = bench(&mut s, BULBASAUR);
        evolve(&mut s, IVYSAUR, bulbasaur).unwrap();
    }

    #[test]
    fn another_stadium_ends_it() {
        let mut s = turn_2(&[FOREST, OTHER_STADIUM, BULBASAUR, IVYSAUR]);
        play(&mut s, FOREST);
        next_turn(&mut s, MAKUHITA);
        play(&mut s, OTHER_STADIUM);
        let bulbasaur = bench(&mut s, BULBASAUR);
        assert_eq!(
            evolve(&mut s, IVYSAUR, bulbasaur),
            Err(Reason::PutIntoPlayThisTurn)
        );
    }
}
