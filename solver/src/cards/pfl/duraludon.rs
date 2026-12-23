// Duraludon (PFL-74), Attack Hyper Beam {M}{M}{M}, 70: "Discard an Energy from your opponent's
// Active Pokémon." The Energy is discarded after the damage (2024-07-11,
// https://compendium.pokegym.net/ruling/2002/). Mist Energy prevents the effect, not the damage.

card! {
    name: "Duraludon",
    print: "PFL-74",
    review: Draft,
    attack "Hyper Beam": leaves_play(attached(energy(), 1, every(active_pokemon(Opponents))), Discard),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::action::ChangeKind;

    const DURALUDON: &str = "PFL-74";
    const METAL: &str = "MEE-8";
    const FIGHTING: &str = "MEE-14";
    const MIST_ENERGY: &str = "TEF-161";
    const MAKUHITA: &str = "MEG-72";

    #[test]
    fn it_does_70_and_discards_an_energy_unless_mist_energy_prevents_it() {
        for (on_theirs, discarded) in [
            (&[FIGHTING][..], 1),
            (&[][..], 0),
            (&[FIGHTING, MIST_ENERGY][..], 0),
        ] {
            let yours = [DURALUDON, METAL, METAL, METAL];
            let theirs = [MAKUHITA, MAKUHITA, FIGHTING, MIST_ENERGY];
            let s = facing_going_second(&yours, 0, &theirs, 1);
            let s = with_on_active(&s, 0, &yours[1..]);
            let mut s = with_on_active(&s, 1, on_theirs);
            let energy = s.state().players[1].active.as_ref().unwrap().attached.clone();
            let changes = attack(&mut s, 0);
            assert!(matches!(changes[0], ChangeKind::Damage { amount: 70, .. }));
            assert_eq!(s.state().players[1].discard, energy[..discarded]);
            assert_checks(&s);
        }
    }
}
