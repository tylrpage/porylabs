//! Real lines (`docs/test-lines.md`): positions the owner gave with the line a good player
//! takes, each asked of the forward search. The expected odds are worked out from the card text
//! alone. A line whose cards have no card file yet waits in the document.
//!
//! `lines` has them all, and a test writes them to `tests/fixtures/test-lines.json`, for the tool
//! that asks both solvers in the browser's build (`web/scripts/solvers/`).

use super::can_attack::{active, attach, benched, can_attack, decklist};
use super::described::in_play;
use super::every_word::{Board, InPlayNow};
use super::inert::{LUNATONE, MEOWTH_EX, SOLROCK, play_first};
use super::*;
use crate::cards::testing::{FILLER_STAGE_2, after_taking_a_prize, in_hand, with_changes, with_in_discard};
use crate::engine::{ChoiceKind, Command, Outcome, Pause, Pick};
use crate::game::action::{ChangeKind, Loc, NewCard, Zone};
use crate::solver::forward::{Found, Odds, forward};
use crate::solver::{Expand, Place, Question, Thinning};

const NIGHT_STRETCHER: &str = "SFA-61"; // Item: a Pokémon or Basic Energy from the discard pile
const FIGHTING_GONG: &str = "ASC-187"; // Item: a Basic Fighting Energy or Basic Fighting Pokémon
const ABRA: &str = "MEG-54"; // Basic, Psychic
const ALAKAZAM: &str = "MEG-56"; // Stage 2, draws 3 when it evolves; Powerful Hand {P}
const RARE_CANDY: &str = "MEG-125"; // Item: a Basic Pokémon in play to its Stage 2
const PETREL: &str = "ASC-207"; // Supporter: any Trainer card
const DREEPY: &str = "ASC-158";
const DRAKLOAK: &str = "ASC-159"; // Recon Directive: the top 2, 1 to the hand, the other on the bottom
const DRAGAPULT_EX: &str = "ASC-160"; // Stage 2, Phantom Dive {R}{P}
const ROSA: &str = "POR-84"; // Supporter, behind on Prize cards: 2 Basic Energy from the discard pile
const FOREST: &str = "ASC-188"; // Stadium: {G} Pokémon evolve into {G} Pokémon the turn they're played
const BULBASAUR: &str = "MEG-1";
const IVYSAUR: &str = "MEG-2";
const MEGA_VENUSAUR_EX: &str = "MEG-3"; // Stage 2
const FIRE: &str = "MEE-2";
const NIGHTTIME_MINE: &str = "ASC-197"; // Stadium: a Tera Pokémon's attacks cost {C} more
const CHIEN_PAO: &str = "SSP-56"; // Snow Sink: benched, it discards the Stadium
const CRISPIN: &str = "PRE-105"; // Supporter: 2 Basic Energy of different types, 1 to the hand, 1 attached
const RAYQUAZA_EX: &str = "DLR-84"; // Basic, Colorless; Benched from the hand: 1 Energy of the top 4 to itself
const TERAPAGOS_EX: &str = "ASC-179"; // Basic, Colorless, Tera
const SNORLAX: &str = "PR-SV-122"; // Basic, Colorless, no Ability
const FEZANDIPITI_EX: &str = "ASC-142"; // Basic; after a Knock Out last turn, it draws 3
const LATIAS_EX: &str = "SSP-76"; // Basic; your Basic Pokémon have no Retreat Cost
const CYRANO: &str = "SSP-170"; // Supporter: up to 3 Pokémon ex
const GLASS_TRUMPET: &str = "ASC-189"; // Item, with a Tera Pokémon: 1 Basic Energy from the discard pile to each of 2 Benched {C}
const BLOWTORCH: &str = "PFL-86"; // Item: discards a Fire Energy of the hand and a Tool, Special Energy or Stadium
const LIGHTNING: &str = "MEE-4";
const BOSS: &str = "ASC-183"; // Supporter: can't help, and Cyrano can't take it out of the deck

/// A line: the board it starts from (the end of the session's record), its goal, and its exact
/// odds.
struct Line {
    name: &'static str,
    board: Session<'static>,
    goal: Goal,
    odds: f64,
}

