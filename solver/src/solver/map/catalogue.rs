//! The catalogue (ADR 0010, "The catalogue"): what each effect of a decklist's cards needs and
//! moves, read from the card files once per decklist by DSL word (`Effect::moves`), with the
//! actions of the game entered once as effects of the same shape. A card is never left out for
//! its kind: every Trainer's script, every Ability and every attach trigger is read, and an
//! effect whose word moves nothing the map reads yet has no entry. What a card in play does to
//! a cost is never read here: the engine gives the cost (`graph.rs`, "judged by the engine").
//! Attacks end the turn, so they are never a way this turn.

use crate::card_data::Cards;
use crate::cards::{self, CardEffect, Script};
use crate::engine::{Effect, Filter};
use crate::game::{Player, Print, State};
use crate::solver::facts::{ANY, Spot};

use super::graph::{At, Group, Piece};

/// An action of the game (rulebook), entered in the catalogue as an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// The turn's retreat: the Active to the Bench, a Benched Pokémon to the Active Spot,
    /// Energy attached to the Active to the discard pile for the Retreat Cost.
    Retreat,
    /// The turn's Energy attachment: an Energy card from the hand onto one of your Pokémon.
    Attach,
    /// A Basic Pokémon from the hand onto the Bench, while a Bench spot is free.
    Bench,
    /// An Evolution card from the hand onto the Pokémon in play it evolves from.
    Evolve,
    /// A Pokémon Tool from the hand onto one of your Pokémon.
    Tool,
    /// A Stadium from the hand into play, once a turn.
    Stadium,
}

/// Where an entry's effect comes from, which says how it is played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Action(Action),
    /// A Trainer's script, played from the hand.
    Trainer(Print),
    /// A Pokémon's Ability, used while it is in play; `triggered` when it fires on its own (on
    /// being benched, on evolving) rather than as a command.
    Ability {
        print: Print,
        triggered: bool,
    },
    /// An Energy's attach trigger, run when it is attached from the hand.
    AttachTrigger(Print),
    /// A Stadium's "Once during each player's turn, that player may …", used while it is the
    /// Stadium in play (either player's).
    Stadium(Print),
}

/// One thing an effect moves: the player's own cards passing `cards`, from one place to
/// another; with `onto`, each goes on top of a Pokémon at `to` that it evolves from (the card's
/// own "Evolves from", in the card data). `drawn`: whichever cards come off the deck (a draw),
/// not chosen. `this`: the card moved is the Pokémon whose Ability it is, of that print.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moved {
    pub(crate) cards: Filter,
    pub(crate) from: Spot,
    pub(crate) to: Spot,
    pub(crate) onto: bool,
    pub(crate) drawn: bool,
    pub(crate) this: Option<Print>,
}

impl Moved {
    /// Whether the move takes a card out of play: from a Pokémon in play, a card attached to
    /// one, or the Stadium, to the hand, the discard pile or the deck.
    pub(crate) fn takes_out_of_play(&self) -> bool {
        matches!(
            self.from,
            Spot::Active | Spot::Bench | Spot::OnActive | Spot::OnBench | Spot::Stadium
        ) && matches!(self.to, Spot::Hand | Spot::Discard | Spot::Deck)
    }

    fn new(cards: &Filter, from: Spot, to: Spot) -> Moved {
        Moved {
            cards: cards.clone(),
            from,
            to,
            onto: false,
            drawn: false,
            this: None,
        }
    }
}

/// One effect of the catalogue: what plays it, the pieces its own text needs whatever it
/// serves, and what it moves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) source: Source,
    /// The mode picked at each "Choose 1" on the way to the effect, outermost first (Kieran's
    /// switch is mode 0).
    pub(crate) modes: Vec<u32>,
    pub(crate) needs: Vec<Piece>,
    pub(crate) moves: Vec<Moved>,
}

