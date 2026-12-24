//! Playing on from a position of a record with the engine (`docs/adding-plays.md`, "Playing"): what the
//! player whose turn it is may play there, and a play's own actions once every question it asks is answered.
//! The rules are the engine's as anywhere; only the questions the page can ask, and what makes one play of
//! several actions, are decided here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::Cards;
use crate::game::action::{ActionKind, ChangeKind, ConditionKind};
use crate::game::queries::{has_seen_deck, prizes_seen_go_in};
use crate::game::record::{Contents, Node};
use crate::game::state::Phase;
use crate::game::{Id, Player, Print, Record, State, Viewer, fold};

use super::{Chance, ChanceKind, Choice, ChoiceKind, Command, Outcome, Pause, Pick, Reason, Session, Step};

/// One thing said to the engine: a command, or the answer to what it asked.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
#[ts(export)]
pub enum PlayMove {
    Command(Command),
    Picks(Vec<Pick>),
    Outcome(Outcome),
}

/// Where a play stands after the moves so far.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Played {
    /// How far the turn was at the position itself.
    pub stage: TurnStage,
    pub waits: PlayWaits,
    /// The play's actions, once it is over: they go after the record's last node, the first of them with
    /// `startsPlay`. Left out while there is something to answer, or nothing was played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub nodes: Option<Vec<Node>>,
}

/// How far a turn is at a position.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TurnStage {
    /// The player may still act.
    Open,
    /// They attacked: what comes of it and the end of the turn are left.
    Attacked,
    /// The turn has ended: Pokémon Checkup and the next player's draw are left.
    Over,
}

/// What a play waits for.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "for",
    content = "value"
)]
#[ts(export)]
pub enum PlayWaits {
    /// A play of the player whose turn it is. `pokemon`: their Active, by its bottom card.
    Turn {
        player: Player,
        pokemon: Id,
        attacks: Vec<PlayAttack>,
    },
    /// Between `min` and `max` of the options; one of `only`'s sets when it isn't empty.
    Pick {
        player: Player,
        kind: ChoiceKind,
        options: Vec<PlayOption>,
        min: u32,
        max: u32,
        only: Vec<Vec<Id>>,
        /// Options that stand for others just like them: the option and those others.
        alike: Vec<(Id, Vec<Id>)>,
    },
    /// Whether the player does what their card says they may. `yes`: the picks that say so; none say no.
    YesNo {
        player: Player,
        kind: ChoiceKind,
        yes: Vec<Pick>,
    },
    Flip {
        why: FlipWhy,
        /// The Pokémon it is for, by its bottom card, when it is for a Special Condition.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        pokemon: Option<Id>,
    },
    /// Which cards the player got: `count` of the pool.
    Cards {
        player: Player,
        count: u32,
        from: CardsFrom,
        pool: Contents,
    },
    /// The game is over.
    Ended,
    /// A question the page can't ask yet.
    CantAsk,
    /// Something asks about a card nobody has named.
    NotNamed,
    /// The engine can't play it.
    Stuck { why: String },
    /// Nothing can be played at this position.
    NotHere { why: NotHere },
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayAttack {
    /// Its place on the Pokémon's top card.
    pub attack: u8,
    pub name: String,
    /// Why it can't be used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub refused: Option<Reason>,
}

/// A card to pick; a Pokémon in play by its bottom card, with its top card's print.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayOption {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<Print>,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FlipWhy {
    Confused,
    Asleep,
    Burned,
    /// What a card's text says to flip for.
    Text,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CardsFrom {
    Deck,
    Prizes,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "player")]
#[ts(export)]
pub enum NotHere {
    /// The first turn hasn't started.
    SettingUp,
    /// The game is over.
    Over,
    /// This player has no Pokémon in play.
    NoPokemon(Player),
}

