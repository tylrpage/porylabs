// Philippe (CRI-79): "Attach up to 2 Basic Metal Energy cards from your discard pile to 1 of your Metal
// Pokémon."
// "Up to 2" in a Trainer is at least 1 (TPCi Rules Team, 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Philippe",
    print: "CRI-79",
    review: Draft,
    supporter: attach(
        Discard,
        basic_energy().of_type(Metal),
        up_to(2),
        all_on_1(pokemon_in_play(Yours)).that(pokemon().of_type(Metal)),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};

    const PHILIPPE: &str = "CRI-79";
    const DURALUDON: &str = "PFL-74"; // Metal
    const MAKUHITA: &str = "MEG-72";
    const METAL: &str = "MEE-8";
    const FIRE: &str = "MEE-2";

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, PHILIPPE)[0];
        s.submit(Command::PlayCard { card }).map(|_| ())
    }

    #[test]
    fn attaches_up_to_2_basic_metal_energy_to_one_metal_pokemon() {
        let bench: [&[&str]; 2] = [&[DURALUDON], &[MAKUHITA]];
        let discarded = [METAL, FIRE, METAL, METAL];
        let (mut s, pile) = with_discard_pile(&[DURALUDON], &bench, &[PHILIPPE], &discarded);
        play(&mut s).unwrap();
        // The three Metal Energy are one option, listed as often as it can be taken.
        assert_eq!(asked(&s, ChoiceKind::Search), (vec![pile[0], pile[0]], 1, 2));
        pick(&mut s, &[pile[0], pile[0]]);
        let on = benched(&s, 0)[0];
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![your_active(&s), on], 1, 1));
        pick(&mut s, &[on]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, on), [pile[0], pile[2]]);
        assert_checks(&s);
    }

    #[test]
    fn with_no_metal_pokemon_or_no_basic_metal_energy_it_cannot_be_played() {
        let (mut s, _) = with_discard_pile(&[MAKUHITA], &[], &[PHILIPPE], &[METAL]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        let (mut s, _) = with_discard_pile(&[DURALUDON], &[], &[PHILIPPE], &[FIRE]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
    }
}
