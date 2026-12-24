//! Playing an attack or the end of the turn from a position (`docs/adding-plays.md`, "Playing"): what is
//! offered, what is asked, and the actions the play adds. Expected values are the rulebook's and the cards'
//! texts'; the actions are the ones a session played by commands writes.

use crate::cards::testing::{
    RUMMAGING_POKEMON, as_you_saw_it, assert_checks, cards, in_hand, prints, with_conditions, with_damage,
};
use crate::engine::knock_outs::before_mega_brave;
use crate::engine::{
    CardsFrom, ChoiceKind, Command, FlipWhy, NotHere, Outcome, Pause, Pick, PlayMove, PlayWaits, Played,
    Reason, Session, TurnStage, play_on,
};
use crate::game::action::{ActionKind, ChangeKind, Coin, ConditionKind, Zone};
use crate::game::record::{Contents, Record};
use crate::game::{Id, Placed, new_board, place_cards, placed_cards};

const ABRA: &str = "MEG-54"; // 50 HP. Teleportation Attack {P} 10: "Switch this Pokémon with 1 of your Benched Pokémon."
const KADABRA: &str = "MEG-55"; // Super Psy Bolt {P} 30
const BUDEW: &str = "ASC-16"; // Itchy Pollen, no cost, 10: "During your opponent's next turn, they can't play any Item cards from their hand."
const PSYCHIC: &str = "MEE-5";
const POFFIN: &str = "TEF-144"; // An Item
const RIOLU: &str = "ASC-112";
const HARIYAMA: &str = "MEG-73";

fn decklist() -> Contents {
    [(ABRA, 4), (KADABRA, 4), (POFFIN, 4), (PSYCHIC, 48)]
        .map(|(print, n)| (print.to_string(), n))
        .to_vec()
}

fn board(placed: &[(Id, u8, &str, Zone)]) -> Record {
    let game = Session::new_game_from_your_view(cards(), decklist(), 1);
    let empty = new_board(game.record(), 0).unwrap();
    let mut all = placed_cards(&empty, 0).unwrap();
    all.retain(|p| !(p.player == 1 && p.to == Zone::Active));
    all.extend(
        placed
            .iter()
            .map(|&(id, player, card, to)| Placed::new(id, player, Some(card.into()), to)),
    );
    place_cards(&empty, 0, all).unwrap()
}

/// Abra Active with a {P}, Kadabra Benched, a Poffin in hand, against Budew with Abra Benched.
fn abra_against_budew() -> Record {
    board(&[
        (100, 0, ABRA, Zone::Active),
        (101, 0, PSYCHIC, Zone::Attached { on: 100 }),
        (102, 0, KADABRA, Zone::Bench),
        (103, 0, POFFIN, Zone::Hand),
        (200, 1, BUDEW, Zone::Active),
        (201, 1, ABRA, Zone::Bench),
    ])
}

fn end(record: &Record) -> usize {
    record.nodes.len() - 1
}

fn play(record: &Record, node: usize, moves: &[PlayMove]) -> Played {
    play_on(cards(), record, Some(node), moves).unwrap()
}

/// The record with the play, which must be over.
fn with_play(record: &Record, node: usize, moves: &[PlayMove]) -> Record {
    let played = play(record, node, moves);
    let mut out = record.clone();
    out.nodes.extend(
        played
            .nodes
            .unwrap_or_else(|| panic!("not over: {:?}", played.waits)),
    );
    out
}

fn attack(attack: u8) -> PlayMove {
    PlayMove::Command(Command::Attack { attack })
}

fn end_turn() -> PlayMove {
    PlayMove::Command(Command::EndTurn)
}

fn got(cards: &[&str]) -> PlayMove {
    PlayMove::Outcome(Outcome::Cards(prints(cards)))
}

/// Whose turn it is, their Active and its attacks, each with why it can't be used.
fn offered(played: &Played) -> (u8, Id, Vec<(&str, Option<Reason>)>) {
    let PlayWaits::Turn {
        player,
        pokemon,
        attacks,
    } = &played.waits
    else {
        panic!("{:?}", played.waits);
    };
    let attacks = attacks.iter().map(|a| (a.name.as_str(), a.refused)).collect();
    (*player, *pokemon, attacks)
}

