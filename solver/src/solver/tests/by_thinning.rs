//! Whether lower odds are lower only by thinning (`by_thinning.rs`, #269): the odds with no
//! play that only thins, against odds worked out by hand from the card text.

use super::can_attack::{active, attach};
use super::described::in_play;
use super::every_word::{Board, Case, InPlayNow, MOST, Stuck, assert_right, run};
use super::inert::{SOLROCK, SWITCH, contents, play_first};
use super::*;

use crate::solver::by_thinning::without_thinning;
use crate::solver::{Expand, Place, Question, Thinning};

const SACRED_ASH: &str = "DRI-168"; // up to 5 Pokémon from the discard pile into the deck

/// The exhaustive search's odds, and with no play that only thins.
fn both(s: &Session, goal: &Goal) -> (f64, f64) {
    let record = s.record();
    let question = Question {
        cards: cards(),
        record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::NONE,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    };
    let plain = SpeedUps {
        transpositions: true,
        ..SpeedUps::NONE
    };
    without_thinning(&question, plain, 1_000_000).unwrap()
}

/// Your turn 2 going second, the prizes known: Riolu Active, `hand` in hand with `drawn`; the
/// deck is Solrock and 5 Mega Lucario ex once `drawn` is.
fn board(hand: &[&'static str], drawn: &'static str) -> Session<'static> {
    let mut opening = vec![RIOLU, POKE_PAD];
    opening.extend(hand);
    opening.resize(7, HARIYAMA);
    let mut list: Vec<(&str, u32)> = Vec::new();
    super::can_attack::add(&mut list, &opening);
    super::can_attack::add(&mut list, &[HARIYAMA; 7]);
    super::can_attack::add(&mut list, &[drawn]);
    list.extend([(SOLROCK, 1), (BLANK_STAGE_2, 5)]);
    let mut s = your_turn_1_going_second(contents(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    play_first(&mut s, POKE_PAD);
    next_turn(&mut s, drawn);
    s
}

/// Draw 4 Supporter: the hand's other cards (3 Hariyama, a Fighting Energy) are shuffled in with
/// the deck's 6, and 4 of the 10 are drawn: 4/10. The Energy attached first, 4 of 9; that is all
/// it does.
#[test]
fn an_energy_attached_before_the_hand_is_shuffled_in_only_thins() {
    let s = board(&[DRAW_4_SUPPORTER, FIGHTING], HARIYAMA);
    let others = s.state().players[0].hand.len() - 2;
    let deck = 6 + others + 1;
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, 4.0 / (deck - 1) as f64), "{exhaustive}");
    assert!(close(without, 4.0 / deck as f64), "{without}");
}

/// Hand Size Supporter draws until 6 are in hand: the Energy attached first is one card more to
/// draw, not a thinner deck. No command reads a card for the hand's size.
#[test]
fn a_play_that_makes_room_in_the_hand_for_another_draw_isnt_thinning() {
    let s = board(&[HAND_SIZE_SUPPORTER, FIGHTING], HARIYAMA);
    let left = s.state().players[0].hand.len() as u32 - 1;
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, (6 - (left - 1)) as f64 / 6.0), "{exhaustive}");
    assert_eq!(without, exhaustive);
}

/// Makuhita Benched is the goal's own card, and Riolu's Energy pays for its attack: neither only
/// thins, whatever is drawn after.
#[test]
fn a_play_the_goal_needs_isnt_thinning() {
    let s = board(&[MAKUHITA, DRAW_4_SUPPORTER], FIGHTING);
    let goal = Goal::And {
        parts: vec![in_play(MAKUHITA, Place::InPlay), in_hand(SOLROCK, 1)],
    };
    let hand = s.state().players[0].hand.len() as u32;
    // Everything but the Supporter, Makuhita and the Energy goes into the deck of 6.
    let (exhaustive, without) = both(&s, &goal);
    assert!(close(exhaustive, 4.0 / (6 + hand - 3) as f64), "{exhaustive}");
    // The Energy only thins, Makuhita doesn't.
    assert!(close(without, 4.0 / (6 + hand - 2) as f64), "{without}");
    let mut s = s;
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    let (_, attached) = both(&s, &goal);
    assert!(close(attached, exhaustive), "{attached}");
}