/// A hole of a decklist's card (ADR 0009, "No silent dead ends"): a word of its card file that
/// `holes.rs` sorts as not read yet, named for the decklist (`holes::holes_of`), or a print not in the card data. Never a way; the answer names it as
/// not judged yet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Unread {
    pub(crate) print: Print,
    pub(crate) what: &'static str,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Catalogue {
    pub(crate) entries: Vec<Entry>,
    pub(crate) unread: Vec<Unread>,
}

impl Catalogue {
    /// The catalogue of a decklist (its prints, once each): the actions of the game first,
    /// then each card's effects in the list's order.
    /// `turn`: the state and player of the turn the map is for, when known.
    pub(crate) fn of(cards: &Cards, prints: &[Print], turn: Option<(&State, Player)>) -> Catalogue {
        let mut entries = actions();
        let mut unread = Vec::new();
        for print in prints {
            let mut not_read = |what| {
                unread.push(Unread {
                    print: print.clone(),
                    what,
                })
            };
            let Some(card) = cards.of_print(print) else {
                not_read("not in the card data");
                continue;
            };
            // An effect the engine doesn't run is never played by it, so never a way: the
            // card's support status says so to the player (ADR 0006), not the map. No card
            // file: a card whose effects come from its card data alone (vanilla, Basic
            // Energy), which moves nothing, or one not supported.
            let Some(def) = cards::of(&card.id) else {
                continue;
            };
            // A card the player can use none of this turn (`usable.rs`, "Blocked for the
            // turn": a condition fixed for the turn that doesn't hold, so the engine refuses it
            // at every position of the turn) is as one with no card file: never a way, no hole.
            if turn.is_some_and(|(state, player)| {
                super::super::usable::card_blocked_for_the_turn(&def.effect, state, cards, player)
            }) {
                continue;
            }
            for what in super::holes::holes_of(def) {
                not_read(what);
            }
            let mut out = Read {
                entries: &mut entries,
            };
            if let Some(script) = def.effect.script() {
                let mut needs = vec![Piece::InHand(Group::print(print))];
                // One Supporter a turn (rulebook): a limit of the game, read by the card's kind
                // as the engine's own check does.
                if card.is_supporter() {
                    needs.push(Piece::SupporterNotPlayed);
                }
                read(script, &Source::Trainer(print.clone()), &needs, &mut out);
            }
            if let CardEffect::Pokemon(pokemon) = &def.effect
                && let Some(ability) = pokemon.ability_in_play()
            {
                let source = Source::Ability {
                    print: print.clone(),
                    triggered: ability.trigger.is_some(),
                };
                // A once-a-turn Ability is limited per Pokémon (`once_per_turn`): one of the
                // print that hasn't used it.
                let mut needs = vec![if ability.once_per_turn {
                    Piece::AbilityUnused {
                        cards: Group::print(print),
                        at: At::InPlay,
                    }
                } else {
                    Piece::Pokemon {
                        cards: Group::print(print),
                        at: At::InPlay,
                    }
                }];
                // "You can't use more than 1 … Ability each turn": a limit on the player, by
                // the Ability's name (the DSL word `only_one_per_turn_named`).
                if let Some(part) = ability.one_per_turn_named {
                    needs.push(Piece::NamedAbilityNotUsed(part));
                }
                read(&ability.script, &source, &needs, &mut out);
            }
            if let Some(script) = &def.stadium_use {
                let needs = vec![Piece::InStadium(Group::print(print)), Piece::StadiumNotUsed];
                read(script, &Source::Stadium(print.clone()), &needs, &mut out);
            }
            if let Some(script) = cards::attach_script(card) {
                // Fired only by the turn's attachment from the hand (`docs/engine.md`, "Attach
                // trigger").
                let needs = vec![Piece::InHand(Group::print(print)), Piece::AttachmentNotUsed];
                read(script, &Source::AttachTrigger(print.clone()), &needs, &mut out);
            }
        }
        Catalogue { entries, unread }
    }
}

