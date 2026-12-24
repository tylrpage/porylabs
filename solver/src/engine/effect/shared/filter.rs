//! What a card must be.

use crate::card_data::{Card, Kind, has_in_name};
use crate::cards;
use crate::engine::Session;
use crate::game::Id;

/// What a card must be: every property holds, or the `or` filter passes ("a Pokémon or a
/// Basic Energy card").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub all: Vec<Property>,
    pub or: Option<Box<Filter>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    Pokemon,
    /// A Pokémon card's stage (with `Pokemon`: a Basic Pokémon, a Stage 1 Pokémon, …).
    Stage(Stage),
    /// An Evolution Pokémon card: Stage 1 or Stage 2.
    Evolution,
    /// An Energy card, Basic or Special.
    Energy,
    /// Printed HP at most this.
    HpAtMost(u32),
    /// No Rule Box (Pokémon ex, Mega Evolution Pokémon ex).
    NoRuleBox,
    /// No Ability printed on it.
    NoAbilities,
    /// A Trainer card of any kind: an Item, a Pokémon Tool, a Supporter or a Stadium.
    Trainer,
    /// A Supporter card.
    Supporter,
    /// An Item card.
    Item,
    /// A Pokémon Tool card.
    Tool,
    /// A Stadium card.
    Stadium,
    /// A Basic Energy card.
    BasicEnergy,
    /// A Special Energy card.
    SpecialEnergy,
    /// Of this type: a Pokémon of it, or an Energy that provides it ("Basic Fighting
    /// Energy", "Basic Fighting Pokémon").
    OfType(Type),
    /// A Tera Pokémon.
    Tera,
    /// An Ancient Pokémon.
    Ancient,
    /// A Future Pokémon.
    Future,
    /// A Pokémon ex (Mega Evolution Pokémon ex too).
    Ex,
    /// A Mega Evolution Pokémon ex, of any stage.
    MegaEvolutionEx,
    /// These words in its name, whole words anywhere in it: "has "Team Rocket" in its name", and
    /// a trainer's Pokémon ("Lillie's Pokémon", with `Pokemon`).
    InName(&'static str),
    /// A card with this name.
    Named(&'static str),
    /// Not a card with this name ("except any Pecharunt ex").
    NotNamed(&'static str),
    /// Not of this type ("non-Darkness"): not a Pokémon of it, nor an Energy that provides it.
    NotOfType(Type),
}

/// A Pokémon card's stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Basic,
    Stage1,
    Stage2,
}

impl Stage {
    /// As `cards.json` names it.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Basic => "Basic",
            Stage::Stage1 => "Stage 1",
            Stage::Stage2 => "Stage 2",
        }
    }
}

/// A Pokémon or Energy type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Grass,
    Fire,
    Water,
    Lightning,
    Psychic,
    Fighting,
    Darkness,
    Metal,
    Dragon,
    Colorless,
}

impl AsRef<str> for Type {
    fn as_ref(&self) -> &str {
        self.name()
    }
}

impl Type {
    /// As `cards.json` names it.
    pub fn name(self) -> &'static str {
        match self {
            Type::Grass => "Grass",
            Type::Fire => "Fire",
            Type::Water => "Water",
            Type::Lightning => "Lightning",
            Type::Psychic => "Psychic",
            Type::Fighting => "Fighting",
            Type::Darkness => "Darkness",
            Type::Metal => "Metal",
            Type::Dragon => "Dragon",
            Type::Colorless => "Colorless",
        }
    }
}

impl Filter {
    /// Every card passes ("discard 2 other cards").
    pub fn any() -> Filter {
        Filter {
            all: Vec::new(),
            or: None,
        }
    }

    pub fn is_any(&self) -> bool {
        self.all.is_empty() && self.or.is_none()
    }

    /// Whether every card that is `known` passes, whatever else it is: the filter asks no more.
    pub fn asks_only(&self, known: Property) -> bool {
        self.or.is_none() && self.all.iter().all(|p| *p == known)
    }

    pub fn passes(&self, card: &Card) -> bool {
        self.passes_as(card, &|t| of_type(card, t))
    }

    /// Whether the card passes while attached to a Pokémon whose top card is `holder`: an Energy is
    /// of every type it provides there (compendium 1776, 2022-10-13,
    /// https://compendium.pokegym.net/ruling/1776/).
    pub fn passes_attached(&self, card: &Card, holder: &Card) -> bool {
        let provided = cards::energy_provided(card, holder);
        self.passes_as(card, &|t| provided.iter().any(|u| u.counts_for(t.name())))
    }

    /// Whether whether it passes may depend on the card's type.
    pub fn reads_type(&self) -> bool {
        self.asks_type() || self.or.as_ref().is_some_and(|f| f.reads_type())
    }

    /// Whether what stands before the "or" asks a type.
    pub fn asks_type(&self) -> bool {
        let asks = |p: &Property| matches!(p, Property::OfType(_) | Property::NotOfType(_));
        self.all.iter().any(asks)
    }