/// Sacred Ash shuffles 5 Solrock from the discard pile into the deck: Draw 2 Pokémon then draws
/// one more often. The deck could have given that draw without it, but a card it moved is what is drawn.
#[test]
fn a_play_that_puts_wanted_cards_into_the_deck_isnt_thinning() {
    let mut list: Vec<(&str, u32)> = vec![(SOLROCK, 7), (SACRED_ASH, 1), (DRAW_2_POKEMON, 1)];
    list.extend([(RIOLU, 1), (BLANK_STAGE_2, 7), (HARIYAMA, 7)]);
    let opening = [RIOLU, DRAW_2_POKEMON, SOLROCK, SOLROCK, SOLROCK, SOLROCK, SOLROCK];
    let mut s = your_turn_1_going_second(contents(&list), &opening, 1, &[HARIYAMA; 6], SACRED_ASH);
    next_turn(&mut s, HARIYAMA);
    let solrocks = crate::cards::testing::in_hand(&s, SOLROCK);
    let s = super::with_in_discard(&s, &solrocks);
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    // The 15 cards not seen are 2 Solrock and 13 others: 9 are the deck, 6 the prizes. No Solrock:
    // both cards drawn from the 14 are of those 9, not of the 5 put in, and neither is one of the 2.
    let by_hand = 1.0 - (9.0 * 8.0) / (14.0 * 13.0) * (13.0 * 12.0) / (15.0 * 14.0);
    assert!(close(exhaustive, by_hand), "{exhaustive}, {by_hand}");
    assert!(close(without, exhaustive), "{without}");
}

const MEOWTH_EX: &str = "POR-62"; // Basic; Benched from the hand, a Supporter from the deck
const CARMINE: &str = "PRE-103"; // Supporter: discard your hand, draw 5
const HILDA: &str = "WHT-84"; // Supporter: an Evolution Pokémon and an Energy from the deck

/// Riolu Active, the prizes known, `hand` and this turn's draw in hand.
fn riolu_with(hand: &[&'static str], deck: &[&'static str], knocked_out: bool) -> Session<'static> {
    let board = Board {
        pokemon: vec![InPlayNow {
            stack: vec![RIOLU],
            attached: Vec::new(),
        }],
        hand: hand.to_vec(),
        deck: [deck, &[BLANK_STAGE_2; 5]].concat(),
        knocked_out,
        ..Board::default()
    };
    board.build()
}

/// Meowth ex finds the deck's only Supporter, which Carmine then discards with the rest of the hand:
/// 5 of 6 cards drawn and not of 7. Each line discards its own whole hand.
#[test]
fn a_card_found_only_to_be_discarded_with_the_hand_thins() {
    let s = riolu_with(&[MEOWTH_EX, CARMINE], &[SOLROCK, DRAW_4_SUPPORTER], false);
    let (exhaustive, without) = both(&s, &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, 5.0 / 6.0), "{exhaustive}");
    assert!(close(without, 5.0 / 7.0), "{without}");
}

/// Knock Out Stamp Item shuffles the hand in and draws 5. Hariyama or Hilda, who finds it, is
/// among 5 of the 9, or of 8 with the Energy attached first. Without that the Energy may be in
/// the deck, so Hilda's second search asks for it: the line takes none.
#[test]
fn a_choice_only_the_line_without_the_play_has_is_answered() {
    let s = riolu_with(&[KNOCK_OUT_STAMP_ITEM, FIGHTING], &[HILDA, HARIYAMA], true);
    let (exhaustive, without) = both(&s, &in_hand(HARIYAMA, 1));
    assert!(close(exhaustive, 1.0 - 6.0 / 56.0), "{exhaustive}");
    assert!(close(without, 1.0 - 21.0 / 126.0), "{without}");
}

const HASSEL: &str = "TWM-151"; // Supporter: the top 8, up to 3 to the hand, the others shuffled in
const MEGA_RAYQUAZA_EX: &str = "DLR-84"; // Benched: the top 4, a Basic Energy attached, the others on the bottom
const BELDUM: &str = "TEF-113";
const METANG: &str = "TEF-114"; // the top 4, any number of Metal Energy attached, the others on the bottom
const METAL: &str = "MEE-8";
const CYRANO: &str = "SSP-170"; // Supporter: up to 3 Pokémon ex from the deck
const COLRESS: &str = "SFA-57"; // Supporter: a Stadium and an Energy from the deck
const MEGA_LUCARIO_EX: &str = "ASC-113";
const MAKUHITA: &str = "MEG-72";
const EEVEE: &str = "PRE-74"; // evolves the turn it is played while Active
const LEAFEON: &str = "PRE-5";
const JUDGE: &str = "POR-76"; // Supporter: each player shuffles their hand in and draws 4
const STADIUM: &str = "ASC-188";
const FILLER: &str = crate::cards::testing::FILLER_STAGE_2; // a Stage 2 with no text

fn pokemon(stack: &[&'static str]) -> InPlayNow {
    InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    }
}

