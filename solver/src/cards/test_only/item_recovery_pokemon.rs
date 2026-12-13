// Item Recovery Pokémon (TEST-52), test-only: a Basic Pokémon with the Ability "Once during
// your turn, you may put an Item card from your discard pile into your hand." A once-a-turn
// Ability that isn't a draw: the map of ways' tests show a Pokémon of a print that hasn't used
// its Ability is read from `once_per_turn`, whatever the effect (ticket M6c 21).

card! {
    name: "Item Recovery Pokémon",
    print: "TEST-52",
    review: Draft,
    ability: once_per_turn(search(Discard, item(), exactly(1), Hand)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Pick, Reason};
    use crate::game::record::Contents;

    const SWITCH: &str = "MEG-130";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn once_during_your_turn_it_puts_an_item_from_the_discard_pile_into_the_hand() {
        let deck: Contents = vec![
            (ITEM_RECOVERY_POKEMON.into(), 2),
            (SWITCH.into(), 2),
            (FIGHTING.into(), 56),
        ];
        let hand = [
            ITEM_RECOVERY_POKEMON,
            ITEM_RECOVERY_POKEMON,
            SWITCH,
            SWITCH,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let switches = in_hand(&s, SWITCH);
        let energy = in_hand(&s, FIGHTING)[0];
        let mut s = with_in_discard(&s, &[energy, switches[0], switches[1]]);
        let first = s.state().players[0].active.as_ref().unwrap().stack[0];
        // The two Switch in the discard pile are duplicates: one option, asked.
        s.submit(Command::UseAbility { pokemon: first }).unwrap();
        assert_eq!(answer_only(&mut s).options, [Pick::Card(switches[0])]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, SWITCH), vec![switches[0]]);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: first }),
            Err(Reason::AbilityAlreadyUsed)
        );
        // Another Pokémon of the print uses its own.
        let card = in_hand(&s, ITEM_RECOVERY_POKEMON)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        s.submit(Command::UseAbility { pokemon: card }).unwrap();
        assert_eq!(answer_only(&mut s).options, [Pick::Card(switches[1])]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, SWITCH).len(), 2);
        assert_checks(&s);
    }
}
