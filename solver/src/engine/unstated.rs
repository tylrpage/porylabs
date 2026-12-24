//! What the texts of the cards in a game ask of this turn and earlier ones that the record doesn't say
//! (`queries::knows_turn`): a set-up board states what is on the table, and whether a Supporter was played and
//! a Pokémon Knocked Out last turn (`BoardFacts`), with or without saying which, and no more. Such a question is never answered "no": what asks it is refused (`Reason::NotStated`), and
//! the page names it (`docs/adding-plays.md`, "Set-up boards"). An attack that may have been used, whose
//! effect would last into this turn, can't be refused, since no command asks it: it counts as not used,
//! and is named.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::Card;
use crate::cards::{self, CardEffect, Script};
use crate::game::action::{Action, ActionKind, Change, ChangeKind, Note};
use crate::game::fold::apply_action;
use crate::game::queries::knows_turn;
use crate::game::state::{State, Step};
use crate::game::{Player, Print};

use super::continuous::{DURING_NEXT_TURN, lasting_held};
use super::lockout::{Locked, lockouts};
use super::{Condition, Session};

/// One thing a card's text asks that the record doesn't say.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Unstated {
    /// The card whose text it is, and whose card.
    pub card: Print,
    pub player: Player,
    /// The Ability's or attack's name; left out for a Trainer's or Energy's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<String>,
    pub fact: UnstatedFact,
    /// To which goals of this turn it could matter.
    #[serde(skip)]
    #[ts(skip)]
    pub(crate) matters: Matters,
}

/// Which goals of this turn an unstated fact could matter to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Matters {
    #[default]
    Now,
    /// Only one that asks whether a Pokémon can attack.
    ToAttacks,
    /// None: it is asked on the opponent's plays.
    Later,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UnstatedFact {
    /// Whether any of the player's Pokémon were Knocked Out during their opponent's last turn. The part
    /// that asks isn't used.
    KnockedOutLastTurn,
    /// Which of the player's Pokémon was Knocked Out then: one was. The part that asks isn't used.
    WhichKnockedOut,
    /// Which Supporter the player has played this turn: they played one. The part that asks isn't used.
    WhichSupporterPlayed,
    /// Whether the attack `part` was used on its player's last turn: its effect would last into this
    /// one. It counts as not used.
    AttackUsedLastTurn,
}

impl UnstatedFact {
    /// Whether the part of the card that asks it isn't used at all.
    pub(crate) fn leaves_the_part_out(self) -> bool {
        self != UnstatedFact::AttackUsedLastTurn
    }

    pub(crate) fn what(self) -> &'static str {
        match self {
            UnstatedFact::KnockedOutLastTurn => {
                "whether a Pokémon was Knocked Out last turn, which the board doesn't say"
            }
            UnstatedFact::WhichKnockedOut => {
                "which Pokémon was Knocked Out last turn, which the board doesn't say"
            }
            UnstatedFact::WhichSupporterPlayed => {
                "which Supporter was played this turn, which the board doesn't say"
            }
            UnstatedFact::AttackUsedLastTurn => "whether it was used last turn, which the board doesn't say",
        }
    }
}

/// Whether the record answers everything the script asks.
pub(super) fn is_stated(s: &Session, player: Player, script: &Script) -> bool {
    let mut asked = script.conditions_asked().into_iter();
    asked.all(|condition| condition.not_stated(&s.state, s.cards, player).is_none())
}

