//! `Effect::Damage`: an attack's damage to Pokémon its text says.

use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session};
use crate::game::{Id, Player};

use super::shared::amount::amount_now;
use super::shared::answer::cards_of;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::Damage`.
pub(super) struct Damage;

impl Handler for Damage {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let Effect::Damage { to, .. } = effect else {
            another(effect)
        };
        to.list(s, player).is_empty()
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::Damage { per, count, ref to } = effect else {
            another(effect)
        };
        let Some(n) = amount_now(s, player, per, count) else {
            return Err(EngineError::Unsupported(
                "damage to other Pokémon counted from coin flips",
            ));
        };
        let hit = s.listed(|| to.list(s, player));
        if hit.is_empty() || n == 0 {
            return Ok(None);
        }
        let Some(choose) = to.choose else {
            crate::engine::turn::attack_damages(s, player, n, &hit)?;
            return Ok(None);
        };
        let choose = choose.min(hit.len() as u32);
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options: hit.into_iter().map(Pick::Card).collect(),
            min: choose,
            max: choose,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let &Effect::Damage { per, count, .. } = effect else {
            another(effect)
        };
        let hit = cards_of(input);
        let n = amount_now(s, player, per, count).expect("no coin flip: checked before the choice");
        crate::engine::turn::attack_damages(s, player, n, &hit)
    }
}
