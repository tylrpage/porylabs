//! `Effect::EvolveFromDeck`: the player evolves one of their Pokémon with a card from their deck.

use crate::card_data::Card;
use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, Seen, Zone};
use crate::game::record::Contents;
use crate::game::{Id, Player, Print};

use super::shared::answer::one_card;
use super::shared::count::Count;
use super::shared::deck_search::{SearchDeck, new_cards};
use super::shared::running::in_attack;
use super::{Effect, Handler, NextStep, another};

/// The engine's side of `Effect::EvolveFromDeck`.
pub(super) struct EvolveFromDeck;

impl Handler for EvolveFromDeck {
    /// With no card there is that evolves from one of their Pokémon, it can't be played
    /// (TPCi Rules Team, 2018-07-26, of Wally).
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let Effect::EvolveFromDeck { filter } = effect else {
            another(effect)
        };
        let evolves = |c: &Card| filter.passes(c) && !evolves_from_yours(s, player, c).is_empty();
        s.state.players[player as usize].deck.size() == 0 || !s.cards.iter().any(evolves)
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        s.queue.push_front(SearchDeck::step(player, effect, Vec::new()));
        Ok(None)
    }

    fn choose_found(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        pool: &Contents,
        _left_out: &[Id],
    ) -> Result<Option<Pause>, EngineError> {
        let Effect::EvolveFromDeck { filter } = effect else {
            another(effect)
        };
        let onto = |print: &str| {
            s.cards
                .of_print(print)
                .filter(|c| filter.passes(c))
                .is_some_and(|c| !evolves_from_yours(s, player, c).is_empty())
        };
        let found: Vec<Pick> = s.listing(|| {
            pool.iter()
                .filter(|(print, _)| onto(print))
                .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.clone()), *n as usize))
                .collect()
        });
        if found.is_empty() || s.state.players[player as usize].deck.count == 0 {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::Search,
            options: found,
            // What it does with the card says its kind: one that evolves one of their Pokémon.
            min: Count::new(1, 1, false).fewest(Zone::Deck, false, in_attack(s), 1),
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn take_found(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        _left_out: &[Id],
        picks: Vec<Pick>,
    ) -> Result<(), EngineError> {
        if let Some(Pick::Print(print)) = picks.into_iter().next() {
            s.queue.push_front(Step::next(EvolveFound {
                player,
                effect: effect.clone(),
                print,
            }));
        }
        Ok(())
    }
}

/// Once the card is found: which of the player's Pokémon that it evolves from it goes onto (`effect` is
/// the `EvolveFromDeck`).
#[derive(Debug)]
struct EvolveFound {
    player: Player,
    effect: Effect,
    print: Print,
}

impl NextStep for EvolveFound {
    fn effect(&self) -> Option<&Effect> {
        Some(&self.effect)
    }

    /// Its card is named by its print.
    fn names(&self, _id: Id) -> bool {
        false
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &EvolveFound {
            player, ref print, ..
        } = self;
        let card = s.cards.of_print(print).expect("found by the card data");
        let onto = s.listed(|| evolves_from_yours(s, player, card));
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options: onto.into_iter().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let onto = one_card(input);
        s.note_read(onto);
        // From the deck straight onto the Pokémon: not played from the hand.
        let cards = new_cards(s, vec![Pick::Print(self.print.clone())]);
        s.change(ChangeKind::FromDeck {
            player: self.player,
            cards,
            to: at(Zone::Stack { on: onto }),
            seen: Some(Seen::All),
        })
    }
}

/// The player's Pokémon in play (by bottom card) that `card` evolves from, by the name on it:
/// all an `EvolveFromDeck` asks of them.
fn evolves_from_yours(s: &Session, player: Player, card: &Card) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| {
            let top = pk.stack.last().and_then(|&id| s.card(id));
            top.is_some_and(|top| card.evolves_from.as_ref() == Some(&top.name))
        })
        .map(|pk| pk.stack[0])
        .collect()
}