fn opened(record: &Record) -> Session<'static> {
    let s = Session::at(cards(), record.clone(), Some(end(record)), None, 1).unwrap();
    assert_checks(&s);
    s
}

#[test]
fn the_attacks_are_those_of_the_player_whose_turn_it_is() {
    let record = abra_against_budew();
    let yours = play(&record, 0, &[]);
    assert_eq!(yours.stage, TurnStage::Open);
    assert_eq!(yours.nodes, None);
    assert_eq!(offered(&yours), (0, 100, vec![("Teleportation Attack", None)]));
    // Their draw is unknown and not asked: it goes in as a card nobody has named.
    let theirs = with_play(&record, 0, &[end_turn()]);
    let s = opened(&theirs);
    let hand = &s.state().players[1].hand;
    assert!(
        hand.iter().all(|&id| s.state().print_of(id).is_none()),
        "{hand:?}"
    );
    let their_turn = play(&theirs, end(&theirs), &[]);
    assert_eq!(offered(&their_turn), (1, 200, vec![("Itchy Pollen", None)]));
}

#[test]
fn an_attack_that_cant_be_used_says_why() {
    let bare = board(&[
        (100, 0, ABRA, Zone::Active),
        (102, 0, KADABRA, Zone::Bench),
        (200, 1, BUDEW, Zone::Active),
    ]);
    let asleep = with_conditions(&opened(&abra_against_budew()), 100, &[ConditionKind::Asleep]);
    let found = [
        offered(&play(&bare, 0, &[])).2[0].1,
        offered(&play(asleep.record(), 0, &[])).2[0].1,
    ];
    assert_eq!(found, [Some(Reason::AttackCostNotMet), Some(Reason::Asleep)]);
}

#[test]
fn an_attack_asks_what_its_text_needs_then_the_turn_ends_and_the_next_one_starts() {
    // Teleportation Attack: 10 damage, then the switch, which you choose; Budew has 30 HP.
    let record = abra_against_budew();
    let asked = play(&record, 0, &[attack(0)]);
    let PlayWaits::Pick {
        player,
        kind,
        options,
        min,
        max,
        ..
    } = &asked.waits
    else {
        panic!("{:?}", asked.waits);
    };
    assert_eq!((*player, *kind, *min, *max), (0, ChoiceKind::Benched, 1, 1));
    assert_eq!((options[0].id, options[0].card.as_deref()), (102, Some(KADABRA)));
    assert_eq!(asked.nodes, None);
    let after = with_play(&record, 0, &[attack(0), PlayMove::Picks(vec![Pick::Card(102)])]);
    let marks: Vec<bool> = after.nodes.iter().map(|n| n.starts_play).collect();
    assert_eq!(marks, [false, true, false, false], "{:#?}", after.nodes);
    let s = opened(&after);
    let [you, them] = &s.state().players;
    assert_eq!(you.active.as_ref().unwrap().stack[0], 102);
    assert_eq!(them.active.as_ref().unwrap().counters, 1);
    assert_eq!(s.pause(), &Pause::Commands(1));
}

#[test]
fn items_cant_be_played_on_the_turn_after_itchy_pollen() {
    let record = with_play(&abra_against_budew(), 0, &[end_turn()]);
    // Your draw is asked, out of the cards you haven't seen.
    let asked = play(&record, end(&record), &[attack(0)]);
    let PlayWaits::Cards {
        player: 0,
        count: 1,
        from: CardsFrom::Deck,
        pool,
    } = &asked.waits
    else {
        panic!("{:?}", asked.waits);
    };
    assert_eq!(
        pool.iter().find(|(p, _)| p == POFFIN),
        Some(&(POFFIN.to_string(), 3))
    );
    let after = with_play(&record, end(&record), &[attack(0), got(&[PSYCHIC])]);
    let s = opened(&after);
    let card = in_hand(&s, POFFIN)[0];
    assert_eq!(
        s.check_command(&Command::PlayCard { card }),
        Err(Reason::ItemsLockedOut)
    );
    // And no longer the turn after that.
    let mut later = after.clone();
    for moves in [vec![end_turn()], vec![end_turn(), got(&[PSYCHIC])]] {
        later = with_play(&later, end(&later), &moves);
    }
    assert_ne!(
        opened(&later).check_command(&Command::PlayCard { card }),
        Err(Reason::ItemsLockedOut)
    );
}

