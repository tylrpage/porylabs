//! What each word does, described once (`describe.rs`, #266): each word's description hidden in
//! turn, and lines that need a reading the forward search didn't have. The seam is the forward
//! search's odds, against the plain search (every speed-up off, so it reads no description) or
//! odds worked out by hand from the card text.

use std::collections::{BTreeMap, BTreeSet};

use super::can_attack::{active, attach, benched};
use super::inert::{SOLROCK, contents, play_first};
use super::*;
use crate::cards::{self, CardDef, CardEffect, Script};
use crate::engine::{Condition, ContinuousEffect, Effect, continuous::Source};
use crate::game::action::{ChangeKind, ConditionKind, DeckPos, Zone};
use crate::solver::by_thinning::without_thinning_or;
use crate::solver::describe::{Reader, Word};
use crate::solver::forward::{Found, NotSupported, Odds, With, forward_with};
use crate::solver::{Expand, GoalAnswer, Place, Print, Question, Thinning, odds_with_known_cards};

const ABRA: &str = "MEG-54"; // Basic, Retreat Cost 1
const KADABRA: &str = "MEG-55"; // Retreat Cost 1
const ALAKAZAM: &str = "MEG-56"; // Stage 2, Retreat Cost 1
const RARE_CANDY: &str = "MEG-125";
const TOOL_SCRAPPER: &str = "ASC-212";
const FESTIVAL_GROUNDS: &str = "PRE-108";
const DUNSPARCE: &str = "JTG-120";
const DUDUNSPARCE: &str = "PRE-80";
const SWITCH: &str = "MEG-130";
const GENESECT: &str = "SFA-40"; // ACE Nullifier: with a Tool, the opponent can't play ACE SPECs
const FLUTTER_MANE: &str = "PRE-43"; // Active: the opponent's Active has no Abilities
const PRECIOUS_TROLLEY: &str = "SSP-185"; // ACE SPEC Item: Basics from the deck to the Bench
const ENRICHING_ENERGY: &str = "SSP-191"; // provides {C}; attached from the hand: draw 4

pub(super) fn question<'a>(record: &'a Record, goal: &'a Goal) -> Question<'a> {
    Question {
        cards: cards(),
        record,
        node: record.main_line_end(),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    }
}

/// The forward search's finished odds with this word hidden, if any.
pub(super) fn searched(s: &Session, goal: &Goal, hidden: Option<Word>) -> Odds {
    let record = s.record().clone();
    match forward_with(
        &question(&record, goal),
        With {
            reader: Reader {
                hidden,
                ..Reader::default()
            },
            ..With::default()
        },
        &|_| false,
        &mut |_| {},
    )
    .unwrap()
    {
        Found::Odds(odds) => {
            assert!(odds.whole);
            assert!(odds.work.told_apart.is_empty(), "{:?}", odds.work.told_apart);
            odds
        }
        Found::AlreadyTrue => panic!("already true"),
    }
}

pub(super) fn in_play(print: &str, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name(print)],
            prints: Vec::new(),
        },
        at_least: 1,
        place,
    }
}

// ---- each word hidden in turn --------------------------------------------------------------

/// A condition, as a word.
fn asked(condition: Condition) -> (String, Word) {
    (format!("if {condition:?}"), Word::of_condition(&condition))
}

/// The words of a continuous effect: what it changes, and the condition it holds under.
pub(super) fn lasting_words(e: &ContinuousEffect) -> Vec<(String, Word)> {
    let kind = (format!("{:?}", e.kind), Word::of_continuous(e));
    [kind].into_iter().chain(e.when.clone().map(asked)).collect()
}

