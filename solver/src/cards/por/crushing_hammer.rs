// Crushing Hammer (POR-71): "Flip a coin. If heads, discard an Energy from 1 of your opponent's
// Pokémon."

card! {
    name: "Crushing Hammer",
    print: "POR-71",
    review: Draft,
    item: flip_a_coin().if_heads(leaves_play(
        attached(energy(), 1, choose(1, pokemon_in_play(Opponents))),
        Discard,
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Session};
    use crate::game::action::Coin;

    const HAMMER: &str = "POR-71";
    const FIGHTING: &str = "MEE-14";
    const MAKUHITA: &str = "MEG-72";

    /// Played with an Energy on the opponent's Active, the coin called.
    fn played(coin: Coin) -> Session<'static> {
        let s = facing(&[MAKUHITA, HAMMER], 0, &[MAKUHITA, MAKUHITA, FIGHTING], 1);
        let mut s = with_on_active(&s, 1, &[FIGHTING]);
        let card = in_hand(&s, HAMMER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.call(Outcome::Coin(coin)).unwrap();
        answer_only_choices(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
        s
    }

    #[test]
    fn heads_discards_an_energy_from_a_pokemon_that_has_one_and_tails_none() {
        for (coin, discarded) in [(Coin::Heads, 1), (Coin::Tails, 0)] {
            let s = played(coin);
            assert_eq!(s.state().players[1].discard.len(), discarded);
        }
    }
}