#[test]
fn a_knock_out_takes_the_prizes_and_picks_the_new_active_as_the_engine_does_anywhere() {
    // Mega Brave on Ceruledge ex, a branch of your game: the log's 2 Prize cards, then Moltres.
    let before = as_you_saw_it(&before_mega_brave(), 0);
    let node = end(before.record());
    let mut plain = before.clone();
    plain.submit(Command::Attack { attack: 1 }).unwrap();
    plain.call(Outcome::Cards(prints(&[HARIYAMA, RIOLU]))).unwrap();
    let Pause::Choice(promote) = plain.pause().clone() else {
        panic!("{:?}", plain.pause());
    };
    plain.answer(&promote.options[..1]).unwrap();
    let moves = [
        attack(1),
        got(&[HARIYAMA, RIOLU]),
        PlayMove::Picks(promote.options[..1].to_vec()),
    ];
    let PlayWaits::Cards { count, from, .. } = play(before.record(), node, &moves[..1]).waits else {
        panic!("no prizes asked");
    };
    assert_eq!((count, from), (2, CardsFrom::Prizes));
    let after = with_play(before.record(), node, &moves);
    let mut expected = plain.record().nodes.clone();
    expected[node + 1].starts_play = true;
    assert_eq!(after.nodes, expected);
    // Played again from the same place, it is a branch of its own.
    let twice = with_play(&after, node, &moves);
    assert_eq!(twice.nodes[after.nodes.len()].parent, Some(Some(node)));
    opened(&twice);
}

#[test]
fn a_prize_the_record_names_and_you_hadnt_seen_is_never_told() {
    // The log named all 6 prizes later on. Before your first search nobody knows them: any unseen card
    // may be taken, and the record doesn't say otherwise from there.
    let before = as_you_saw_it(&before_mega_brave(), 6);
    let node = end(before.record());
    let PlayWaits::Cards { pool, .. } = play(before.record(), node, &[attack(1)]).waits else {
        panic!("no prizes asked");
    };
    let unseen: u32 = pool.iter().map(|(_, n)| n).sum();
    assert_eq!(unseen, 51, "{pool:?}");
    let played = play(before.record(), node, &[attack(1), got(&[RIOLU, RIOLU])]);
    assert!(
        matches!(played.waits, PlayWaits::Pick { player: 1, .. }),
        "{:?}",
        played.waits
    );
    let theirs = before.state().players[1].bench[0].stack[0];
    let after = with_play(
        before.record(),
        node,
        &[
            attack(1),
            got(&[RIOLU, RIOLU]),
            PlayMove::Picks(vec![Pick::Card(theirs)]),
        ],
    );
    let s = opened(&after);
    let prizes = &s.state().players[0].prizes;
    assert_eq!(prizes.len(), 4);
    assert!(prizes.iter().all(|&id| s.state().print_of(id).is_none()));
    assert!(matches!(
        after.nodes[node + 1].action.changes[0].kind,
        ChangeKind::Conceal { .. }
    ));
}

#[test]
fn flips_say_what_they_are_for() {
    let confused = with_conditions(&opened(&abra_against_budew()), 100, &[ConditionKind::Confused]);
    let asked = play(confused.record(), 0, &[attack(0)]);
    let flip = |why, pokemon| PlayWaits::Flip {
        why,
        pokemon: Some(pokemon),
    };
    assert_eq!(asked.waits, flip(FlipWhy::Confused, 100));
    // Tails: 3 damage counters on itself and nothing else.
    let tails = PlayMove::Outcome(Outcome::Coin(Coin::Tails));
    let after = with_play(confused.record(), 0, &[attack(0), tails]);
    let state = opened(&after).state().clone();
    let counters = [0, 1].map(|p| state.players[p as usize].active.as_ref().unwrap().counters);
    assert_eq!(counters, [3, 0]);
    // Burned: 2 damage counters, then a flip between turns.
    let burned = with_conditions(&opened(&abra_against_budew()), 100, &[ConditionKind::Burned]);
    let asked = play(burned.record(), 0, &[end_turn()]);
    assert_eq!(asked.waits, flip(FlipWhy::Burned, 100));
}