impl Session<'_> {
    /// What the texts of the turn player's cards (their decklist's and those in the game) and of the cards
    /// in play ask that the record doesn't say, each once.
    pub fn unstated(&self) -> Vec<Unstated> {
        let state = &self.state;
        let Some(me) = state.turn_player() else {
            return Vec::new();
        };
        let mut out: Vec<Unstated> = Vec::new();
        let mut add = |one: Unstated| {
            if !out.contains(&one) {
                out.push(one);
            }
        };
        for (player, card) in self.cards_with_texts(me) {
            for (part, condition, continuous) in asked_by(card) {
                if let Some(fact) = condition.not_stated(state, self.cards, player) {
                    let of_attack = card.attacks.iter().any(|a| part.as_ref() == Some(&a.name));
                    add(Unstated {
                        card: card.id.clone(),
                        player,
                        part,
                        fact,
                        matters: match (player == me, of_attack) {
                            (false, _) if !continuous => Matters::Later,
                            (_, true) => Matters::ToAttacks,
                            _ => Matters::Now,
                        },
                    });
                }
            }
        }
        for player in [me, 1 - me] {
            self.attacks_that_may_last(me, player)
                .into_iter()
                .for_each(&mut add);
        }
        out
    }

    /// `me`'s cards (their decklist's and those in the game) and the cards in play, with whose each is.
    fn cards_with_texts(&self, me: Player) -> impl Iterator<Item = (Player, &Card)> {
        let state = &self.state;
        let decklist = self.record.start.players[me as usize].deck.contents.iter();
        let listed = decklist.flatten().map(move |(print, _)| (me, print.as_str()));
        let mine = state.cards.values().filter(move |c| c.owner == me);
        let mine = mine.filter_map(move |c| Some((me, c.card.as_deref()?)));
        let in_play = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        let in_play = in_play.flat_map(|pk| pk.stack.last().into_iter().chain(&pk.attached));
        let in_play = in_play.chain(&state.stadium).filter_map(|id| {
            let info = state.cards.get(id)?;
            Some((info.owner, info.card.as_deref()?))
        });
        let all = listed.chain(mine).chain(in_play);
        all.filter_map(|(player, print)| Some((player, self.cards.of_print(print)?)))
    }

    /// Whether a text of `me`'s cards or of the cards in play asks which Supporter was played this turn, so
    /// that two of them played aren't the same.
    pub(crate) fn asks_which_supporter(&self, me: Player) -> bool {
        self.cards_with_texts(me).any(|(_, card)| {
            let mut asked = asked_by(card).into_iter();
            asked.any(|(_, c, _)| matches!(c, Condition::SupporterPlayed(filter) if !filter.is_any()))
        })
    }

    /// The attacks `player` may have used on their last turn, when the record doesn't hold it, that would
    /// change something in this turn, `me`'s. An attack ends the turn, so the Pokémon that attacked is the
    /// one Active as the record starts. What would still be in force is the engine's own answer (`lockouts`,
    /// `lasting_held`), asked of the same history with the attack in it.
    fn attacks_that_may_last(&self, me: Player, player: Player) -> Vec<Unstated> {
        let state = &self.state;
        let last = state.turn.checked_sub(if player == me { 2 } else { 1 });
        let Some(last) = last.filter(|&turn| turn > 0 && !knows_turn(state, turn)) else {
            return Vec::new();
        };
        let mut then = State::new_game(&self.record.start);
        let Some(first) = state.history.first() else {
            return Vec::new();
        };
        if apply_action(&mut then, first.node, &first.action).is_err() {
            return Vec::new();
        }
        let Some(attacker) = &then.players[player as usize].active else {
            return Vec::new();
        };
        let now = (lockouts(self, me), lasting_held(self).len());
        let top = attacker.stack.last().map(|&id| (id, None)).into_iter();
        let sources = top.chain(attacker.attached.iter().map(|&id| (id, Some(id))));
        let mut out = Vec::new();
        for (id, from) in sources {
            let Some(card) = then.print_of(id).and_then(|print| self.cards.of_print(print)) else {
                continue;
            };
            for (position, attack) in card.attacks.iter().enumerate() {
                let Some(script) = cards::attack_script(card, position) else {
                    continue;
                };
                let marks = (0..script.lasting().len()).map(|place| Change {
                    kind: ChangeKind::Choose {
                        what: DURING_NEXT_TURN.into(),
                        value: place.to_string(),
                    },
                    note: Note::default(),
                });
                let used = Step {
                    node: first.node,
                    turn: last,
                    action: Arc::new(Action {
                        kind: ActionKind::Attack {
                            player,
                            pokemon: attacker.stack[0],
                            attack: position as u8,
                            from,
                        },
                        changes: marks.collect(),
                        note: Note::default(),
                    }),
                };
                let mut had = self.clone();
                had.state.history.insert(1, used);
                let locked = lockouts(&had, me);
                let lasting = lasting_held(&had).len() > now.1;
                if locked == now.0 && !lasting {
                    continue;
                }
                let stops_attacks = |(_, locked): &(_, Locked)| *locked != Locked::Retreat;
                let only_attacks = !lasting && !locked.items && locked.pokemon.iter().all(stops_attacks);
                out.push(Unstated {
                    card: card.id.clone(),
                    player,
                    part: Some(attack.name.clone()),
                    fact: UnstatedFact::AttackUsedLastTurn,
                    matters: if only_attacks {
                        Matters::ToAttacks
                    } else {
                        Matters::Now
                    },
                });
            }
        }
        out
    }
}

/// Every condition the card's file asks, with the Ability or attack that asks it, and whether a continuous
/// effect does (then it is asked on both players' turns).
pub(super) fn asked_by(card: &Card) -> Vec<(Option<String>, &'static Condition, bool)> {
    let Some(def) = cards::of(&card.id) else {
        return Vec::new();
    };
    let ability = card.abilities.first().map(|a| a.name.clone());
    let mut scripts: Vec<(Option<String>, &'static Script)> = Vec::new();
    match &def.effect {
        CardEffect::Item(script) | CardEffect::Supporter(script) => scripts.push((None, script)),
        CardEffect::Pokemon(pokemon) => {
            scripts.extend(pokemon.ability.iter().map(|a| (ability.clone(), &a.script)));
            let attacks = pokemon.attacks.iter();
            scripts.extend(attacks.map(|(name, script)| (Some(name.to_string()), script)));
        }
        CardEffect::Energy(energy) => {
            scripts.extend(energy.on_attach.iter().map(|t| (None, &t.script)));
        }
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    scripts.extend(def.stadium_use.iter().map(|script| (None, script)));
    scripts.extend(def.when_damaged.iter().map(|t| (None, &t.script)));
    scripts.extend(def.when_benched.iter().map(|t| (None, &t.script)));
    let mut out = Vec::new();
    for (part, script) in scripts {
        out.extend(
            script
                .conditions_asked()
                .into_iter()
                .map(|c| (part.clone(), c, false)),
        );
    }
    out.extend(
        def.continuous
            .iter()
            .filter_map(|e| Some((ability.clone(), e.when.as_ref()?, true))),
    );
    out
}
