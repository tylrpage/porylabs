// Marnie's Grimmsnarl ex (DRI-136), Ability Punk Up: "When you play this Pokémon from your hand to evolve 1
// of your Pokémon during your turn, you may search your deck for up to 5 Basic Darkness Energy cards and
// attach them to your Marnie's Pokémon in any way you like. Then, shuffle your deck."
// Attack Shadow Bullet {D}{D}, 180: "This attack also does 30 damage to 1 of your opponent's Benched
// Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)"

card! {
    name: "Marnie's Grimmsnarl ex",
    print: "DRI-136",
    review: Draft,
    ability: once_per_turn(
        attach(
            Deck,
            basic_energy().of_type(Darkness),
            up_to(5),
            in_any_way(pokemon_in_play(Yours)).that(pokemon().of_trainer("Marnie's")),
        )
        .then(shuffle_deck()),
    )
    .when_played_from_hand_to_evolve()
    .may(),
    attack "Shadow Bullet": damage_to(30, choose(1, benched_pokemon(Opponents))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Session};
    use crate::game::action::{ChangeKind, DeckPos, Loc, Zone};

    const IMPIDIMP: &str = "DRI-134";
    const MORGREM: &str = "DRI-135";
    const GRIMMSNARL_EX: &str = "DRI-136";
    const MORPEKO: &str = "DRI-137"; // Marnie's Morpeko
    const SABLEYE: &str = "TEF-107"; // Darkness, no Marnie's Pokémon
    const MAKUHITA: &str = "MEG-72";
    const MEWTWO: &str = "SCR-59"; // Weakness Darkness
    const DARKNESS: &str = "MEE-7";
    const FIRE: &str = "MEE-2";

    /// Marnie's Grimmsnarl ex put onto the Active Morgrem, `deck` put back into the deck.
    fn evolved(deck: &[&str]) -> Session<'static> {
        let bench: [&[&str]; 2] = [&[MORPEKO], &[SABLEYE]];
        let (s, pile) = with_discard_pile(&[IMPIDIMP, MORGREM], &bench, &[GRIMMSNARL_EX], deck);
        let into = ChangeKind::ToDeck {
            cards: pile,
            pos: DeckPos::Top,
        };
        let mut s = with_changes(&s, vec![into, ChangeKind::Shuffle { player: 0 }]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, GRIMMSNARL_EX)[0];
        let onto = your_active(&s);
        s.submit(Command::Evolve { card, onto }).unwrap();
        s
    }

    fn may(s: &mut Session, yes: bool) {
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(choice.kind, ChoiceKind::May);
        let answer = if yes { choice.options.clone() } else { Vec::new() };
        s.answer(&answer).unwrap();
    }

    #[test]
    fn when_it_evolves_up_to_5_go_to_your_marnies_pokemon_in_any_way() {
        let mut s = evolved(&[DARKNESS, DARKNESS, DARKNESS, DARKNESS, DARKNESS, DARKNESS, FIRE]);
        may(&mut s, true);
        assert_eq!(may_find(&s), (vec![DARKNESS.to_string(); 6], 0, 5));
        find(&mut s, &[DARKNESS; 5]);
        let on = [your_active(&s), benched(&s, 0)[0]];
        for onto in [0, 1, 0, 1, 0] {
            assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 1));
            pick(&mut s, &[on[onto]]);
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(on.map(|id| attached_to(&s, id).len()), [3, 2]);
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn it_finds_fewer_and_you_may_leave_it() {
        let mut s = evolved(&[DARKNESS, DARKNESS]);
        may(&mut s, true);
        assert_eq!(may_find(&s).2, 2);
        find(&mut s, &[DARKNESS]);
        let morpeko = benched(&s, 0)[0];
        pick(&mut s, &[morpeko]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(prints_on(&s, morpeko), [DARKNESS]);
        assert_checks(&s);

        let mut s = evolved(&[DARKNESS, DARKNESS]);
        may(&mut s, false);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(!last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
    }

    #[test]
    fn shadow_bullet_also_does_30_to_1_of_their_benched_pokemon() {
        let yours = [IMPIDIMP, MORGREM, GRIMMSNARL_EX, DARKNESS, DARKNESS];
        let s = facing_going_second(&yours, 0, &[MEWTWO, MEWTWO, MEWTWO], 2);
        let on = your_active(&s);
        let evolved = [MORGREM, GRIMMSNARL_EX].map(|print| ChangeKind::Move {
            cards: in_hand(&s, print),
            to: Loc {
                zone: Zone::Stack { on },
                player: None,
            },
        });
        let s = with_changes(&s, evolved.to_vec());
        let mut s = with_on_active(&s, 0, &yours[3..]);
        let (active, on) = (opponents_active(&s), benched(&s, 1)[1]);
        let damage = |pokemon, amount| ChangeKind::Damage { pokemon, amount };
        // Weakness doubles the Active's only.
        assert_eq!(
            attack_choosing(&mut s, 0, &[on]),
            [damage(active, 360), damage(on, 30)]
        );
        assert_checks(&s);
    }
}