impl Line {
    /// The forward search finishes with the line's odds.
    fn check(&self) {
        let found = searched(&self.board, &self.goal);
        assert!(found.whole);
        assert!(
            (found.odds - self.odds).abs() < 1e-9,
            "{}: {}",
            self.name,
            found.odds
        );
    }
}

/// Every line.
fn lines() -> [Line; 15] {
    [
        retreat_for_the_energy(),
        no_lunatone(),
        three_recon_directives(),
        nighttime_mine_in_the_way(),
        ultra_ball_for_chien_pao(),
        one_free_bench_spot(),
        petrel_for_rare_candy(),
        lillies_instead_of_petrel(),
        fezandipiti_ex_or_mega_rayquaza_ex(false),
        fezandipiti_ex_or_mega_rayquaza_ex(true),
        five_energy_in_one_turn(),
        ultra_ball_first(),
        mega_venusaur_ex("7, 13 cards", 13, 2, 145.0 / 572.0),
        mega_venusaur_ex("7, 20 cards", 20, 2, 8686.0 / 100947.0),
        mega_venusaur_ex("7, 13 cards, 1 Mega Venusaur ex", 13, 1, 162.0 / 1001.0),
    ]
}

/// The forward search's odds at the end of the session's record.
fn searched(s: &Session, goal: &Goal) -> Odds {
    let record = s.record().clone();
    let question = Question {
        cards: cards(),
        record: &record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    };
    match forward(&question, &|_| false, &mut |_| {}).unwrap() {
        Found::Odds(odds) => odds,
        Found::AlreadyTrue => panic!("already true"),
    }
}