/// The actions of the game, each in the same shape as a card's effect (the rulebook; the
/// engine says whether each is allowed on the board, and what a cost comes to).
fn actions() -> Vec<Entry> {
    let energy = crate::cards::dsl::energy();
    let basic = crate::cards::dsl::basic_pokemon();
    let tool = crate::cards::dsl::pokemon_tool();
    let stadium = crate::cards::dsl::stadium_card();
    let evolution = crate::cards::dsl::evolution_pokemon();
    let entry = |action, needs, moves| Entry {
        source: Source::Action(action),
        modes: Vec::new(),
        needs,
        moves,
    };
    vec![
        entry(
            Action::Retreat,
            vec![Piece::RetreatNotUsed, Piece::RetreatCostPaid],
            vec![
                Moved::new(&ANY, Spot::Bench, Spot::Active),
                Moved::new(&ANY, Spot::Active, Spot::Bench),
                Moved::new(&ANY, Spot::OnActive, Spot::Discard),
            ],
        ),
        entry(
            Action::Attach,
            vec![Piece::AttachmentNotUsed],
            vec![
                Moved::new(&energy, Spot::Hand, Spot::OnActive),
                Moved::new(&energy, Spot::Hand, Spot::OnBench),
            ],
        ),
        entry(
            Action::Bench,
            vec![Piece::BenchSpotFree],
            vec![Moved::new(&basic, Spot::Hand, Spot::Bench)],
        ),
        entry(
            Action::Evolve,
            Vec::new(),
            [Spot::Active, Spot::Bench]
                .into_iter()
                .map(|to| Moved {
                    onto: true,
                    ..Moved::new(&evolution, Spot::Hand, to)
                })
                .collect(),
        ),
        entry(
            Action::Tool,
            Vec::new(),
            vec![
                Moved::new(&tool, Spot::Hand, Spot::OnActive),
                Moved::new(&tool, Spot::Hand, Spot::OnBench),
            ],
        ),
        entry(
            Action::Stadium,
            vec![Piece::StadiumNotPlayed],
            vec![Moved::new(&stadium, Spot::Hand, Spot::Stadium)],
        ),
    ]
}

/// Where `read` puts what it finds of one card.
struct Read<'a> {
    entries: &'a mut Vec<Entry>,
}

/// An entry for each effect of the script (costs, then steps, and each mode's steps) that
/// moves something the map reads (what it doesn't read yet is in `holes.rs`).
fn read(script: &Script, source: &Source, needs: &[Piece], out: &mut Read) {
    for effect in script.costs.iter().chain(&script.steps) {
        walk(effect, source, needs, &mut Vec::new(), out);
    }
}