/// The words of a script, those inside others too.
pub(super) fn words_of(script: &Script) -> BTreeMap<String, Word> {
    fn walk(effect: &Effect, out: &mut BTreeMap<String, Word>) {
        match effect {
            Effect::ThisTurn(e) => out.extend(lasting_words(e)),
            Effect::When { condition, then } => {
                out.extend([asked(condition.clone())]);
                walk(then, out);
            }
            Effect::Draw {
                instead: Some((condition, _)),
                ..
            } => out.extend([asked(condition.clone())]),
            Effect::FlipCoin { heads: Some(heads) } => walk(heads, out),
            // One the player may leave (`may`) isn't known as a whole, whatever its steps: none is read on its own.
            Effect::Modes { modes, may: None } => modes.iter().flatten().for_each(|e| walk(e, out)),
            _ => {}
        }
        out.insert(format!("{effect:?}"), Word::of(effect));
    }
    let conditions = script.conditions.iter().chain(&script.rules.unless);
    let mut out: BTreeMap<String, Word> = conditions.map(|c| asked(c.clone())).collect();
    script
        .costs
        .iter()
        .chain(&script.steps)
        .for_each(|e| walk(e, &mut out));
    out
}

/// Each part of a card: its name, whether it can run before this turn's goal is checked, and
/// its words. Read from the card file here, apart from the solver's own reading.
pub(super) fn parts(def: &CardDef) -> Vec<(Option<String>, bool, BTreeMap<String, Word>)> {
    let card = cards().of_print(def.print).unwrap();
    let mut text: BTreeMap<String, Word> = BTreeMap::new();
    let mut out = Vec::new();
    match &def.effect {
        CardEffect::Item(s) | CardEffect::Supporter(s) => text.extend(words_of(s)),
        CardEffect::Energy(e) => text.extend(e.on_attach.iter().flat_map(|t| words_of(&t.script))),
        CardEffect::Pokemon(p) => {
            text.extend(p.ability.iter().flat_map(|a| words_of(&a.script)));
            for (attack, script) in &p.attacks {
                out.push((Some(attack.to_string()), false, words_of(script)));
            }
        }
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    text.extend(def.stadium_use.iter().flat_map(words_of));
    text.extend(def.when_benched.iter().flat_map(|t| words_of(&t.script)));
    for e in &def.continuous {
        let words = lasting_words(e);
        match e.source {
            Source::Attack(attack) => out.push((Some(attack.into()), false, words.into_iter().collect())),
            _ => text.extend(words),
        }
    }
    out.extend(
        def.when_damaged
            .iter()
            .map(|t| (None, false, words_of(&t.script))),
    );
    let ability = card.abilities.first().map(|a| a.name.clone());
    out.push((ability, true, text));
    out
}

/// Your turn 2 going second, the prizes known: Riolu Active (Retreat Cost 2), with a Fighting
/// Energy when `charged`, and Makuhita on the Bench since last turn; the turn's attachment and
/// Supporter unused. In hand: the card, a Hariyama and 2 Fighting Energy (1 when `charged`); in
/// the discard pile Solrock, a Fighting Energy and Poké Pad. The deck's 6: Solrock, Poké Pad,
/// Fighting Energy, 3 Mega Lucario ex.
fn small_board(card: &'static str, charged: bool) -> Session<'static> {
    let mut list = vec![
        (RIOLU, 1),
        (MAKUHITA, 1),
        (POKE_PAD, 2),
        (FIGHTING, 4),
        (SOLROCK, 2),
        (HARIYAMA, 7),
        (MEGA_LUCARIO_EX, 3),
    ];
    match list.iter_mut().find(|(p, _)| *p == card) {
        Some((_, n)) => *n += 1,
        None => list.push((card, 1)),
    }
    let hand = [RIOLU, MAKUHITA, POKE_PAD, FIGHTING, SOLROCK, card, HARIYAMA];
    let mut s = your_turn_1_going_second(contents(&list), &hand, 1, &[HARIYAMA; 6], FIGHTING);
    play_first(&mut s, POKE_PAD);
    if charged {
        let riolu = active(&s);
        attach(&mut s, FIGHTING, riolu);
    }
    next_turn(&mut s, FIGHTING);
    let first = |print| crate::cards::testing::in_hand(&s, print)[0];
    with_in_discard(&s, &[first(SOLROCK), first(FIGHTING)])
}

/// The plain search's odds, reading no description; `None` past the cap, or already true.
pub(super) fn plain(s: &Session, goal: &Goal) -> Option<f64> {
    let record = s.record();
    let plain = SpeedUps {
        // Exact by what the engine does, not by a description: the same position twice.
        transpositions: true,
        ..SpeedUps::NONE
    };
    let found = odds_with_known_cards(&question(record, goal), plain, 20_000);
    match found {
        Ok((GoalOdds::Odds { odds }, _)) => Some(odds),
        Ok((GoalOdds::AlreadyTrue, _)) | Err(super::super::SolveError::TooBig) => None,
        Err(e) => panic!("{e:?}"),
    }
}

/// Every card file's card on the small board: with nothing hidden, and with each of its words
/// hidden in turn. The parts that use the hidden word are named, those and no
/// other new ones; the odds never pass the plain search's, nor the search's own with it read.
#[test]
fn a_word_with_no_description_leaves_out_the_parts_that_use_it_and_names_them() {
    let goals = [
        (false, in_hand(SOLROCK, 1)),
        (false, in_play(MAKUHITA, Place::Active)),
        (false, in_play(SOLROCK, Place::InPlay)),
        (
            true,
            Goal::EnergyAttached {
                pokemon: Some(name(MAKUHITA)),
                energy: Vec::new(),
                at_least: 2,
            },
        ),
    ];
    let (mut compared, mut lower) = (0, BTreeSet::new());
    let (mut used, mut skipped) = (BTreeMap::new(), BTreeSet::new());
    for def in cards::defs() {
        let boards = [false, true].map(|charged| small_board(def.print, charged));
        let words: BTreeMap<String, Word> = parts(&def).into_iter().flat_map(|(_, _, w)| w).collect();
        let distinct: Vec<(&String, Word)> = {
            let mut seen = Vec::new();
            let new = |(_, w): &(&String, Word)| {
                !seen.contains(w) && {
                    seen.push(*w);
                    true
                }
            };
            words.iter().map(|(text, w)| (text, *w)).filter(new).collect()
        };
        for (charged, goal) in &goals {
            let s = &boards[*charged as usize];
            let Some(most) = plain(s, goal) else {
                skipped.insert(def.name);
                continue;
            };
            compared += 1;
            let read = searched(s, goal, None);
            assert!(
                read.odds <= most + 1e-9,
                "{}: {} over {most}",
                def.name,
                read.odds
            );
            if read.odds < most - 1e-9 {
                let record = s.record().clone();
                let question = question(&record, goal);
                let least = |texts: &[Print]| {
                    let found = without_thinning_or(&question, SpeedUps::NONE, 1_000_000, texts);
                    found.unwrap().1
                };
                // A text not known with nothing hidden is left out and named: never below the odds without it.
                let unread = read.not_supported.iter().filter(|n| n.wholly && n.this_turn);
                let unread: Vec<Print> = unread.map(|n| n.card.clone()).collect();
                let by_thinning = least(&[]);
                assert!(
                    read.odds >= by_thinning - 1e-9
                        || (!unread.is_empty() && read.odds >= least(&unread) - 1e-9),
                    "{}: {} under {by_thinning}, not by thinning, nor without {unread:?}",
                    def.name,
                    read.odds
                );
            }
            for (text, word) in &distinct {
                used.insert(label(text), ());
                let hidden = searched(s, goal, Some(*word));
                let case = format!("{}, {goal:?}, without {text}", def.name);
                assert!(hidden.odds <= most + 1e-9, "{case}: {} over {most}", hidden.odds);
                assert!(
                    hidden.odds <= read.odds + 1e-9,
                    "{case}: {} over {}",
                    hidden.odds,
                    read.odds
                );
                if hidden.odds < read.odds - 1e-9 {
                    lower.insert(label(text));
                }
                let named = |odds: &Odds| -> BTreeSet<(Option<String>, bool)> {
                    let of_card = |n: &&NotSupported| n.card == def.print;
                    let why = |n: &&NotSupported| n.what.contains("hidden");
                    odds.not_supported
                        .iter()
                        .filter(|n| of_card(n) && why(n))
                        .map(|n| (n.part.clone(), n.this_turn))
                        .collect()
                };
                let uses: BTreeSet<_> = parts(&def)
                    .into_iter()
                    .filter(|(_, _, words)| words.values().any(|w| w == word))
                    .map(|(part, this_turn, _)| (part, this_turn))
                    .collect();
                // A part not known with nothing hidden is named for that, or for the hidden word.
                let parts_of = |n: &&NotSupported| n.card == def.print && n.wholly;
                let unread = read.not_supported.iter().filter(parts_of);
                let unread: BTreeSet<_> = unread.map(|n| (n.part.clone(), n.this_turn)).collect();
                assert_eq!(&named(&hidden) | &unread, &uses | &unread, "{case}");
                assert!(named(&read).is_empty(), "{case}");
            }
        }
    }
    assert!(compared > 400, "{compared}");
    assert_eq!(skipped, BTreeSet::from(["Solrock"]), "already in hand");
    let silent: BTreeSet<String> = used.into_keys().filter(|word| !lower.contains(word)).collect();
    let listed: BTreeSet<String> = NO_DIFFERENCE.iter().map(|(word, _)| word.to_string()).collect();
    assert_eq!(silent, listed, "odds fall without: {lower:?}");
}

const ANOTHER_BOARD: &str = "`a_line_that_needs_the_word_is_lost_without_it`";
const FROM_DECK: &str = "`from_deck::without_its_description_the_energy_is_never_attached`";
const EVERY_WORD: &str = "no card here evolves early or from the deck; `every_word.rs` has the boards";
const DAMAGE: &str = "an attack's, after the goal is checked";
const KNOCK_OUT: &str = "moves nothing; named for the Knock Out it may bring";
const OPPONENTS: &str = "only the opponent's cards or Pokémon";

/// The words whose hiding lowers no odds on these small boards, and why, or where they do.
/// `every_part.rs` leaves out one part at a time, on more boards, and works out its reasons.
pub(super) const NO_DIFFERENCE: [(&str, &str); 43] = [
    ("EvolveEarly", EVERY_WORD),
    ("EvolveFromDeck", EVERY_WORD),
    ("if OpponentsActive", EVERY_WORD),
    ("Attach from Deck", FROM_DECK),
    ("if AttachedToActive", FROM_DECK),
    ("Damage", DAMAGE),
    ("Devolve", ANOTHER_BOARD),
    ("EvolveSkippingStage1", ANOTHER_BOARD),
    (
        "NoAbilities",
        "`an_ability_that_takes_away_the_one_in_the_way_helps`",
    ),
    ("NoSpecialConditions", ANOTHER_BOARD),
    (
        "AttackCost",
        "no goal here is an attack a card file makes cheaper",
    ),
    (
        "When",
        "it asks a condition; the step inside it is read on its own",
    ),
    ("FlipCoin", "a chance; the step inside it is read on its own"),
    (
        "SpecialCondition",
        "no card file gives the player's Active one that lets it retreat",
    ),
    ("NoAceSpec", "it only stops plays"),
    ("NoKnockOutItselfAbilities", "no Ability here is in the way"),
    ("HandToDeckBottom", OPPONENTS),
    ("OpponentDraws", OPPONENTS),
    ("Counters", KNOCK_OUT),
    ("MoveCounters", KNOCK_OUT),
    ("Hp", KNOCK_OUT),
    ("PrizeCards", KNOCK_OUT),
    ("AttackDamage", DAMAGE),
    ("DamageTaken", DAMAGE),
    ("Prevent", DAMAGE),
    ("Resistance", DAMAGE),
    ("Weakness", DAMAGE),
    ("SecondAttack", DAMAGE),
    ("SelfDamage", DAMAGE),
    ("Lasting", DAMAGE),
    ("Lockout", DAMAGE),
    ("Unclassified", "not known with nothing hidden"),
    ("BenchThis", "not known with nothing hidden"),
    ("if SupporterPlayed", "not known with nothing hidden"),
    ("if DrewCards", ANOTHER_BOARD),
    ("if Switched", "`plays::a_switch_wants_a_pokemon_it_can_bring_in`"),
    (
        "if ThisPokemonActive",
        "`plays::an_ability_of_the_active_wants_its_pokemon_active`",
    ),
    (
        "if KnockedOutLastTurn",
        "none was Knocked Out here, so the play is out as it is",
    ),
    ("if PrizesAtMost", OPPONENTS),
    (
        "if MorePrizes",
        "`sharing::all_to_one_takes_the_types_the_attack_costs`",
    ),
    ("if PutAnyInDeck", OPPONENTS),
    ("if ThisPokemonHasEnergy", KNOCK_OUT),
    ("if StadiumInPlay", DAMAGE),
];

/// A word's name in a card file's data, a continuous effect's by its kind.
pub(super) fn label(text: &str) -> String {
    if let Some(condition) = text.strip_prefix("if ") {
        return format!("if {}", label(condition));
    }
    // A word of its own (`Word::of`).
    if text.starts_with("Attach { from: AnotherPokemon") {
        return "Attach from AnotherPokemon".into();
    }
    if text.starts_with("Attach { from: Zone(Deck)") {
        return "Attach from Deck".into();
    }
    let inner = text
        .strip_prefix("Modifier(")
        .or(text.strip_prefix("Restriction("));
    let name = inner.unwrap_or(text).split([' ', '(', ')']).next().unwrap();
    name.to_string()
}

/// Riolu Active (Retreat Cost 2) with a Fighting Energy since last turn, Makuhita on the Bench,
/// Enriching Energy in hand: attached, its {C} pays the rest and Riolu retreats, certain. With
/// "draw" hidden its text isn't supported and is named, and the Energy still pays.
#[test]
fn the_rest_of_a_card_counts_when_its_text_is_left_out() {
    let deck = contents(&[
        (RIOLU, 1),
        (MAKUHITA, 1),
        (FIGHTING, 1),
        (POKE_PAD, 1),
        (ENRICHING_ENERGY, 1),
        (HARIYAMA, 15),
    ]);
    let hand = [
        RIOLU,
        MAKUHITA,
        FIGHTING,
        POKE_PAD,
        ENRICHING_ENERGY,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    let goal = in_play(MAKUHITA, Place::Active);
    let read = searched(&s, &goal, None);
    assert_eq!((read.odds, read.not_supported), (1.0, Vec::new()));
    let draw = Word::of(&crate::cards::dsl::draw(1));
    let hidden = searched(&s, &goal, Some(draw));
    assert_eq!(hidden.odds, 1.0);
    let named: Vec<_> = hidden
        .not_supported
        .iter()
        .map(|n| (n.card.as_str(), n.this_turn))
        .collect();
    assert_eq!(named, [(ENRICHING_ENERGY, true)]);
}

/// A part whose effect isn't known is named with nothing hidden: the Unclassified Item's text, and a step the
/// player may leave ("You may …. If you do, …"), in a Trainer, an Ability or an attack.
#[test]
fn a_part_not_known_is_named() {
    for (card, expected) in [
        (UNCLASSIFIED_ITEM, vec![true]),
        (MAY_DISCARD_ITEM, vec![true]),
        // Its Ability, then its attack.
        (MAY_DISCARD_POKEMON, vec![true, false]),
        // Wellspring Mask Ogerpon ex: Torrential Pump.
        ("PRE-27", vec![false]),
    ] {
        let s = small_board(card, false);
        let odds = searched(&s, &in_hand(SOLROCK, 1), None);
        let mut named: Vec<_> = odds
            .not_supported
            .iter()
            .map(|n| (n.card.as_str(), n.this_turn))
            .collect();
        named.sort_by_key(|(_, this_turn)| !this_turn);
        let expected: Vec<_> = expected.into_iter().map(|this_turn| (card, this_turn)).collect();
        assert_eq!(named, expected);
    }
}

/// Cards put on top of the deck aren't described yet (#319): the card that searches for them and the
/// Stadium that puts one there from the hand are left out and named for that, whatever the goal.
#[test]
fn a_card_put_on_top_of_the_deck_is_not_known_and_named() {
    for card in [CIPHERMANIACS_CODEBREAKING, ACADEMY_AT_NIGHT] {
        let s = small_board(card, false);
        for goal in [in_hand(SOLROCK, 1), in_play(MAKUHITA, Place::Active)] {
            let odds = searched(&s, &goal, None);
            let named: Vec<_> = odds
                .not_supported
                .iter()
                .map(|n| (n.card.as_str(), n.this_turn, n.what))
                .collect();
            let what = "cards put on top of the deck, in the order the player picks";
            assert_eq!(named, [(card, true, what)]);
        }
    }
}

/// Going second, your turn 1 with Mega Audino ex (Colorless) Active and these in your hand; the rest is
/// Hariyama.
fn mega_audino_active(hand: &[&'static str]) -> Session<'static> {
    const MEGA_AUDINO_EX: &str = "ASC-172";
    let mut opening = vec![MEGA_AUDINO_EX];
    opening.extend(hand);
    opening.resize(7, HARIYAMA);
    let mut list: Vec<(&str, u32)> = Vec::new();
    super::can_attack::add(&mut list, &opening);
    list.push((HARIYAMA, 53));
    your_turn_1_going_second(contents(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA)
}

/// Talonflame ex's file with this as what its Ability does, still used from the hand.
fn used_from_the_hand(does: impl Into<Script>) -> &'static CardDef {
    let mut def = cards::of(TALONFLAME_EX).unwrap().clone();
    let CardEffect::Pokemon(pokemon) = &mut def.effect else {
        unreachable!("a Pokémon")
    };
    pokemon.ability = Some(cards::dsl::once_per_turn(does).used_from_your_hand());
    Box::leak(Box::new(def))
}

/// The goal's odds by the forward search and by the line rules, with what each says it leaves out.
fn both_solvers(s: &Session, goal: &Goal) -> [(f64, Vec<String>); 2] {
    let odds = searched(s, goal, None);
    let named = odds.not_supported.iter().filter(|n| n.this_turn);
    let named = named.map(|n| format!("{}: {}", n.card, n.what)).collect();
    let GoalAnswer::Odds {
        odds: by_rules,
        not_considered,
        ..
    } = super::line_rules::answer(s, goal)
    else {
        panic!("already true");
    };
    [(odds.odds, named), (by_rules, not_considered)]
}

/// An Ability used from the hand isn't described yet (#320): it is left out and named by both solvers,
/// even where the engine shows it gets the goal, whether what it does is itself described (a draw) or not.
#[test]
fn an_ability_used_from_the_hand_is_not_known_and_named() {
    use crate::cards::dsl::{draw, put_this_pokemon_onto_your_bench};
    let s = mega_audino_active(&[TALONFLAME_EX]);
    let named = format!("{TALONFLAME_EX}: an Ability used from the hand");
    let left_out = [(0.0, vec![named]), (0.0, vec![TALONFLAME_EX.to_string()])];
    let bench = in_play(TALONFLAME_EX, Place::Bench);
    assert_eq!(plain(&s, &bench), Some(1.0));
    assert_eq!(both_solvers(&s, &bench), left_out);
    let more = in_hand(HARIYAMA, 6);
    let draws = used_from_the_hand(draw(1));
    cards::with_instead(draws, || {
        assert_eq!(plain(&s, &more), None, "6 in hand already");
        let more = in_hand(HARIYAMA, 7);
        assert_eq!(plain(&s, &more), Some(1.0));
        assert_eq!(both_solvers(&s, &more), left_out);
    });
    let benches = used_from_the_hand(put_this_pokemon_onto_your_bench());
    cards::with_instead(benches, || assert_eq!(both_solvers(&s, &bench), left_out));
}

/// "Put this Pokémon onto your Bench" by itself, in an Item's text: not known either, and named.
#[test]
fn a_pokemon_put_onto_the_bench_by_its_own_text_is_not_known_and_named() {
    let mut def = cards::of(UNCLASSIFIED_ITEM).unwrap().clone();
    def.effect = CardEffect::Item(cards::dsl::put_this_pokemon_onto_your_bench().into());
    cards::with_instead(Box::leak(Box::new(def)), || {
        let s = mega_audino_active(&[UNCLASSIFIED_ITEM, RIOLU]);
        let named = format!("{UNCLASSIFIED_ITEM}: a Pokémon put onto the Bench by its own Ability");
        let left_out = [(1.0, vec![named]), (1.0, vec![UNCLASSIFIED_ITEM.to_string()])];
        assert_eq!(both_solvers(&s, &in_play(RIOLU, Place::Bench)), left_out);
    });
}

/// Only the use from the hand is left out: the card still evolves a Pokémon as the game says.
#[test]
fn a_card_with_an_ability_used_from_the_hand_still_evolves() {
    use crate::cards::testing::with_discard_pile;
    let stack = ["DLR-86", "DLR-87"]; // Fletchling, Fletchinder
    let (mut s, _) = with_discard_pile(&[MAKUHITA], &[&stack], &[TALONFLAME_EX], &[]);
    next_turn(&mut s, MAKUHITA);
    let [(forward, _), (by_rules, _)] = both_solvers(&s, &in_play(TALONFLAME_EX, Place::Bench));
    assert_eq!((forward, by_rules), (1.0, 1.0));
}

/// Your turn 2 going second: `active` Active (under it, what it evolved from, if given) and Riolu
/// on the Bench since last turn, `hand` in hand, the rest Makuhita. `on_active` is put on it.
fn riolu_benched(first: &'static str, hand: &[&'static str], on_active: &[&str]) -> Session<'static> {
    let mut opening = vec![first, RIOLU];
    opening.extend(hand);
    opening.resize(7, MAKUHITA);
    let mut list: Vec<(&str, u32)> = Vec::new();
    super::can_attack::add(&mut list, &opening);
    list.push((HARIYAMA, 14));
    let mut s = your_turn_1_going_second(contents(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    with_on_active(&s, 0, on_active)
}

/// Riolu Active, certain, by one line that needs the word; with it hidden, never.
#[test]
fn a_line_that_needs_the_word_is_lost_without_it() {
    use crate::cards::dsl;
    let asleep = |s: Session<'static>| with_conditions(&s, active(&s), &[ConditionKind::Asleep]);
    let boards = [
        // Asleep Abra evolves into Alakazam, awake, and retreats for 1.
        (
            asleep(riolu_benched(ABRA, &[RARE_CANDY, ALAKAZAM, FIGHTING], &[])),
            Word::of(&dsl::evolve_skipping_stage_1()),
        ),
        // Asleep Hariyama (Retreat Cost 3) devolves to Makuhita (2), awake; 1 Energy is on it.
        (
            asleep(riolu_benched(
                MAKUHITA,
                &[HARIYAMA, DEVOLVE_ITEM, FIGHTING, FIGHTING],
                &[HARIYAMA, FIGHTING],
            )),
            Word::of(&dsl::devolve(dsl::pokemon())),
        ),
        // Abra's Retreat Cost is 1 more with the Tool.
        (
            riolu_benched(ABRA, &[HEAVY_TOOL, TOOL_SCRAPPER, FIGHTING], &[HEAVY_TOOL]),
            Word::of(&dsl::leaves_play(
                dsl::attached(
                    dsl::pokemon_tool(),
                    dsl::up_to(2),
                    dsl::every(dsl::any_pokemon_in_play()),
                ),
                Zone::Discard,
            )),
        ),
        // Festival Grounds wakes Abra once it has an Energy.
        (
            asleep(riolu_benched(ABRA, &[FESTIVAL_GROUNDS, FIGHTING], &[])),
            Word::of_continuous(&dsl::no_special_conditions()),
        ),
        // Run Away Draw shuffles the Active into the deck.
        (
            riolu_benched(DUNSPARCE, &[DUDUNSPARCE], &[DUDUNSPARCE]),
            Word::of(&dsl::leaves_play(dsl::whole(dsl::this_pokemon()), Zone::Deck)),
        ),
        (
            riolu_benched(DUNSPARCE, &[DUDUNSPARCE], &[DUDUNSPARCE]),
            Word::of_condition(&Condition::DrewCards),
        ),
    ];
    let goal = in_play(RIOLU, Place::Active);
    for (i, (s, word)) in boards.iter().enumerate() {
        assert_eq!(searched(s, &goal, None).odds, 1.0, "board {i}");
        assert_eq!(searched(s, &goal, Some(*word)).odds, 0.0, "board {i}, hidden");
    }
    // The game's own evolving does the same: asleep Abra into Kadabra.
    let s = asleep(riolu_benched(ABRA, &[KADABRA, FIGHTING], &[]));
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
}

// ---- readings the forward search didn't have ------------------------------------------------

/// The opponent's Active Genesect has a Tool: no ACE SPEC can be played. Riolu is Active,
/// Flutter Mane on the Bench, Switch and Precious Trolley (ACE SPEC) in hand. Flutter Mane in the
/// Active Spot takes Genesect's Ability away, so Precious Trolley puts Solrock into play:
/// certain, the prizes holding none.
#[test]
fn an_ability_that_takes_away_the_one_in_the_way_helps() {
    let deck = |list: &[(&str, u32)]| contents(list);
    let mut s = against(
        1,
        Side {
            deck: deck(&[
                (RIOLU, 1),
                (FLUTTER_MANE, 1),
                (SWITCH, 1),
                (PRECIOUS_TROLLEY, 1),
                (POKE_PAD, 1),
                (SOLROCK, 1),
                (HARIYAMA, 14),
            ]),
            hand: &[
                RIOLU,
                FLUTTER_MANE,
                SWITCH,
                PRECIOUS_TROLLEY,
                POKE_PAD,
                HARIYAMA,
                HARIYAMA,
            ],
            bench: 1,
            prizes: &[HARIYAMA; 6],
            draw: HARIYAMA,
        },
        Side {
            deck: deck(&[(GENESECT, 1), (GUARD_TOOL, 1), (HARIYAMA, 18)]),
            hand: &[
                GENESECT, GUARD_TOOL, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA,
            ],
            bench: 0,
            prizes: &[HARIYAMA; 6],
            draw: HARIYAMA,
        },
    );
    play_first(&mut s, POKE_PAD);
    let s = with_on_active(&s, 1, &[GUARD_TOOL]);
    assert_eq!(s.state().print_of(benched(&s, 0)), Some(FLUTTER_MANE));
    let odds = searched(&s, &in_play(SOLROCK, Place::InPlay), None);
    assert_eq!(odds.odds, 1.0);
    let word = Word::of_continuous(&crate::cards::dsl::no_abilities());
    let hidden = searched(&s, &in_play(SOLROCK, Place::InPlay), Some(word));
    assert_eq!(hidden.odds, 0.0);
}

/// The last Fighting Energy is known to be on the bottom of the deck, under 5 blank
/// Supporters. The Draw 2 Pokémon's Ability alone draws 2 of those. The Item Search Item finds no
/// Item, nothing it finds is wanted, and it shuffles: 2 of the 6, one of them the Energy, 1/3.
#[test]
fn a_shuffle_brings_a_card_known_to_be_on_the_bottom_within_a_draws_reach() {
    let deck = contents(&[
        (DRAW_2_POKEMON, 1),
        (ITEM_SEARCH_ITEM, 2),
        (FIGHTING, 1),
        (BLANK_SUPPORTER, 15),
    ]);
    let hand = [
        DRAW_2_POKEMON,
        ITEM_SEARCH_ITEM,
        ITEM_SEARCH_ITEM,
        FIGHTING,
        BLANK_SUPPORTER,
        BLANK_SUPPORTER,
        BLANK_SUPPORTER,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[BLANK_SUPPORTER; 6], BLANK_SUPPORTER);
    play_first(&mut s, ITEM_SEARCH_ITEM);
    let energy = crate::cards::testing::in_hand(&s, FIGHTING);
    let s = with_changes(
        &s,
        vec![ChangeKind::ToDeck {
            cards: energy,
            pos: DeckPos::Bottom,
        }],
    );
    let odds = searched(&s, &in_hand(FIGHTING, 1), None);
    assert!((odds.odds - 1.0 / 3.0).abs() < 1e-9, "{}", odds.odds);
}
