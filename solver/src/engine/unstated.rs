//! What the texts of the cards in a game ask of earlier turns that the record doesn't say
//! (`queries::knows_turn`): a set-up board states what is on the table and that nothing is used yet, and
//! no more. Such a question is never answered "no": what asks it is refused (`Reason::NotStated`), and
//! the page names it (`docs/adding-plays.md`, "Set-up boards"). An attack that may have been used, whose
//! effect would last into this turn, can't be refused, since no command asks it: it counts as not used,
//! and is named.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::Card;
use crate::cards::{self, CardEffect, Script};
use crate::game::queries::{knows_turn, stayed_active_since};
use crate::game::state::Pokemon;
use crate::game::{Player, Print};

use super::continuous::{HeldBy, NextTurn};
use super::{Condition, Effect, Lockout, Session};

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
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UnstatedFact {
    /// Whether any of the player's Pokémon were Knocked Out during their opponent's last turn. The part
    /// that asks isn't used.
    KnockedOutLastTurn,
    /// Whether the attack `part` was used on its player's last turn: its effect would last into this
    /// one. It counts as not used.
    AttackUsedLastTurn,
}

impl UnstatedFact {
    fn of(condition: &Condition) -> Option<UnstatedFact> {
        match condition {
            Condition::KnockedOutLastTurn => Some(UnstatedFact::KnockedOutLastTurn),
            _ => None,
        }
    }

    /// Whether the part of the card that asks it isn't used at all.
    pub(crate) fn leaves_the_part_out(self) -> bool {
        self == UnstatedFact::KnockedOutLastTurn
    }

    pub(crate) fn what(self) -> &'static str {
        match self {
            UnstatedFact::KnockedOutLastTurn => {
                "whether a Pokémon was Knocked Out last turn, which the board doesn't say"
            }
            UnstatedFact::AttackUsedLastTurn => "whether it was used last turn, which the board doesn't say",
        }
    }
}

/// Whether the record answers everything the script asks.
pub(super) fn is_stated(s: &Session, player: Player, script: &Script) -> bool {
    let mut asked = script.conditions_asked().into_iter();
    asked.all(|condition| condition.is_stated(&s.state, player))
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
        let decklist = self.record.start.players[me as usize].deck.contents.iter();
        let listed = decklist.flatten().map(|(print, _)| (me, print.as_str()));
        let mine = state.cards.values().filter(|c| c.owner == me);
        let mine = mine.filter_map(|c| Some((me, c.card.as_deref()?)));
        let in_play = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        let in_play = in_play.flat_map(|pk| pk.stack.last().into_iter().chain(&pk.attached));
        let in_play = in_play.chain(&state.stadium).filter_map(|id| {
            let info = state.cards.get(id)?;
            Some((info.owner, info.card.as_deref()?))
        });
        for (player, print) in listed.chain(mine).chain(in_play) {
            let Some(card) = self.cards.of_print(print) else {
                continue;
            };
            for (part, condition) in asked_by(card) {
                if !condition.is_stated(state, player)
                    && let Some(fact) = UnstatedFact::of(condition)
                {
                    add(Unstated {
                        card: card.id.clone(),
                        player,
                        part,
                        fact,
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

    /// The attacks of `player`'s Active whose effect would last into this turn, `me`'s, had it used them
    /// on its player's last turn, when the record doesn't hold that turn. An attack ends the turn, so the
    /// Pokémon that attacked is the Active since.
    fn attacks_that_may_last(&self, me: Player, player: Player) -> Vec<Unstated> {
        let state = &self.state;
        let own = player == me;
        let last = state.turn.checked_sub(if own { 2 } else { 1 });
        if last.is_none_or(|turn| turn == 0 || knows_turn(state, turn)) {
            return Vec::new();
        }
        // The Active since the record's start: a switch or an Evolution since ended the effect.
        let since_start = |pk: &&Pokemon| stayed_active_since(state, pk.stack[0], 0);
        let active = |p: Player| state.players[p as usize].active.as_ref().filter(since_start);
        let Some(attacker) = active(player) else {
            return Vec::new();
        };
        let defending = active(1 - player).is_some();
        let holds = |held_by: HeldBy| held_by == HeldBy::ThisPokemon || defending;
        let lasts = |script: &Script| {
            let lockout = script.steps.iter().any(|step| match step {
                Effect::Lockout(Lockout::ThisPokemonCantUse(_) | Lockout::ThisPokemonCantAttack) => own,
                Effect::Lockout(Lockout::DefendingCantAttack | Lockout::DefendingCantRetreat) => {
                    !own && defending
                }
                Effect::Lockout(Lockout::OpponentCantPlayItems) => !own,
                _ => false,
            });
            let during = if own { NextTurn::Yours } else { NextTurn::Opponents };
            lockout
                || (script.lasting().iter()).any(|lasting| lasting.during == during && holds(lasting.held_by))
        };
        let top = attacker.stack.last().into_iter();
        let sources = top.chain(&attacker.attached).filter_map(|&id| self.card(id));
        let mut out = Vec::new();
        for card in sources {
            for (position, attack) in card.attacks.iter().enumerate() {
                if cards::attack_script(card, position).is_some_and(|script| lasts(&script)) {
                    out.push(Unstated {
                        card: card.id.clone(),
                        player,
                        part: Some(attack.name.clone()),
                        fact: UnstatedFact::AttackUsedLastTurn,
                    });
                }
            }
        }
        out
    }
}

/// Every condition the card's file asks, with the Ability or attack that asks it.
pub(super) fn asked_by(card: &Card) -> Vec<(Option<String>, &'static Condition)> {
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
        out.extend(script.conditions_asked().into_iter().map(|c| (part.clone(), c)));
    }
    out.extend(
        def.continuous
            .iter()
            .filter_map(|e| Some((ability.clone(), e.when.as_ref()?))),
    );
    out
}