    pub(in crate::engine) fn passes_as(&self, card: &Card, is_of: &dyn Fn(Type) -> bool) -> bool {
        self.all.iter().all(|p| match p {
            Property::Pokemon => card.kind == Kind::Pokemon,
            Property::Stage(stage) => card.stage.as_deref() == Some(stage.name()),
            Property::Evolution => {
                matches!(card.stage.as_deref(), Some(s) if s == Stage::Stage1.name() || s == Stage::Stage2.name())
            }
            Property::Energy => card.kind == Kind::Energy,
            Property::HpAtMost(hp) => card.hp.is_some_and(|h| h <= *hp),
            Property::NoRuleBox => card.rule_box().is_none(),
            Property::NoAbilities => card.abilities.is_empty(),
            Property::Trainer => card.kind == Kind::Trainer,
            Property::Supporter => card.is_supporter(),
            Property::Item => card.kind == Kind::Trainer && card.trainer.as_deref() == Some("Item"),
            Property::Tool => card.is_tool(),
            Property::Stadium => card.is_stadium(),
            Property::BasicEnergy => card.kind == Kind::Energy && card.basic,
            Property::SpecialEnergy => card.kind == Kind::Energy && !card.basic,
            Property::OfType(t) => is_of(*t),
            Property::Tera => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Tera"),
            Property::Ancient => {
                card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Ancient")
            }
            Property::Future => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Future"),
            Property::Ex => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "ex"),
            Property::MegaEvolutionEx => {
                let tagged = |tag| card.tags.iter().any(|t| t == tag);
                card.kind == Kind::Pokemon && tagged("MEGA") && tagged("ex")
            }
            Property::InName(words) => has_in_name(&card.name, words),
            Property::Named(name) => card.name == *name,
            Property::NotNamed(name) => card.name != *name,
            Property::NotOfType(t) => !is_of(*t),
        }) || self.or.as_ref().is_some_and(|f| f.passes_as(card, is_of))
    }
}

/// A Pokémon of the type, or an Energy that provides it.
pub(in crate::engine) fn of_type(card: &Card, t: Type) -> bool {
    match card.kind {
        Kind::Pokemon => card.types.iter().any(|name| name == t.name()),
        Kind::Energy => card.provides.as_deref() == Some(t.name()),
        _ => false,
    }
}

/// Whether the card passes `filter`. A filter every card passes ("2 other cards") looks at no
/// print, so it reads nothing (`Session::reads`); the card must still be known, but on a
/// table built from a log (`Session::on_table`) an unknown card could be any card.
pub(in crate::engine) fn passes(s: &Session, id: Id, filter: &Filter) -> bool {
    if s.hidden_may_be_any() && s.state.print_of(id).is_none() {
        return true;
    }
    if s.state.print_of(id).is_none() {
        s.asked_unnamed.set(true);
        return false;
    }
    if filter.is_any() {
        return s.state.print_of(id).is_some();
    }
    s.card(id).is_some_and(|c| filter.passes(c))
}

#[cfg(test)]
mod tests {
    use crate::cards::dsl::*;
    use crate::cards::testing::cards;

    pub(in crate::engine) fn passes(filter: Filter, print: &str) -> bool {
        filter.passes(cards().of_print(print).unwrap())
    }

    const MAKUHITA: &str = "MEG-72"; // Basic
    const HARIYAMA: &str = "MEG-73"; // Stage 1
    const ALAKAZAM: &str = "MEG-56"; // Stage 2
    const FIGHTING: &str = "MEE-14"; // Basic Energy
    const MIST: &str = "TEF-161"; // Special Energy
    const RARE_CANDY: &str = "MEG-125";

    #[test]
    pub(in crate::engine) fn a_stage_passes_only_pokemon_of_that_stage() {
        assert!(passes(pokemon().of_stage(Stage1), HARIYAMA));
        assert!(!passes(pokemon().of_stage(Stage1), MAKUHITA));
        assert!(!passes(pokemon().of_stage(Stage1), ALAKAZAM));
        assert!(passes(pokemon().of_stage(Stage2), ALAKAZAM));
        assert!(!passes(pokemon().of_stage(Stage2), HARIYAMA));
        assert!(passes(basic_pokemon(), MAKUHITA));
        assert!(!passes(basic_pokemon(), HARIYAMA));
    }

    #[test]
    pub(in crate::engine) fn an_evolution_pokemon_is_stage_1_or_stage_2() {
        assert!(passes(evolution_pokemon(), HARIYAMA));
        assert!(passes(evolution_pokemon(), ALAKAZAM));
        assert!(!passes(evolution_pokemon(), MAKUHITA));
        assert!(!passes(evolution_pokemon(), RARE_CANDY));
    }

    #[test]
    pub(in crate::engine) fn an_energy_card_is_basic_or_special() {
        assert!(passes(energy(), FIGHTING));
        assert!(passes(energy(), MIST));
        assert!(!passes(energy(), MAKUHITA));
        assert!(!passes(energy(), RARE_CANDY));
        assert!(!passes(basic_energy(), MIST));
    }

    /// "Mega Evolution Pokémon ex" (Talonflame ex DLR-88): of any stage, never another Pokémon ex or a
    /// Trainer that carries the tag.
    #[test]
    pub(in crate::engine) fn a_mega_evolution_pokemon_ex_is_of_any_stage_and_never_a_trainer() {
        for (print, expected) in [
            ("MEG-104", true),  // Mega Kangaskhan ex, Basic
            ("PFL-84", true),   // Mega Lopunny ex, Stage 1
            ("POR-62", false),  // Meowth ex
            ("DLR-88", false),  // Talonflame ex
            (MAKUHITA, false),  // Makuhita
            ("DRI-181", false), // TM Machine, an Item with the tag
            ("DLR-100", false), // Mega Rayquaza Cap, a Tool with the tag
        ] {
            assert_eq!(passes(pokemon().mega_evolution_ex(), print), expected, "{print}");
        }
    }
}