#[test]
fn a_position_after_the_attack_or_the_end_of_the_turn_goes_on_from_there() {
    let record = with_play(&abra_against_budew(), 0, &[end_turn()]);
    let ended = record
        .nodes
        .iter()
        .position(|n| matches!(n.action.kind, ActionKind::EndTurn { .. }))
        .unwrap();
    let from_end = play(&record, ended, &[]);
    assert_eq!(from_end.stage, TurnStage::Over);
    assert_eq!(from_end.nodes.map(|n| n.len()), Some(1));
    let attacked = with_play(
        &abra_against_budew(),
        0,
        &[attack(0), PlayMove::Picks(vec![Pick::Card(102)])],
    );
    let from_attack = play(&attacked, 1, &[]);
    assert_eq!(from_attack.stage, TurnStage::Attacked);
    assert_eq!(from_attack.nodes.map(|n| n.len()), Some(2));
}

#[test]
fn nothing_can_be_played_on_a_board_without_pokemon_or_during_the_setup() {
    let game = Session::new_game_from_your_view(cards(), decklist(), 1);
    let empty = new_board(game.record(), 0).unwrap();
    let at = |record: &Record, node| play_on(cards(), record, node, &[]).unwrap().waits;
    assert_eq!(
        [at(&empty, Some(0)), at(game.record(), None)],
        [NotHere::NoPokemon(0), NotHere::SettingUp].map(|why| PlayWaits::NotHere { why })
    );
}

#[test]
fn the_last_pokemon_knocked_out_ends_the_game() {
    // Budew's 10 on Abra with 40 damage, and nobody Benched.
    let record = board(&[(100, 0, ABRA, Zone::Active), (200, 1, BUDEW, Zone::Active)]);
    let hurt = with_damage(&opened(&record), 100, 40);
    let theirs = with_play(hurt.record(), 0, &[end_turn()]);
    let played = play(&theirs, end(&theirs), &[attack(0)]);
    assert_eq!(played.waits, PlayWaits::Ended);
    let after = with_play(&theirs, end(&theirs), &[attack(0)]);
    assert_eq!(opened(&after).state().result.as_ref().unwrap().winner, Some(1));
    assert_eq!(
        play(&after, end(&after), &[]).waits,
        PlayWaits::NotHere { why: NotHere::Over }
    );
}

#[test]
fn an_attack_that_asks_which_card_of_a_hand_needs_the_hand_named() {
    // Toss: "Discard a card from your hand." A hand card nobody has named can't be
    // told from no card at all, so the engine never plays it as if there were none.
    let mut deck = decklist();
    deck[3].1 -= 4;
    deck.push((RUMMAGING_POKEMON.into(), 4));
    let tossed = |hand: Option<&str>| {
        let game = Session::new_game_from_your_view(cards(), deck.clone(), 1);
        let empty = new_board(game.record(), 0).unwrap();
        let mut placed = placed_cards(&empty, 0).unwrap();
        placed.push(Placed::new(100, 0, Some(RUMMAGING_POKEMON.into()), Zone::Active));
        placed.push(Placed::new(103, 0, hand.map(Into::into), Zone::Hand));
        let record = place_cards(&empty, 0, placed).unwrap();
        play(&record, 0, &[attack(2)]).waits
    };
    assert_eq!(tossed(None), PlayWaits::NotNamed);
    let asked = tossed(Some(POFFIN));
    assert!(
        matches!(&asked, PlayWaits::Pick { kind: ChoiceKind::Discard, options, .. } if options[0].id == 103),
        "{asked:?}"
    );
}
