// Mega Rayquaza ex (DLR-84), Ability Ruler's Roar: "Once during your turn, when you play this Pokémon
// from your hand onto your Bench, you may use this Ability. Look at the top 4 cards of your deck and
// attach a Basic Energy card you find there to this Pokémon. Shuffle the other cards and put them on the
// bottom of your deck." Attack Storm Emerald {R}{L}{C}, damage "50×": "This attack does 50 damage for each
// Fire Energy and each Lightning Energy attached to all of your Pokémon."
// It may attach none, though it sees one: only its player sees the cards, as in a search for a card of a
// kind (2008-05-08, https://compendium.pokegym.net/ruling/903/). An Energy that provides every type, 1 at
// a time, counts once for the damage, as in a goal's Energy in total. The compendium has nothing on the card (searched 2026-12-23).

card! {
    name: "Mega Rayquaza ex",
    print: "DLR-84",
    review: Draft,
    ability: once_per_turn(look_at_top(4, basic_energy(), up_to(1), this_pokemon(), OnTheBottom))
        .when_played_from_hand_to_bench()
        .may(),
    attack "Storm Emerald": damage_for_each(
        50,
        energy_attached(&[Fire, Lightning], pokemon_in_play(Yours)),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, DeckPos, Loc, Zone};

    const RAYQUAZA: &str = "DLR-84";
    const MAKUHITA: &str = "MEG-72";
    const BELDUM: &str = "CRI-59"; // Metal, 70 HP
    const FIRE: &str = "MEE-2";
    const LIGHTNING: &str = "MEE-4";
    const PSYCHIC: &str = "MEE-5";
    const PRISM: &str = "ASC-216"; // every type, 1 at a time, on a Basic Pokémon
    const MIST: &str = "TEF-161"; // Colorless

    /// Mega Rayquaza ex played from the hand onto the Bench, its Ability used or not.
    fn played(deck: &[&str], used: bool) -> (Session<'static>, Id) {
        let mut s = with_in_deck(MAKUHITA, &[], &[RAYQUAZA], deck);
        let card = in_hand(&s, RAYQUAZA)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        assert_eq!(asked(&s, ChoiceKind::May), (vec![card], 0, 1));
        s.answer(&[Pick::Card(card)][..used as usize]).unwrap();
        (s, card)
    }

    #[test]
    fn it_attaches_one_basic_energy_among_the_top_4_to_itself() {
        // More Energy than it may take, and a Special one.
        let (mut s, rayquaza) = played(&[FIRE, LIGHTNING, MIST], true);
        s.call(Outcome::Cards(prints(&[FIRE, LIGHTNING, MIST, MAKUHITA])))
            .unwrap();
        let (found, min, max) = asked(&s, ChoiceKind::Search);
        let named: Vec<_> = found.iter().map(|&id| s.state().print_of(id).unwrap()).collect();
        assert_eq!((named, min, max), (vec![FIRE, LIGHTNING], 0, 1));
        let others: Vec<Id> = s.state().players[0].pending.clone();
        let others = others.into_iter().filter(|&id| id != found[1]).collect();
        pick(&mut s, &found[1..]);
        // No choice of a Pokémon, and no shuffle of the deck.
        assert_eq!(s.pause(), &Pause::Commands(0));
        let onto = Loc {
            zone: Zone::Attached { on: rayquaza },
            player: None,
        };
        assert_eq!(
            last_changes(&s)[1..],
            [
                ChangeKind::Move {
                    cards: vec![found[1]],
                    to: onto
                },
                ChangeKind::ToDeck {
                    cards: others,
                    pos: DeckPos::BottomGroup
                },
            ]
        );
        let me = &s.state().players[0];
        assert_eq!((me.deck.size(), &me.deck.bottom_groups), (45, &vec![3]));
        assert!(me.pending.is_empty());
        assert_checks(&s);
        // It isn't the turn's attachment.
        let attach =
            |(c, v): &(Command, Result<(), _>)| matches!(c, Command::AttachEnergy { .. }) && v.is_ok();
        assert!(!s.legal_commands().iter().any(attach));
        assert!(!crate::game::queries::energy_attached_this_turn(s.state(), 0));
    }

    #[test]
    fn with_no_basic_energy_among_them_all_4_go_to_the_bottom() {
        let (mut s, rayquaza) = played(&[FIRE, MIST], true);
        s.call(Outcome::Cards(prints(&[MIST, MAKUHITA, MAKUHITA, MAKUHITA])))
            .unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        let me = &s.state().players[0];
        assert_eq!((me.deck.size(), &me.deck.bottom_groups), (46, &vec![4]));
        assert!(attached_to(&s, rayquaza).is_empty());
        assert_checks(&s);
    }

    #[test]
    fn you_may_attach_none_and_may_leave_the_ability() {
        let (mut s, rayquaza) = played(&[FIRE], true);
        s.call(Outcome::Cards(prints(&[FIRE, MAKUHITA, MAKUHITA, MAKUHITA])))
            .unwrap();
        s.answer(&[]).unwrap();
        assert!(attached_to(&s, rayquaza).is_empty());
        assert_eq!(s.state().players[0].deck.bottom_groups, [4]);
        assert_checks(&s);

        let (s, _) = played(&[FIRE], false);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].deck.bottom_groups.is_empty());
    }

    #[test]
    fn storm_emerald_counts_fire_and_lightning_on_all_your_pokemon() {
        let yours = [RAYQUAZA, BELDUM, FIRE, LIGHTNING, PRISM, FIRE, PSYCHIC];
        let s = facing_going_second(&yours, 1, &[BELDUM, FIRE], 0);
        let on = benched(&s, 0)[0];
        let bench = ChangeKind::Move {
            cards: vec![in_hand(&s, FIRE)[1], in_hand(&s, PSYCHIC)[0]],
            to: Loc {
                zone: Zone::Attached { on },
                player: None,
            },
        };
        let s = with_on_active(&with_changes(&s, vec![bench]), 0, &[FIRE, LIGHTNING, PRISM]);
        // The opponent's own Fire Energy isn't on your Pokémon.
        let mut s = with_on_active(&s, 1, &[FIRE]);
        let pokemon = opponents_active(&s);
        // 2 Fire, 1 Lightning, and Prism Energy once: 4. The Psychic isn't one.
        let damage = ChangeKind::Damage { pokemon, amount: 200 };
        assert_eq!(attack(&mut s, 0), [damage]);
        assert_checks(&s);
    }
}