/// Hassel sees 8 of the 9 cards. Mega Rayquaza ex first takes the Energy out in 4 of 9, then Hassel sees
/// all 8 left; else the 4 seen go to the bottom and Hassel sees 3 of them: Solrock is missed in 5/9 x 4/8 x
/// 1/4 = 5/72. Without the look, a deck with the Energy out as often: 4/9 + 5/9 x 8/9, more than 67/72.
#[test]
fn a_look_that_takes_an_energy_out_before_a_bigger_look_only_thins() {
    let board = Board {
        pokemon: vec![pokemon(&[RIOLU])],
        hand: vec![HASSEL, MEGA_RAYQUAZA_EX],
        deck: [&[SOLROCK, FIGHTING][..], &[FILLER; 7]].concat(),
        knocked_out: true,
        ..Board::default()
    };
    let (exhaustive, without) = both(&board.build(), &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, 67.0 / 72.0), "{exhaustive}");
    assert!(close(without, 8.0 / 9.0), "{without}");
}

/// Hassel sees 8 of 10. Metang's look finds none of the 2 Metal Energy in 70 of 210 (Solrock then missed in
/// 4/8 x 2/4), one in 112 (3/8 x 1/3), both in 28 (never): missed in 3/20.
#[test]
fn a_look_that_takes_any_number_of_energy_out_before_a_bigger_look_only_thins() {
    let board = Board {
        pokemon: vec![pokemon(&[RIOLU]), pokemon(&[BELDUM, METANG])],
        hand: vec![HASSEL],
        deck: [&[SOLROCK, METAL, METAL][..], &[FILLER; 7]].concat(),
        knocked_out: true,
        ..Board::default()
    };
    let (exhaustive, without) = both(&board.build(), &in_hand(SOLROCK, 1));
    assert!(close(exhaustive, 17.0 / 20.0), "{exhaustive}");
    assert!(close(without, 8.0 / 10.0), "{without}");
}

/// Metang's look finds no Energy and puts the 4 cards it sees under the other 4. Draw 2 then takes 2 of those 4, or,
/// with the Stadium seen, Poké Pad takes a Solrock and shuffles first: 2 of 7. No
/// card leaves the deck by the look: where it puts them is what helps. The Solrock taken only thins: 2 of 8 without it.
#[test]
fn a_look_that_puts_cards_that_dont_help_on_the_bottom_before_a_small_draw_isnt_thinning() {
    let board = Board {
        pokemon: vec![pokemon(&[DRAW_2_POKEMON]), pokemon(&[BELDUM, METANG])],
        hand: vec![POKE_PAD],
        deck: [&[STADIUM][..], &[SOLROCK; 7]].concat(),
        ..Board::default()
    };
    let (exhaustive, without) = both(&board.build(), &in_hand(STADIUM, 1));
    assert!(
        close(exhaustive, 0.5 * 2.0 / 4.0 + 0.5 * 2.0 / 7.0),
        "{exhaustive}"
    );
    assert!(close(without, 0.5 * 2.0 / 4.0 + 0.5 * 2.0 / 8.0), "{without}");
}

/// Poké Pad shows which 6 of the unseen cards are prizes, and finds no card of the goal. Then Cyrano finds
/// Mega Lucario ex, or Colress's Tenacity the Stadium, whichever isn't a prize: lost only when both are.
/// Without it the player has to pick one of the two Supporters blind.
#[test]
fn a_search_that_shows_which_supporter_finds_its_card_isnt_thinning() {
    let s = prizes_unknown(
        &[POKE_PAD, CYRANO, COLRESS],
        &[MEGA_LUCARIO_EX, STADIUM, SOLROCK, SOLROCK],
    );
    let either = Goal::Or {
        parts: vec![in_hand(MEGA_LUCARIO_EX, 1), in_hand(STADIUM, 1)],
    };
    let unseen = 15.0;
    let (exhaustive, without) = both(&s, &either);
    assert!(
        close(exhaustive, 1.0 - (6.0 * 5.0) / (unseen * (unseen - 1.0))),
        "{exhaustive}"
    );
    assert!(close(without, exhaustive), "{without}");
    // Only one of the two wanted: what the search shows changes nothing, nor does a thinner deck.
    let (exhaustive, without) = both(&s, &in_hand(STADIUM, 1));
    assert!(close(exhaustive, 1.0 - 6.0 / unseen), "{exhaustive}");
    assert!(close(without, exhaustive), "{without}");
}