/// The moves played in order from `node` of the record (`None`: its start).
pub fn play_on(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    moves: &[PlayMove],
) -> Result<Played, String> {
    let before = fold(record, node).map_err(|e| e.to_string())?;
    if let Some(why) = not_here(&before) {
        return Ok(Played {
            stage: TurnStage::Open,
            waits: PlayWaits::NotHere { why },
            nodes: None,
        });
    }
    let forgotten = unseen_prizes(record, &before);
    let mut s = Session::forgetting(cards, record.clone(), node, forgotten).map_err(|e| e.to_string())?;
    let stage = stage(&before, &s);
    let mut not_named = s.take_asked_unnamed();
    let mut played = stage != TurnStage::Open;
    for m in moves {
        let said = match m {
            PlayMove::Command(command) => {
                played = true;
                s.submit(command.clone())
            }
            PlayMove::Picks(picks) => s.answer(picks),
            PlayMove::Outcome(outcome) => s.call(outcome.clone()),
        };
        said.map_err(|reason| format!("the engine refused {m:?}: {reason:?}"))?;
        not_named |= s.take_asked_unnamed();
    }
    let waits = if not_named { PlayWaits::NotNamed } else { waits(&s) };
    let over = matches!(waits, PlayWaits::Turn { .. } | PlayWaits::Ended);
    let mut nodes = s.record().nodes[record.nodes.len()..].to_vec();
    let nodes = nodes
        .first_mut()
        .map(|n| n.starts_play = true)
        .is_some()
        .then_some(nodes);
    Ok(Played {
        stage,
        waits,
        nodes: nodes.filter(|_| played && over),
    })
}

fn not_here(state: &State) -> Option<NotHere> {
    match state.phase {
        Phase::Ended => return Some(NotHere::Over),
        Phase::Setup => return Some(NotHere::SettingUp),
        Phase::Play => {}
    }
    // The rules would end the game; a board still being set up only isn't ready.
    [0, 1]
        .into_iter()
        .find(|&p| state.players[p].active.is_none() && state.players[p].bench.is_empty())
        .map(|p| NotHere::NoPokemon(p as Player))
}

/// The Prize cards the record names that its player hadn't seen: a Live log names a prize only once it is
/// taken, later than this position. From here on the game may go another way, and nobody can say it by them.
fn unseen_prizes(record: &Record, state: &State) -> Vec<Id> {
    let Viewer::Player(player) = record.viewpoint else {
        return Vec::new();
    };
    if has_seen_deck(state, player, state.turn) {
        return Vec::new();
    }
    let seen = prizes_seen_go_in(state, player);
    state.players[player as usize]
        .prizes
        .iter()
        .copied()
        .filter(|id| state.print_of(*id).is_some() && !seen.contains(id))
        .collect()
}

fn stage(before: &State, s: &Session) -> TurnStage {
    let mut this_turn = before
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == before.turn)
        .map(|step| &step.action.kind);
    if this_turn.clone().any(|k| matches!(k, ActionKind::EndTurn { .. })) {
        return TurnStage::Over;
    }
    // A Pokémon that may attack twice leaves the turn open.
    let goes_on = matches!(s.pause(), Pause::Commands(_)) && s.state().turn == before.turn;
    let attacked = this_turn
        .any(|k| matches!(k, ActionKind::Attack { player, .. } if before.turn_player() == Some(*player)));
    if attacked && !goes_on {
        TurnStage::Attacked
    } else {
        TurnStage::Open
    }
}

fn waits(s: &Session) -> PlayWaits {
    match s.pause() {
        Pause::Commands(player) => turn(s, *player),
        Pause::Choice(choice) => pick(s, choice),
        Pause::Chance(chance) => luck(s, chance),
        Pause::Ended => PlayWaits::Ended,
        Pause::Stopped(e) => PlayWaits::Stuck {
            why: format!("{e:?}"),
        },
    }
}

