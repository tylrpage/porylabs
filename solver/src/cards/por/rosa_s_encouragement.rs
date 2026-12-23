// Rosa's Encouragement (POR-84): "You can use this card only if you have more Prize cards remaining
// than your opponent. Attach up to 2 Basic Energy cards from your discard pile to 1 of your Stage 2
// Pokémon."
// "Up to 2" in a Trainer is at least 1 (TPCi Rules Team, 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Rosa's Encouragement",
    print: "POR-84",
    review: Draft,
    supporter: provided(more_prizes_than_opponent()).then(attach(
        Discard,
        basic_energy(),
        up_to(2),
        all_on_1(pokemon_in_play(Yours)).that(pokemon().of_stage(Stage2)),
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};
    use crate::game::Id;

    const ROSA: &str = "POR-84";
    const DREEPY: &str = "ASC-158";
    const DRAKLOAK: &str = "ASC-159";
    const DRAGAPULT_EX: &str = "ASC-160"; // Stage 2
    const MAKUHITA: &str = "MEG-72";
    const FIRE: &str = "MEE-2";
    const PSYCHIC: &str = "MEE-5";
    const MIST: &str = "TEF-161"; // Special Energy

    const DRAGAPULT: [&str; 3] = [DREEPY, DRAKLOAK, DRAGAPULT_EX];

    fn behind(active: &[&str], bench: &[&[&str]], discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let (s, pile) = with_discard_pile(active, bench, &[ROSA], discarded);
        (after_the_opponent_takes_prizes(s, 1), pile)
    }

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, ROSA)[0];
        s.submit(Command::PlayCard { card }).map(|_| ())
    }

    #[test]
    fn attaches_up_to_2_basic_energy_to_the_one_stage_2_pokemon_chosen() {
        let bench: [&[&str]; 2] = [&DRAGAPULT, &[DREEPY, DRAKLOAK]];
        let (mut s, pile) = behind(&DRAGAPULT, &bench, &[FIRE, MIST, PSYCHIC, FIRE]);
        play(&mut s).unwrap();
        // The two Fire Energy are one option, listed twice.
        let (options, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((options, min, max), (vec![pile[0], pile[0], pile[2]], 1, 2));
        pick(&mut s, &[pile[0], pile[2]]);
        // Active or Benched, but not Drakloak; both cards go to the one chosen.
        let on = benched(&s, 0)[0];
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![your_active(&s), on], 1, 1));
        pick(&mut s, &[on]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, on), [pile[0], pile[2]]);
        assert_checks(&s);
    }

    #[test]
    fn with_one_energy_in_the_discard_pile_it_attaches_that_one() {
        let (mut s, pile) = behind(&DRAGAPULT, &[], &[FIRE]);
        play(&mut s).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (vec![pile[0]], 1, 1));
        answer_only_choices(&mut s);
        assert_eq!(attached_to(&s, your_active(&s)), [pile[0]]);
        assert_checks(&s);
    }

    #[test]
    fn with_as_many_prize_cards_as_the_opponent_or_fewer_it_cannot_be_played() {
        let (level, _) = with_discard_pile(&DRAGAPULT, &[], &[ROSA], &[FIRE]);
        assert_eq!(play(&mut level.clone()), Err(Reason::ConditionNotMet));
        let mut ahead = after_taking_a_prize(level);
        assert_eq!(play(&mut ahead), Err(Reason::ConditionNotMet));
    }

    #[test]
    fn with_no_stage_2_pokemon_or_no_basic_energy_to_attach_it_cannot_be_played() {
        let (mut s, _) = behind(&[MAKUHITA], &[&[DREEPY, DRAKLOAK]], &[FIRE]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        let (mut s, _) = behind(&DRAGAPULT, &[], &[MIST]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
    }
}