/// Going second, your turn 2: Solrock Active with a Fighting Energy (Retreat Cost 1) and Riolu
/// on the Bench, both since last turn; this turn's attachment unused. In hand: Night Stretcher,
/// `lunatone`, 2 Boss's Orders and 2 Hariyama. The prizes are known. The deck's 45: 3 Mega
/// Lucario ex, 8 Fighting Energy, 2 Night Stretcher, 3 Fighting Gong, 29 that can't help.
fn solrock_active_with_the_energy(lunatone: &'static str) -> Session<'static> {
    let deck = decklist(&[
        (SOLROCK, 1),
        (RIOLU, 1),
        (LUNATONE, 1),
        (POKE_PAD, 1),
        (MEGA_LUCARIO_EX, 3),
        (FIGHTING, 9),
        (NIGHT_STRETCHER, 3),
        (FIGHTING_GONG, 3),
        (BOSSS_ORDERS, 4),
    ]);
    let hand = [
        SOLROCK,
        RIOLU,
        FIGHTING,
        POKE_PAD,
        NIGHT_STRETCHER,
        lunatone,
        BOSSS_ORDERS,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    let solrock = active(&s);
    attach(&mut s, FIGHTING, solrock);
    next_turn(&mut s, BOSSS_ORDERS);
    play_first(&mut s, POKE_PAD);
    assert_eq!(s.state().print_of(benched(&s, 0)), Some(RIOLU));
    s
}

/// Mega Lucario ex to attack with Aura Jab {F}, with only Riolu in play and no Energy in hand.
/// Bench Lunatone, retreat Solrock for Riolu (its Energy is discarded), Night Stretcher takes
/// that Energy back, Lunar Cycle discards it and draws 3: they must hold Mega Lucario ex and
/// something for the attachment (a Fighting Energy, Fighting Gong or Night Stretcher).
/// Of 45 cards, 3 are the first and 13 the second:
/// 1 - (C(42,3) + C(32,3) - C(29,3)) / C(45,3) = 234/2365.
fn retreat_for_the_energy() -> Line {
    Line {
        name: "1, retreat for the Energy Lunar Cycle needs",
        board: solrock_active_with_the_energy(LUNATONE),
        goal: can_attack(MEGA_LUCARIO_EX, "Aura Jab"),
        odds: 234.0 / 2365.0,
    }
}

/// The same with no Lunatone: nothing draws, so Mega Lucario ex never comes.
fn no_lunatone() -> Line {
    Line {
        name: "1, with no Lunatone",
        board: solrock_active_with_the_energy(HARIYAMA),
        goal: can_attack(MEGA_LUCARIO_EX, "Aura Jab"),
        odds: 0.0,
    }
}

/// Going second, your turn 2: Drakloak Active, Drakloak and Dreepy on the Bench, no Energy. In hand:
/// Rosa's Encouragement, Poké Pad, Fire Energy and Boss's Orders. You have 4 Prize cards left, known,
/// and your opponent 3; the discard pile is empty. The deck's 20: Drakloak, 2 Dragapult ex, 2 Ultra Ball,
/// 3 Psychic Energy, 2 Fire Energy, 10 that can't help.
fn two_drakloak_and_dreepy() -> Session<'static> {
    let deck = decklist(&[
        (DREEPY, 3),
        (DRAKLOAK, 3),
        (ROSA, 1),
        (POKE_PAD, 1),
        (BOSSS_ORDERS, 1),
        (DRAGAPULT_EX, 2),
        (ULTRA_BALL, 2),
        (PSYCHIC, 3),
        (FIRE, 3),
    ]);
    let hand = [DREEPY, DREEPY, DREEPY, DRAKLOAK, DRAKLOAK, HARIYAMA, HARIYAMA];
    let s = your_turn_1_going_second(deck, &hand, 2, &[HARIYAMA; 6], HARIYAMA);
    let onto = [active(&s), benched(&s, 0)];
    let place = |zone| Loc { zone, player: None };
    let evolve = |(&card, on)| ChangeKind::Move {
        cards: vec![card],
        to: place(Zone::Stack { on }),
    };
    let evolved = in_hand(&s, DRAKLOAK).iter().zip(onto).map(evolve).collect();
    let mut s = with_changes(&s, evolved);
    next_turn(&mut s, HARIYAMA);
    // The Hariyama in hand, 2 of your Prize cards and the deck past 20 are out of the way, and the
    // opponent has taken 3.
    let [me, them] = &s.state().players;
    let gone = |cards: &[u32]| ChangeKind::Move {
        cards: cards.to_vec(),
        to: place(Zone::LostZone),
    };
    let taken = ChangeKind::Move {
        cards: them.prizes[..3].to_vec(),
        to: place(Zone::Hand),
    };
    let mut next = s.state().cards.keys().max().unwrap() + 1000;
    let mut deal = |prints: &[&str], zone| ChangeKind::FromDeck {
        player: 0,
        cards: prints
            .iter()
            .map(|&print| {
                next += 1;
                NewCard {
                    id: next,
                    card: Some(print.into()),
                }
            })
            .collect(),
        to: place(zone),
        seen: None,
    };
    let past = me.deck.size() as usize - 20 - 4;
    let changes = vec![
        gone(&me.hand),
        gone(&me.prizes[..2]),
        taken,
        deal(&[ROSA, POKE_PAD, FIRE, BOSSS_ORDERS], Zone::Hand),
        deal(&vec![HARIYAMA; past], Zone::LostZone),
    ];
    let s = with_changes(&s, changes);
    let looked = ChangeKind::LookAtDeck {
        player: 0,
        contents: s.state().players[0].deck.contents.clone(),
    };
    let s = with_changes(&s, vec![looked]);
    let [me, them] = &s.state().players;
    let sizes = (me.deck.size(), me.hand.len(), me.prizes.len(), them.prizes.len());
    assert_eq!(sizes, (20, 4, 4, 3));
    s
}

/// Dragapult ex to attack with Phantom Dive {R}{P}: Poké Pad for the third Drakloak, onto Dreepy, three
/// Recon Directives, Ultra Ball for Dragapult ex discarding Energy, Rosa's Encouragement for it. The
/// odds were counted outside the solver, over the orders of the cards looked at (`docs/test-lines.md`).
fn three_recon_directives() -> Line {
    Line {
        name: "2, Recon Directives, Ultra Ball and Rosa's Encouragement",
        board: two_drakloak_and_dreepy(),
        goal: can_attack(DRAGAPULT_EX, "Phantom Dive"),
        odds: 24389.0 / 77520.0,
    }
}

/// Going second, your turn 2: Dragapult ex Active with no Energy, Nighttime Mine in play, `benched`
/// Makuhita on the Bench. In hand: Poké Pad, Ultra Ball and 2 that can't help. The prizes are known. The
/// deck's 15: Chien-Pao, Meowth ex, Crispin, a Fire and a Psychic Energy, 10 that can't help.
fn dragapult_ex_and_nighttime_mine(benched: usize) -> Session<'static> {
    let pokemon = |stack: &[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    let mut in_play = vec![pokemon(&[DREEPY, DRAKLOAK, DRAGAPULT_EX])];
    in_play.extend((0..benched).map(|_| pokemon(&[MAKUHITA])));
    let board = Board {
        pokemon: in_play,
        stadium: Some(NIGHTTIME_MINE),
        hand: vec![POKE_PAD, ULTRA_BALL, HARIYAMA, HARIYAMA],
        deck: [
            &[CHIEN_PAO, MEOWTH_EX, CRISPIN, FIRE, PSYCHIC][..],
            &[HARIYAMA; 10],
        ]
        .concat(),
        ..Board::default()
    };
    board.build()
}

/// Dragapult ex to attack with Phantom Dive {R}{P}, {C} more while Nighttime Mine is in play. Poké Pad
/// finds Chien-Pao, which discards it; Ultra Ball finds Meowth ex, which finds Crispin; Crispin attaches
/// one Energy and the attachment is the other. Every step is certain.
fn nighttime_mine_in_the_way() -> Line {
    Line {
        name: "3, Nighttime Mine in the way",
        board: dragapult_ex_and_nighttime_mine(3),
        goal: can_attack(DRAGAPULT_EX, "Phantom Dive"),
        odds: 1.0,
    }
}

/// Its mistake: Ultra Ball has found Chien-Pao. Poké Pad can't find Meowth ex, which has a Rule Box, so
/// nothing finds an Energy.
fn ultra_ball_for_chien_pao() -> Line {
    let mut s = dragapult_ex_and_nighttime_mine(3);
    let card = in_hand(&s, ULTRA_BALL)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let discarded = in_hand(&s, HARIYAMA).into_iter().map(Pick::Card);
    s.answer(&discarded.collect::<Vec<_>>()).unwrap();
    s.answer(&[Pick::Print(CHIEN_PAO.into())]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    Line {
        name: "3, its mistake: Ultra Ball for Chien-Pao",
        board: s,
        goal: can_attack(DRAGAPULT_EX, "Phantom Dive"),
        odds: 0.0,
    }
}

/// With 1 free Bench spot, Chien-Pao and Meowth ex don't both fit.
fn one_free_bench_spot() -> Line {
    Line {
        name: "3, with 1 free Bench spot",
        board: dragapult_ex_and_nighttime_mine(4),
        goal: can_attack(DRAGAPULT_EX, "Phantom Dive"),
        odds: 0.0,
    }
}

/// Going second, your turn 2, 5 Prize cards left (Lillie's Determination draws 6): Abra Active since
/// last turn, no Energy. In hand: Meowth ex and Alakazam. The prizes are known, and no Kadabra
/// is left. The deck's 20: Team Rocket's Petrel, Rare Candy, 3 Psychic Energy, 2 Lillie's
/// Determination, 13 that can't help.
fn abra_with_meowth_ex_and_alakazam() -> Session<'static> {
    let deck = decklist(&[
        (ABRA, 1),
        (ALAKAZAM, 1),
        (MEOWTH_EX, 1),
        (POKE_PAD, 1),
        (PETREL, 1),
        (RARE_CANDY, 1),
        (PSYCHIC, 3),
        (LILLIES_DETERMINATION, 2),
    ]);
    let hand = [ABRA, ALAKAZAM, POKE_PAD, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA];
    let prizes = [MEOWTH_EX, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    // The Prize card taken is Meowth ex. The Hariyama in hand, and 25 more off the deck, are in the
    // discard pile.
    let s = after_taking_a_prize(s);
    let s = with_in_discard(&s, &in_hand(&s, HARIYAMA));
    let next = s.state().cards.keys().max().unwrap() + 1000;
    let discarded = ChangeKind::FromDeck {
        player: 0,
        cards: (next..next + 25)
            .map(|id| NewCard {
                id,
                card: Some(HARIYAMA.into()),
            })
            .collect(),
        to: Loc {
            zone: Zone::Discard,
            player: None,
        },
        seen: None,
    };
    let mut s = with_changes(&s, vec![discarded]);
    play_first(&mut s, POKE_PAD);
    let me = &s.state().players[0];
    assert_eq!((me.deck.size(), me.prizes.len(), me.hand.len()), (20, 5, 2));
    s
}

/// Alakazam to attack with Powerful Hand {P}. Meowth ex finds Petrel, Petrel finds Rare Candy,
/// Alakazam evolves from Abra and Psychic Draw draws 3 of the 18 left, for 1 of the 3 Psychic Energy:
/// 1 - C(15,3) / C(18,3) = 361/816.
fn petrel_for_rare_candy() -> Line {
    Line {
        name: "4, Meowth ex for Petrel for Rare Candy",
        board: abra_with_meowth_ex_and_alakazam(),
        goal: can_attack(ALAKAZAM, "Powerful Hand"),
        odds: 361.0 / 816.0,
    }
}

/// Its mistake: Meowth ex has found Lillie's Determination, which shuffles Alakazam away. 6 of the 20
/// cards then have to hold Alakazam and Rare Candy, and a Psychic Energy among them or among the 3
/// of the 14 left that Psychic Draw draws:
/// (C(18,4) - C(15,4) * C(11,3) / C(14,3)) / C(20,6) = 651/10336.
fn lillies_instead_of_petrel() -> Line {
    let mut s = abra_with_meowth_ex_and_alakazam();
    let card = in_hand(&s, MEOWTH_EX)[0];
    s.submit(Command::PlayBasic { card }).unwrap();
    assert!(matches!(s.pause(), Pause::Choice(c) if c.kind == ChoiceKind::May));
    s.answer(&[Pick::Card(card)]).unwrap();
    s.answer(&[Pick::Print(LILLIES_DETERMINATION.into())]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    Line {
        name: "4, its mistake: Meowth ex for Lillie's Determination",
        board: s,
        goal: can_attack(ALAKAZAM, "Powerful Hand"),
        odds: 651.0 / 10336.0,
    }
}

/// Mega Rayquaza ex to attack with Storm Emerald {R}{L}{C}, with at least 7 Fire and Lightning Energy in
/// total on your Pokémon.
fn storm_emerald_with_7() -> Goal {
    let total = Goal::EnergyAttached {
        pokemon: None,
        energy: vec!["Fire".into(), "Lightning".into()],
        at_least: 7,
    };
    Goal::And {
        parts: vec![can_attack(RAYQUAZA_EX, "Storm Emerald"), total],
    }
}

fn with_energy(print: &'static str, attached: &[&'static str]) -> InPlayNow {
    InPlayNow {
        stack: vec![print],
        attached: attached.to_vec(),
    }
}

/// 5 of the 7 Energy are in play and 1 Bench spot is free. Fezandipiti ex draws 3 of 20 cards: one of the 2
/// Crispin (1 attached, 1 for the attachment) or the 2 Glass Trumpet (2 attached), 1 - C(16,3) / C(20,3) =
/// 29/57. A second Mega Rayquaza ex attaches only 1. With a Fire Energy in hand 1 is enough, and it is the
/// better play: an Energy among the top 4 of 20 with 6, 1 - C(14,4) / C(20,4) = 3844/4845.
fn fezandipiti_ex_or_mega_rayquaza_ex(fire_in_hand: bool) -> Line {
    let mut deck = vec![CRISPIN, CRISPIN, GLASS_TRUMPET, GLASS_TRUMPET];
    deck.extend([FIRE, FIRE, FIRE, LIGHTNING, LIGHTNING, LIGHTNING]);
    deck.resize(20, BOSS);
    let mut hand = vec![FEZANDIPITI_EX, RAYQUAZA_EX, CYRANO];
    hand.extend(fire_in_hand.then_some(FIRE));
    let board = Board {
        pokemon: vec![
            with_energy(RAYQUAZA_EX, &[FIRE, LIGHTNING, FIRE]),
            with_energy(TERAPAGOS_EX, &[LIGHTNING]),
            with_energy(SNORLAX, &[FIRE]),
            with_energy(MAKUHITA, &[]),
            with_energy(MAKUHITA, &[]),
        ],
        hand,
        discard: vec![FIRE, LIGHTNING],
        deck,
        knocked_out: true,
        ..Board::default()
    };
    let (name, odds) = match fire_in_hand {
        false => ("5, Fezandipiti ex for 2 more Energy", 29.0 / 57.0),
        true => (
            "5, with a Fire Energy in hand: a second Mega Rayquaza ex",
            3844.0 / 4845.0,
        ),
    };
    Line {
        name,
        board: board.build(),
        goal: storm_emerald_with_7(),
        odds,
    }
}

/// Terapagos ex Active, Mega Rayquaza ex on the Bench with no Energy, 2 Energy on the others. Crispin and the
/// attachment are 2, the first Glass Trumpet 2 more (1 on Mega Rayquaza ex, before it is the Active),
/// Blowtorch discards the Fire Energy for the second one, the seventh. Every step is certain.
fn five_energy_in_one_turn() -> Line {
    let board = Board {
        pokemon: vec![
            with_energy(TERAPAGOS_EX, &[FIRE]),
            with_energy(RAYQUAZA_EX, &[]),
            with_energy(LATIAS_EX, &[]),
            with_energy(SNORLAX, &[LIGHTNING]),
        ],
        stadium: Some(NIGHTTIME_MINE),
        hand: vec![CRISPIN, GLASS_TRUMPET, GLASS_TRUMPET, BLOWTORCH, FIRE],
        discard: vec![FIRE, LIGHTNING],
        deck: [&[FIRE, FIRE, LIGHTNING, LIGHTNING][..], &[FILLER_STAGE_2; 6]].concat(),
        ..Board::default()
    };
    Line {
        name: "6, 5 Energy in one turn",
        board: board.build(),
        goal: storm_emerald_with_7(),
        odds: 1.0,
    }
}

/// The choice of test line 7 with cards that have files: Ultra Ball could take Mega Lucario ex,
/// but Lillie's Determination shuffles it back, so playing it first only discards 2 cards that
/// can't help. Going second with 6 Prize cards: draw 8. The deck's 46 hold 10 Mega Lucario ex and
/// the 1 Fighting Gong wanted with it. Played first, the 8 come from 48 cards; kept, from 51
/// with Ultra Ball an eleventh way to Mega Lucario ex: 531273/3811606 against 2560711/19295850.
fn ultra_ball_first() -> Line {
    let deck = decklist(&[
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (ULTRA_BALL, 1),
        (LILLIES_DETERMINATION, 1),
        (MEGA_LUCARIO_EX, 10),
        (FIGHTING_GONG, 1),
    ]);
    let hand = [
        SOLROCK,
        POKE_PAD,
        ULTRA_BALL,
        LILLIES_DETERMINATION,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut board = your_turn_1_going_second(deck, &hand, 0, &[HARIYAMA; 6], HARIYAMA);
    play_first(&mut board, POKE_PAD);
    Line {
        name: "7, Ultra Ball before Lillie's Determination, with cards that have files",
        board,
        goal: Goal::And {
            parts: vec![name_in_hand(MEGA_LUCARIO_EX), name_in_hand(FIGHTING_GONG)],
        },
        odds: 531273.0 / 3811606.0,
    }
}

/// Going second, your turn 2, 2 Prize cards left (Lillie's Determination draws 6), 1 free Bench spot, no
/// Stadium. In hand: Bulbasaur, `hand` and the turn's draw, which can't help. A deck of `size` with 1 Forest of Vitality, 2 Ivysaur, `megas`
/// Mega Venusaur ex, 1 Poké Pad and `also`; the rest can't help.
fn bulbasaur_in_hand(
    hand: &[&'static str],
    size: usize,
    megas: usize,
    also: &[&'static str],
) -> Session<'static> {
    let mut in_deck = [&[FOREST, IVYSAUR, IVYSAUR, POKE_PAD][..], also].concat();
    in_deck.extend(vec![MEGA_VENUSAUR_EX; megas]);
    in_deck.resize(size, FILLER_STAGE_2);
    let board = Board {
        pokemon: vec![
            InPlayNow {
                stack: vec![MAKUHITA],
                attached: Vec::new(),
            };
            5
        ],
        hand: [&[BULBASAUR][..], hand].concat(),
        deck: in_deck,
        ..Board::default()
    };
    let s = board.build();
    let taken = ChangeKind::Move {
        cards: s.state().players[0].prizes[..4].to_vec(),
        to: Loc {
            zone: Zone::LostZone,
            player: None,
        },
    };
    let s = with_changes(&s, vec![taken]);
    let me = &s.state().players[0];
    let sizes = (
        me.deck.size() as usize,
        me.hand.len(),
        me.prizes.len(),
        me.bench.len(),
    );
    assert_eq!(sizes, (size, 5, 2, 4));
    s
}

fn mega_venusaur_in_play() -> Goal {
    in_play(MEGA_VENUSAUR_EX, Place::InPlay)
}

/// Mega Venusaur ex in play: bench Bulbasaur, then Lillie's Determination for Forest of Vitality and what
/// it evolves into, with Ultra Ball played before it or kept, whichever is better. Counted outside the
/// solver, over the kinds of 6 cards drawn (`docs/test-lines.md`).
fn mega_venusaur_ex(name: &'static str, size: usize, megas: usize, odds: f64) -> Line {
    let hand = [ULTRA_BALL, LILLIES_DETERMINATION, FILLER_STAGE_2];
    Line {
        name,
        board: bulbasaur_in_hand(&hand, size, megas, &[]),
        goal: mega_venusaur_in_play(),
        odds,
    }
}

#[test]
fn retreating_for_the_energy_lunar_cycle_discards() {
    retreat_for_the_energy().check();
}

#[test]
fn without_lunatone_the_same_board_has_no_line() {
    no_lunatone().check();
}

#[test]
#[ignore = "by hand: 2.5 million positions, about 100 s"]
fn recon_directives_ultra_ball_and_rosas_encouragement() {
    three_recon_directives().check();
}

/// Its decision to check: the first Recon Directive shows Ultra Ball and Psychic Energy. Ultra Ball,
/// played at once, is better (57.94%) than the Psychic Energy (23.53%).
#[test]
fn of_ultra_ball_and_psychic_energy_ultra_ball_is_the_one_to_take() {
    for (taken, percent) in [(ULTRA_BALL, 57.94), (PSYCHIC, 23.53)] {
        let mut s = two_drakloak_and_dreepy();
        let card = in_hand(&s, POKE_PAD)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[Pick::Print(DRAKLOAK.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        let (card, onto) = (in_hand(&s, DRAKLOAK)[0], benched(&s, 1));
        s.submit(Command::Evolve { card, onto }).unwrap();
        s.submit(Command::UseAbility { pokemon: active(&s) }).unwrap();
        s.call(Outcome::Cards(vec![ULTRA_BALL.into(), PSYCHIC.into()]))
            .unwrap();
        let seen = s.state().players[0].pending.clone();
        let card = seen
            .into_iter()
            .find(|&c| s.state().print_of(c) == Some(taken))
            .unwrap();
        s.answer(&[Pick::Card(card)]).unwrap();
        while s.pause() != &Pause::Commands(0) {
            s.roll().unwrap();
        }
        let found = searched(&s, &can_attack(DRAGAPULT_EX, "Phantom Dive"));
        assert!(found.whole);
        assert!(
            (found.odds * 100.0 - percent).abs() < 0.005,
            "{taken}: {}",
            found.odds
        );
    }
}

#[test]
fn chien_pao_clears_nighttime_mine_and_crispin_pays_for_phantom_dive() {
    nighttime_mine_in_the_way().check();
}

#[test]
fn ultra_ball_for_chien_pao_leaves_meowth_ex_in_the_deck() {
    ultra_ball_for_chien_pao().check();
}

#[test]
fn with_1_free_bench_spot_nighttime_mine_stays_or_crispin_isnt_found() {
    one_free_bench_spot().check();
}

#[test]
fn meowth_ex_finds_petrel_which_finds_rare_candy() {
    petrel_for_rare_candy().check();
}

#[test]
fn meowth_ex_for_lillies_determination_shuffles_alakazam_away() {
    lillies_instead_of_petrel().check();
}

#[test]
fn fezandipiti_ex_finds_2_energy_and_a_second_mega_rayquaza_ex_1() {
    fezandipiti_ex_or_mega_rayquaza_ex(false).check();
    fezandipiti_ex_or_mega_rayquaza_ex(true).check();
}

#[test]
fn two_glass_trumpets_crispin_and_blowtorch_put_7_energy_in_play() {
    five_energy_in_one_turn().check();
}

#[test]
fn ultra_ball_before_lillies_determination_shuffles_its_card_back() {
    ultra_ball_first().check();
}

/// Each play of line 7's choice, and the better one from the start.
#[test]
fn ultra_ball_before_lillies_determination_or_kept_for_mega_venusaur_ex() {
    for (size, megas, first, kept) in [
        (13, 2, 145.0 / 572.0, 159.0 / 728.0),
        (20, 2, 1537.0 / 19380.0, 8686.0 / 100947.0),
        (13, 1, 5.0 / 33.0, 162.0 / 1001.0),
    ] {
        let line = mega_venusaur_ex("7", size, megas, f64::max(first, kept));
        line.check();
        // Played first, it takes Mega Venusaur ex, which goes back into the deck.
        let mut s = line.board;
        let basic = in_hand(&s, BULBASAUR)[0];
        s.submit(Command::PlayBasic { card: basic }).unwrap();
        let card = in_hand(&s, ULTRA_BALL)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        let discarded = in_hand(&s, FILLER_STAGE_2).into_iter().map(Pick::Card);
        s.answer(&discarded.collect::<Vec<_>>()).unwrap();
        s.answer(&[Pick::Print(MEGA_VENUSAUR_EX.into())]).unwrap();
        let played = Line {
            name: "played first",
            board: s,
            goal: mega_venusaur_in_play(),
            odds: first,
        };
        played.check();
        // Kept, it goes into the deck with the other 2: the same 16 cards (or 23) as with it in the
        // deck and another that can't help in the hand, where it can't be played first.
        let hand = [LILLIES_DETERMINATION, FILLER_STAGE_2, FILLER_STAGE_2];
        let kept = Line {
            name: "kept",
            board: bulbasaur_in_hand(&hand, size, megas, &[ULTRA_BALL]),
            goal: mega_venusaur_in_play(),
            odds: kept,
        };
        kept.check();
    }
}

/// Writes every line to `tests/fixtures/test-lines.json`, committed, as `tests/both_solvers.rs`
/// writes its questions.
#[test]
fn the_lines_are_written_for_both_solvers() {
    let lines: Vec<_> = lines()
        .iter()
        .map(|line| {
            let record = line.board.record();
            serde_json::json!({
                "label": format!("test line: {}", line.name),
                "record": serde_json::from_str::<serde_json::Value>(&record.to_json()).unwrap(),
                "node": record.main_line_end(),
                "goal": line.goal,
                "known": { "odds": line.odds },
            })
        })
        .collect();
    let json = serde_json::to_string_pretty(&lines).unwrap() + "\n";
    let path = format!("{}/tests/fixtures/test-lines.json", env!("CARGO_MANIFEST_DIR"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(json.as_str()) {
        std::fs::write(&path, json).unwrap();
    }
}

fn name_in_hand(print: &str) -> Goal {
    Goal::InHand {
        cards: CardGroup {
            names: vec![name(print)],
            prints: Vec::new(),
        },
        at_least: 1,
    }
}