/// The forward search plays Poké Pad there too, though it finds nothing the goal asks for: relevance counts a play
/// that shows cards of the deck while the prizes aren't known (`shows_prizes`). Without that rule the check has to say
/// that the lower odds aren't thinning.
#[test]
fn the_forward_search_plays_a_search_for_the_prizes_it_shows() {
    let case = Case {
        cards: Vec::new(),
        stuck: Stuck::No,
        moved: None,
        board: prizes_unknown_board(
            &[POKE_PAD, CYRANO, COLRESS],
            &[MEGA_LUCARIO_EX, STADIUM, SOLROCK, SOLROCK],
        ),
        goals: vec![Goal::Or {
            parts: vec![in_hand(MEGA_LUCARIO_EX, 1), in_hand(STADIUM, 1)],
        }],
    };
    assert_right(&run(&[case], 1, false, MOST));
}

/// The same search before Carmine, who discards the hand and draws 5: the player learns the prizes and does
/// the same whatever they are. The 9 cards of the deck are 8 once Poké Pad took one.
#[test]
fn a_search_whose_prizes_change_nothing_the_player_does_only_thins() {
    let s = prizes_unknown(&[POKE_PAD, CARMINE], &[STADIUM, SOLROCK, SOLROCK, SOLROCK]);
    let (exhaustive, without) = both(&s, &in_hand(STADIUM, 1));
    assert!(close(exhaustive, 9.0 / 15.0 * 5.0 / 8.0), "{exhaustive}");
    assert!(close(without, 5.0 / 15.0), "{without}");
}

/// Riolu Active, the prizes unknown: `deck`, 5 more Solrock and 6 fillers are the 9 cards of the
/// deck and the 6 prizes, so Poké Pad always finds a Solrock.
fn prizes_unknown_board(hand: &[&'static str], deck: &[&'static str; 4]) -> Board {
    Board {
        pokemon: vec![pokemon(&[RIOLU])],
        hand: hand.to_vec(),
        deck: [&deck[..], &[SOLROCK; 5]].concat(),
        prizes_unknown: true,
        ..Board::default()
    }
}

fn prizes_unknown(hand: &[&'static str], deck: &[&'static str; 4]) -> Session<'static> {
    prizes_unknown_board(hand, deck).build()
}

/// Draw 4 Supporter and Draw 2 Pokémon take all 5 cards together: each is needed for the other's odds, 4/5 and
/// 2/5. The deck without the first one's cards runs short in the second's draw, and any of them may come then,
/// not the one listed first.
#[test]
fn two_draws_that_take_the_whole_deck_are_both_needed() {
    for deck in [
        [STADIUM, SOLROCK, SOLROCK, SOLROCK, SOLROCK],
        [SOLROCK, SOLROCK, SOLROCK, SOLROCK, STADIUM],
    ] {
        let board = Board {
            pokemon: vec![pokemon(&[RIOLU]), pokemon(&[DRAW_2_POKEMON])],
            hand: vec![DRAW_4_SUPPORTER],
            deck: deck.to_vec(),
            ..Board::default()
        };
        let mut s = board.build();
        // The turn's draw, out of the way: only the Supporter is in the hand.
        let supporter = crate::cards::testing::in_hand(&s, DRAW_4_SUPPORTER)[0];
        let mut others = s.state().players[0].hand.clone();
        others.retain(|id| *id != supporter);
        s = super::with_in_discard(&s, &others);
        let (exhaustive, without) = both(&s, &in_hand(STADIUM, 1));
        assert!(close(exhaustive, 1.0), "{exhaustive}");
        assert!(close(without, 1.0), "{without}");
    }
}

/// Switch brings Makuhita up, then Judge shuffles the 4 cards left in and draws 4 of 12. Eevee Benched, Switched
/// up and evolved with Boosted Evolution, then its retreat paid with the Energy, leaves 1 of them to shuffle
/// in, 4 of 9. That way needs the Energy only because it Switched to Eevee: all it gains is the thinner deck.
#[test]
fn a_way_round_that_needs_a_card_only_to_come_back_thins() {
    let board = Board {
        pokemon: vec![pokemon(&[RIOLU]), pokemon(&[MAKUHITA])],
        hand: vec![FIGHTING, LEAFEON, SWITCH, EEVEE, JUDGE],
        deck: [&[SOLROCK][..], &[FILLER; 7]].concat(),
        ..Board::default()
    };
    let goal = Goal::And {
        parts: vec![in_hand(SOLROCK, 1), in_play(MAKUHITA, Place::Active)],
    };
    let (exhaustive, without) = both(&board.build(), &goal);
    assert!(close(exhaustive, 4.0 / 9.0), "{exhaustive}");
    assert!(close(without, 4.0 / 12.0), "{without}");
}