/// The effect, and inside a "Choose 1" each mode's steps with the mode noted, and the effects
/// a `When` or a coin flip runs: their condition or their chance is not a need the map holds
/// (the engine decides it when the play is proposed).
///
/// A move of the Pokémon using the Ability ("this Pokémon") needs it at the place the move
/// takes it from; one out of play from the Active Spot also moves a Benched Pokémon to the
/// Active Spot, the rulebook's promotion when the Active leaves play.
fn walk(effect: &Effect, source: &Source, needs: &[Piece], modes: &mut Vec<u32>, out: &mut Read) {
    match effect {
        // Not read yet (`holes.rs`).
        Effect::Modes { may: Some(_), .. } => return,
        Effect::Modes {
            modes: all,
            may: None,
        } => {
            for (i, steps) in all.iter().enumerate() {
                modes.push(i as u32);
                for step in steps {
                    walk(step, source, needs, modes, out);
                }
                modes.pop();
            }
            return;
        }
        Effect::When { then, .. } => return walk(then, source, needs, modes, out),
        Effect::FlipCoin { heads } => {
            if let Some(heads) = heads {
                walk(heads, source, needs, modes, out);
            }
            return;
        }
        _ => {}
    }
    // A switch of an Active of a kind ("their Active Water Pokémon") needs one in the Active
    // Spot, by its own text.
    let mut own = needs.to_vec();
    if let Effect::SwitchActive { active, .. } = effect
        && !active.is_any()
    {
        own.push(Piece::Pokemon {
            cards: Group::of(&Default::default()).and(active),
            at: At::Active,
        });
    }
    let needs = &own[..];
    let facts = effect.moves();
    let mut moves = Vec::new();
    for m in facts.iter().filter(|m| !m.this) {
        moves.push(Moved {
            drawn: m.drawn,
            ..Moved::new(m.cards, m.from, m.to)
        });
    }
    // An effect that moves none of the player's cards the map reads: the holes list says
    // whether it moves any it doesn't read yet.
    if !moves.is_empty() {
        out.entries.push(Entry {
            source: source.clone(),
            modes: modes.clone(),
            needs: needs.to_vec(),
            moves,
        });
    }
    let Source::Ability { print, .. } = source else {
        return;
    };
    for m in facts.iter().filter(|m| m.this) {
        // `Effect::moves` lists the Pokémon using the Ability only from in play.
        let at = match m.from {
            Spot::Active => At::Active,
            Spot::Bench => At::Bench,
            Spot::Hand | Spot::Discard | Spot::Deck | Spot::OnActive | Spot::OnBench | Spot::Stadium => {
                continue;
            }
        };
        let this = Piece::Pokemon {
            cards: Group::print(print),
            at,
        };
        let mut moves = vec![Moved {
            this: Some(print.clone()),
            ..Moved::new(m.cards, m.from, m.to)
        }];
        let out_of_play = !matches!(m.to, Spot::Active | Spot::Bench);
        if m.from == Spot::Active && out_of_play {
            moves.push(Moved::new(&ANY, Spot::Bench, Spot::Active));
        }
        // "In play" narrowed to the place.
        let needs = needs
            .iter()
            .map(|n| match n {
                Piece::Pokemon {
                    cards,
                    at: At::InPlay,
                } if *cards == Group::print(print) => this.clone(),
                Piece::AbilityUnused {
                    cards,
                    at: At::InPlay,
                } if *cards == Group::print(print) => Piece::AbilityUnused {
                    cards: cards.clone(),
                    at,
                },
                other => other.clone(),
            })
            .collect();
        out.entries.push(Entry {
            source: source.clone(),
            modes: modes.clone(),
            needs,
            moves,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::cards;

    const SWITCH: &str = "MEG-130";
    const KIERAN: &str = "PRE-113";

    fn bench_to_active(entry: &Entry) -> bool {
        entry
            .moves
            .iter()
            .any(|m| m.from == Spot::Bench && m.to == Spot::Active && m.cards.is_any())
    }

    #[test]
    fn switch_kierans_switch_mode_and_the_retreat_are_entries_of_one_shape() {
        let catalogue = Catalogue::of(cards(), &[SWITCH.into(), KIERAN.into()], None);
        let sources: Vec<(&Source, &[u32])> = catalogue
            .entries
            .iter()
            .map(|e| (&e.source, e.modes.as_slice()))
            .collect();
        // Kieran's damage mode moves nothing: no entry.
        assert_eq!(
            sources,
            [
                (&Source::Action(Action::Retreat), &[][..]),
                (&Source::Action(Action::Attach), &[][..]),
                (&Source::Action(Action::Bench), &[][..]),
                (&Source::Action(Action::Evolve), &[][..]),
                (&Source::Action(Action::Tool), &[][..]),
                (&Source::Action(Action::Stadium), &[][..]),
                (&Source::Trainer(SWITCH.into()), &[][..]),
                (&Source::Trainer(KIERAN.into()), &[0][..]),
            ]
        );
        // Each moves a Benched Pokémon to the Active Spot and the Active to the Bench; the
        // retreat also Energy from the Active to the discard pile.
        let switches = catalogue
            .entries
            .iter()
            .filter(|e| !matches!(e.source, Source::Action(a) if a != Action::Retreat));
        for entry in switches {
            assert!(bench_to_active(entry), "{entry:?}");
            assert!(
                entry
                    .moves
                    .iter()
                    .any(|m| m.from == Spot::Active && m.to == Spot::Bench)
            );
        }
        assert_eq!(
            catalogue.entries[0].needs,
            [Piece::RetreatNotUsed, Piece::RetreatCostPaid]
        );
        assert_eq!(catalogue.entries[6].needs, [Piece::InHand(Group::print(SWITCH))]);
    }
}