fn turn(s: &Session, player: Player) -> PlayWaits {
    let active = s.state().players[player as usize].active.as_ref();
    let active = active.expect("the rules fill the Active Spot before a turn's plays");
    let printed = active
        .stack
        .last()
        .and_then(|&top| s.card(top))
        .map(|card| &card.attacks);
    let attacks = printed
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, attack)| PlayAttack {
            attack: i as u8,
            name: attack.name.clone(),
            refused: s.check_command(&Command::Attack { attack: i as u8 }).err(),
        })
        .collect();
    PlayWaits::Turn {
        player,
        pokemon: active.stack[0],
        attacks,
    }
}

fn pick(s: &Session, choice: &Choice) -> PlayWaits {
    let player = choice.player;
    if let ([yes], 0, ChoiceKind::May | ChoiceKind::Mode) = (&choice.options[..], choice.min, choice.kind) {
        return PlayWaits::YesNo {
            player,
            kind: choice.kind,
            yes: vec![yes.clone()],
        };
    }
    let ids = |picks: &[Pick]| -> Option<Vec<Id>> {
        picks
            .iter()
            .map(|pick| match pick {
                Pick::Card(id) => Some(*id),
                _ => None,
            })
            .collect()
    };
    let only: Option<Vec<_>> = choice.only.iter().map(|set| ids(set)).collect();
    let (Some(options), Some(only)) = (ids(&choice.options), only) else {
        return PlayWaits::CantAsk;
    };
    let players = &s.state().players;
    let top = |id: Id| {
        let mut in_play = players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        let shown = match choice.kind {
            // The cards of one Pokémon's stack.
            ChoiceKind::Devolve => id,
            _ => in_play
                .find(|pk| pk.stack[0] == id)
                .map_or(id, |pk| *pk.stack.last().expect("a stack")),
        };
        s.state().print_of(shown).map(Print::from)
    };
    PlayWaits::Pick {
        player,
        kind: choice.kind,
        options: options
            .into_iter()
            .map(|id| PlayOption { id, card: top(id) })
            .collect(),
        min: choice.min,
        max: choice.max,
        only,
        alike: choice.alike.clone(),
    }
}

fn luck(s: &Session, chance: &Chance) -> PlayWaits {
    let cards = |player, count, from| PlayWaits::Cards {
        player,
        count,
        from,
        pool: chance.pool.clone(),
    };
    match chance.kind {
        ChanceKind::CoinFlip => {
            let (why, pokemon) = match &s.waiting {
                Some(Step::ConfusionFlip { player, .. }) => {
                    let active = s.state().players[*player as usize].active.as_ref();
                    (FlipWhy::Confused, active.map(|pk| pk.stack[0]))
                }
                Some(Step::CheckupFlip { pokemon, condition }) => {
                    let why = if *condition == ConditionKind::Burned {
                        FlipWhy::Burned
                    } else {
                        FlipWhy::Asleep
                    };
                    (why, Some(*pokemon))
                }
                _ => (FlipWhy::Text, None),
            };
            PlayWaits::Flip { why, pokemon }
        }
        ChanceKind::Cards { player, count } => cards(player, count, CardsFrom::Deck),
        ChanceKind::TakePrizes { player, count } => cards(player, count, CardsFrom::Prizes),
        ChanceKind::Prizes { .. } => PlayWaits::CantAsk,
    }
}

impl<'c> Session<'c> {
    /// As `at`, where the record doesn't know these cards any more: the first action after says so
    /// (`ChangeKind::Conceal`).
    fn forgetting(
        cards: &'c Cards,
        record: Record,
        node: Option<usize>,
        forgotten: Vec<Id>,
    ) -> Result<Session<'c>, crate::game::RecordError> {
        let mut s = Session::before_running(cards, record, node, None, 1)?;
        if !forgotten.is_empty() {
            for id in &forgotten {
                s.state.cards.get_mut(id).expect("a card in the prizes").card = None;
            }
            s.said_first = Some(ChangeKind::Conceal { cards: forgotten });
        }
        s.run();
        Ok(s)
    }
}
