// N's Castle (JTG-152): "N's Pokémon in play (both yours and your opponent's) have no Retreat
// Cost." A Retreat Cost set to none can't be increased (TPCi Rules Team, 2024-11-14, of Latias
// ex's Skyliner, https://compendium.pokegym.net/ruling/2082/).

card! {
    name: "N's Castle",
    print: "JTG-152",
    review: Draft,
    stadium: retreat_cost(set(&[])).to(each_pokemon_in_play().that(pokemon().of_trainer("N's"))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::continuous::retreat_cost;
    use crate::engine::{Command, Pause, Session};

    const CASTLE: &str = "JTG-152";
    const NS_DARUMAKA: &str = "ASC-32"; // Basic, Retreat Cost 2
    const NS_DARMANITAN: &str = "ASC-33"; // Stage 1, Retreat Cost 3
    const MAKUHITA: &str = "MEG-72"; // Retreat Cost 2

    fn play(s: &mut Session, print: &str) {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    #[test]
    fn ns_pokemon_of_both_players_have_no_retreat_cost() {
        let mut s = facing(&[NS_DARUMAKA, CASTLE], 0, &[NS_DARUMAKA], 0);
        assert_eq!([retreat_cost(&s, 0), retreat_cost(&s, 1)], [2, 2]);
        play(&mut s, CASTLE);
        assert_eq!([retreat_cost(&s, 0), retreat_cost(&s, 1)], [0, 0]);
        assert_checks(&s);
    }

    #[test]
    fn other_pokemon_of_both_players_keep_theirs() {
        let mut s = facing(&[MAKUHITA, CASTLE], 0, &[MAKUHITA], 0);
        play(&mut s, CASTLE);
        assert_eq!([retreat_cost(&s, 0), retreat_cost(&s, 1)], [2, 2]);
    }

    #[test]
    fn an_evolved_ns_pokemon_retreats_with_no_energy() {
        let stack = [NS_DARUMAKA, NS_DARMANITAN];
        let (mut s, _) = with_discard_pile(&stack, &[&[MAKUHITA]], &[CASTLE], &[]);
        let to = benched(&s, 0)[0];
        assert!(s.submit(Command::Retreat { to }).is_err());
        play(&mut s, CASTLE);
        s.submit(Command::Retreat { to }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(your_active(&s), to);
        assert!(s.state().players[0].discard.is_empty());
        assert_checks(&s);
    }

    #[test]
    fn a_tool_that_adds_to_the_retreat_cost_doesnt_raise_it() {
        let s = facing(&[NS_DARUMAKA, CASTLE, HEAVY_TOOL], 0, &[], 0);
        let mut s = with_on_active(&s, 0, &[HEAVY_TOOL]);
        assert_eq!(retreat_cost(&s, 0), 3);
        play(&mut s, CASTLE);
        assert_eq!(retreat_cost(&s, 0), 0);
        assert_checks(&s);
    }
}
