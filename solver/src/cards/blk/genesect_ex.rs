// Genesect ex (BLK-67), Ability Metallic Signal: "Once during your turn, you may search your deck
// for up to 2 Evolution Metal Pokémon, reveal them, and put them into your hand. Then, shuffle
// your deck."
// Attack Protect Charge {M}{M}{C}, 150: "During your opponent's next turn, this Pokémon takes 30
// less damage from attacks (after applying Weakness and Resistance)."

card! {
    name: "Genesect ex",
    print: "BLK-67",
    review: Draft,
    ability: once_per_turn(
        search(Deck, evolution_pokemon().of_type(Metal), up_to(2), Hand)
            .reveal()
            .then(shuffle_deck()),
    ),
    attack "Protect Charge": during_opponents_next_turn(damage_taken(-30)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::ChangeKind;
    use crate::game::record::Contents;

    const GENESECT_EX: &str = "BLK-67";
    const BELDUM: &str = "TEF-113"; // Metal, Basic
    const METANG: &str = "TEF-114"; // Metal, Stage 1
    const METAGROSS: &str = "TEF-115"; // Metal, Stage 2
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73"; // Fighting, Stage 1
    const METAL: &str = "MEE-8";

    /// Your first deck search resolves the Prize cards before it asks.
    fn roll_chances(s: &mut Session) {
        while let Pause::Chance(_) = s.pause() {
            s.roll().unwrap();
        }
    }

    /// The search's options, after its count is checked: from 0 (the deck is hidden) to `max`.
    fn search_options(s: &mut Session, max: usize) -> Vec<Pick> {
        roll_chances(s);
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(
            (choice.kind, choice.min, choice.max),
            (ChoiceKind::Search, 0, max as u32)
        );
        choice.options.clone()
    }

    fn finds(options: &[Pick], print: &str) -> bool {
        options.contains(&Pick::Print(print.into()))
    }

    /// Your turn 1: 2 Genesect ex in play.
    fn board() -> Session<'static> {
        let deck: Contents = vec![
            (GENESECT_EX.into(), 4),
            (BELDUM.into(), 4),
            (METANG.into(), 4),
            (METAGROSS.into(), 4),
            (HARIYAMA.into(), 4),
            (METAL.into(), 40),
        ];
        let hand = [GENESECT_EX, GENESECT_EX, METAL, METAL, METAL, METAL, METAL];
        your_turn_1(deck, &hand, 1, &[METAL; 6], METAL)
    }

    fn yours(s: &Session) -> Vec<Id> {
        let me = &s.state().players[0];
        me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
    }

    #[test]
    fn metallic_signal_finds_up_to_2_metal_evolution_pokemon() {
        let mut s = board();
        let pokemon = yours(&s)[0];
        s.submit(Command::UseAbility { pokemon }).unwrap();
        let options = search_options(&mut s, 2);
        // Not a Basic Metal Pokémon, an Evolution Pokémon of another type, or a Metal Energy.
        for other in [BELDUM, GENESECT_EX, HARIYAMA, METAL] {
            assert!(!finds(&options, other), "{other}");
        }
        s.answer(&[METANG, METAGROSS].map(|p| Pick::Print(p.into())))
            .unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!((in_hand(&s, METANG).len(), in_hand(&s, METAGROSS).len()), (1, 1));
        assert_checks(&s);
    }

    #[test]
    fn each_genesect_ex_uses_metallic_signal_once_a_turn() {
        let mut s = board();
        for pokemon in yours(&s) {
            s.submit(Command::UseAbility { pokemon }).unwrap();
            search_options(&mut s, 2);
            s.answer(&[]).unwrap();
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert!(s.submit(Command::UseAbility { pokemon }).is_err());
        }
        assert_checks(&s);
    }

    /// The Active of the player whose turn it is uses Protect Charge: its damage. Then the next
    /// turn's draw.
    fn protect_charge(s: &mut Session) -> Option<u32> {
        let damage = attack(s, 0).into_iter().find_map(|c| match c {
            ChangeKind::Damage { amount, .. } => Some(amount),
            _ => None,
        });
        if let Pause::Chance(_) = s.pause() {
            s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        }
        damage
    }

    #[test]
    fn protect_charge_takes_30_off_the_damage_of_the_opponents_next_turn_only() {
        let side = [GENESECT_EX, METAL, METAL, METAL];
        let s = facing_going_second(&side, 0, &side, 0);
        let s = with_on_active(&s, 0, &[METAL; 3]);
        let mut s = with_on_active(&s, 1, &[METAL; 3]);
        // Nothing protects theirs yet; yours is protected on their turn.
        assert_eq!(protect_charge(&mut s), Some(150));
        assert_eq!(s.pause(), &Pause::Commands(1));
        // They end the turn without attacking: yours is over by their turn after.
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        assert_eq!(protect_charge(&mut s), Some(150));
        assert_checks(&s);
    }

    #[test]
    fn protect_charge_holds_on_the_opponents_next_turn() {
        let side = [GENESECT_EX, METAL, METAL, METAL];
        let s = facing_going_second(&side, 0, &side, 0);
        let s = with_on_active(&s, 0, &[METAL; 3]);
        let mut s = with_on_active(&s, 1, &[METAL; 3]);
        assert_eq!(protect_charge(&mut s), Some(150));
        assert_eq!(protect_charge(&mut s), Some(120));
        assert_checks(&s);
    }
}
