//! The card data, read from the site's `cards.json` (`web/public/data/`), shared by the Live
//! log importer and the engine. The site passes only the cards it needs (`cardDataFor` in
//! `web/src/game/solver.ts`: those in the decklist or named in the log, plus the Pokémon each
//! evolves from, which Rare Candy needs); tests read the whole file.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use crate::game::Print;
use crate::game::record::BLANK;

/// The most cards of one name in a deck, but for the ones `Card::copies_are_limited` leaves out.
pub const MAX_COPIES: u32 = 4;

/// The most ACE SPEC cards in a deck.
pub const MAX_ACE_SPECS: u32 = 1;

/// Phrases of texts (in lowercase) that read a Pokémon's HP without changing it (Igglybuff's "a maximum HP
/// of 30").
pub const HP_READS: &[&str] = &["maximum hp", "remaining hp", " hp or less", " hp or more"];

/// Whether a text (in lowercase) is about `what`, not counting the phrases in `ignore` that mention it without
/// changing it.
pub fn mentions(text: &str, what: &str, ignore: &[&str]) -> bool {
    let left = ignore
        .iter()
        .fold(text.to_string(), |text, phrase| text.replace(phrase, ""));
    left.contains(what)
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub kind: Kind,
    pub name: String,
    /// The display print, used for the opponent's cards (no known print).
    pub id: Print,
    #[serde(default)]
    pub prints: Vec<Print>,
    #[serde(default)]
    pub trainer: Option<String>,
    #[serde(default)]
    pub stage: Option<String>,
    #[serde(default)]
    pub evolves_from: Option<String>,
    #[serde(default)]
    pub hp: Option<u32>,
    #[serde(default)]
    pub attacks: Vec<Attack>,
    #[serde(default)]
    pub abilities: Vec<Ability>,
    #[serde(default)]
    pub weakness: Option<String>,
    #[serde(default)]
    pub resistance: Option<String>,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default)]
    pub retreat: Option<u32>,
    #[serde(default)]
    pub rules: Vec<String>,
    /// As printed: "ex", "MEGA", "Tera", "Ancient", "Future".
    #[serde(default)]
    pub tags: Vec<String>,
    /// An ACE SPEC card.
    #[serde(default)]
    pub ace_spec: bool,
    /// Energy: a Basic Energy, and the type it provides.
    #[serde(default)]
    pub basic: bool,
    #[serde(default)]
    pub provides: Option<String>,
    /// `all_text`, worked out once by `Cards::new` (the import asks it on every pass).
    #[serde(skip)]
    text: String,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Pokemon,
    Trainer,
    Energy,
    /// None of the three: only `Card::blank`, never in the card data.
    #[serde(skip)]
    Blank,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Attack {
    pub name: String,
    #[serde(default)]
    pub cost: Vec<String>,
    /// None when the attack prints no damage.
    #[serde(default, deserialize_with = "printed_damage")]
    pub damage: Option<Damage>,
    #[serde(default)]
    pub text: String,
}

/// An attack's printed damage: "20", "30+", "30×", "150-". The text says what the sign means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    Flat(u32),
    Plus(u32),
    Times(u32),
    Minus(u32),
}

impl Damage {
    fn parse(printed: &str) -> Result<Option<Damage>, String> {
        if printed.is_empty() {
            return Ok(None);
        }
        let digits = printed.trim_end_matches(['+', '×', '-']);
        let n: u32 = digits.parse().map_err(|_| format!("attack damage {printed:?}"))?;
        Ok(Some(match &printed[digits.len()..] {
            "" => Damage::Flat(n),
            "+" => Damage::Plus(n),
            "×" => Damage::Times(n),
            "-" => Damage::Minus(n),
            _ => return Err(format!("attack damage {printed:?}")),
        }))
    }
}

fn printed_damage<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Damage>, D::Error> {
    let printed = String::deserialize(d)?;
    Damage::parse(&printed).map_err(serde::de::Error::custom)
}

/// The Rule Box a Pokémon has, which decides e.g. how many Prize cards it gives up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleBox {
    Ex,
    MegaEx,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Ability {
    pub name: String,
    #[serde(default)]
    pub text: String,
}

impl Card {
    /// The placeholder Pokémon (`game::record::PLACEHOLDER`): a Basic with no attacks,
    /// Ability, Weakness or HP, shown as "Opponent's Pokémon". It is never Knocked Out.
    pub fn placeholder() -> Card {
        Card {
            kind: Kind::Pokemon,
            name: "Opponent's Pokémon".into(),
            id: crate::game::record::PLACEHOLDER.into(),
            prints: vec![crate::game::record::PLACEHOLDER.into()],
            trainer: None,
            stage: Some("Basic".into()),
            evolves_from: None,
            hp: None,
            attacks: Vec::new(),
            abilities: Vec::new(),
            weakness: None,
            resistance: None,
            types: Vec::new(),
            retreat: None,
            rules: Vec::new(),
            tags: Vec::new(),
            ace_spec: false,
            basic: false,
            provides: None,
            text: String::new(),
        }
    }

    /// The blank card (`game::record::BLANK`): no name, no type and no text, so it is no Pokémon, Trainer
    /// or Energy and is known to do nothing. Every `Cards` has it.
    pub fn blank() -> &'static Card {
        static CARD: std::sync::LazyLock<Card> = std::sync::LazyLock::new(|| Card {
            kind: Kind::Blank,
            name: String::new(),
            id: crate::game::record::BLANK.into(),
            prints: vec![crate::game::record::BLANK.into()],
            stage: None,
            ..Card::placeholder()
        });
        &CARD
    }

    /// Whether a deck may have only `MAX_COPIES` of its name: any card but a Basic Energy, and a blank card,
    /// which has no name.
    pub fn copies_are_limited(&self) -> bool {
        self.kind != Kind::Blank && !(self.kind == Kind::Energy && self.basic)
    }

    pub fn is_tool(&self) -> bool {
        self.trainer.as_deref() == Some("Pokémon Tool")
    }

    pub fn is_stadium(&self) -> bool {
        self.trainer.as_deref() == Some("Stadium")
    }

    pub fn is_basic_pokemon(&self) -> bool {
        self.kind == Kind::Pokemon && self.stage.as_deref() == Some("Basic")
    }

    pub fn is_supporter(&self) -> bool {
        self.kind == Kind::Trainer && self.trainer.as_deref() == Some("Supporter")
    }

    pub fn rule_box(&self) -> Option<RuleBox> {
        if self.kind != Kind::Pokemon || !self.tags.iter().any(|t| t == "ex") {
            return None;
        }
        Some(if self.tags.iter().any(|t| t == "MEGA") {
            RuleBox::MegaEx
        } else {
            RuleBox::Ex
        })
    }

    pub fn attack_index(&self, name: &str) -> Option<u8> {
        self.attacks.iter().position(|a| a.name == name).map(|i| i as u8)
    }

    pub fn has_ability(&self, name: &str) -> bool {
        self.abilities.iter().any(|a| a.name == name)
    }

    /// Every text on the card (rules, Abilities, attacks), lowercased, for checking what an
    /// effect could change.
    pub fn all_text(&self) -> &str {
        &self.text
    }

    fn text_of(&self) -> String {
        let mut t = self.rules.join(" ");
        for a in &self.abilities {
            t.push(' ');
            t.push_str(&a.text);
        }
        for a in &self.attacks {
            t.push(' ');
            t.push_str(&a.text);
        }
        t.to_lowercase()
    }

    /// The text of the card's effect: a Trainer's rules, or the named Ability or attack.
    pub fn effect_text(&self, part: Option<&str>) -> String {
        match part {
            Some(name) => self
                .abilities
                .iter()
                .map(|a| (&a.name, &a.text))
                .chain(self.attacks.iter().map(|a| (&a.name, &a.text)))
                .find(|(n, _)| *n == name)
                .map(|(_, t)| t.clone())
                .unwrap_or_default(),
            None => self.rules.join(" "),
        }
    }
}

/// For `Cards::mentions`: a card (by its address in `cards`, which never moves), the text
/// asked about, and the phrases that don't count.
type MentionKey = (usize, &'static str, &'static [&'static str]);

/// The cards by name and by print.
#[derive(Default, Debug)]
pub struct Cards {
    cards: Vec<Card>,
    by_name: BTreeMap<String, Vec<usize>>,
    /// A hash map: the import looks prints up all the time.
    by_print: HashMap<Print, usize>,
    /// Set codes by the card data's set IDs ("sv6pt5" → "SFA"), for `of_live_id`.
    set_codes: HashMap<String, String>,
    /// `mentions`, remembered.
    mentioned: RefCell<HashMap<MentionKey, bool>>,
}

#[derive(Deserialize)]
struct CardsFile {
    cards: Vec<Card>,
    #[serde(default)]
    sets: Vec<SetInfo>,
}

/// A set in `cards.json`: its code and the card data's IDs for it.
#[derive(Deserialize, Clone, Debug)]
pub struct SetInfo {
    pub code: String,
    #[serde(default)]
    pub ids: Vec<String>,
}

impl Cards {
    /// Reads either the whole `cards.json` (`{ "sets": [...], "cards": [...] }`, sets
    /// optional) or a bare array of cards.
    pub fn from_json(json: &str) -> Result<Cards, String> {
        let (cards, sets) = match serde_json::from_str::<CardsFile>(json) {
            Ok(file) => (file.cards, file.sets),
            Err(_) => (
                serde_json::from_str::<Vec<Card>>(json).map_err(|e| format!("card data: {e}"))?,
                Vec::new(),
            ),
        };
        let mut db = Cards::new(cards);
        db.set_codes = sets
            .into_iter()
            .flat_map(|s| s.ids.into_iter().map(move |id| (id, s.code.clone())))
            .collect();
        Ok(db)
    }

    pub fn new(mut cards: Vec<Card>) -> Cards {
        for card in &mut cards {
            card.text = card.text_of();
        }
        let mut db = Cards::default();
        for (i, card) in cards.iter().enumerate() {
            db.by_name.entry(card.name.clone()).or_default().push(i);
            db.by_print.insert(card.id.clone(), i);
            for p in &card.prints {
                db.by_print.insert(p.clone(), i);
            }
        }
        db.cards = cards;
        db
    }

    /// Every card (distinct game text) with this name.
    pub fn named(&self, name: &str) -> Vec<&Card> {
        self.by_name
            .get(name)
            .map(|v| v.iter().map(|&i| &self.cards[i]).collect())
            .unwrap_or_default()
    }

    /// Every card, one per distinct game text.
    pub fn iter(&self) -> impl Iterator<Item = &Card> {
        self.cards.iter()
    }

    pub fn of_print(&self, print: &str) -> Option<&Card> {
        match self.by_print.get(print) {
            Some(&i) => Some(&self.cards[i]),
            None => (print == BLANK).then(Card::blank),
        }
    }

    /// The print as the card data holds it, for a reader that keeps it as long as the data.
    pub fn print_kept(&self, print: &str) -> Option<&str> {
        match self.by_print.get_key_value(print) {
            Some((kept, _)) => Some(kept.as_str()),
            None => (print == BLANK).then_some(BLANK),
        }
    }

    /// The card a PTCG Live log's Live ID names: "sv6-5_38" is SFA-38 (set "sv6pt5" in the
    /// card data, number 38); anything after the number ("me1_12_ph") is a variant of the
    /// same print. `None` for a set or print the card data doesn't have.
    pub fn of_live_id(&self, live: &str) -> Option<&Card> {
        let (set, rest) = live.split_once('_')?;
        let number = rest.split('_').next()?;
        let code = self.set_codes.get(&set.replace('-', "pt"))?;
        self.of_print(&format!("{code}-{number}"))
    }

    /// Whether the card's text is about `what` (lowercase), not counting the phrases in
    /// `ignore` that mention it without changing it. Remembered, since the import asks the
    /// same few questions about the cards in play after every action.
    pub fn mentions(&self, card: &Card, what: &'static str, ignore: &'static [&'static str]) -> bool {
        let key = (std::ptr::from_ref(card) as usize, what, ignore);
        if let Some(&known) = self.mentioned.borrow().get(&key) {
            return known;
        }
        let answer = mentions(card.all_text(), what, ignore);
        self.mentioned.borrow_mut().insert(key, answer);
        answer
    }

    pub fn has_name(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }
}

/// Whether the name has these words in it, as whole words: "Team Rocket" is in "Team Rocket's
/// Petrel", "N's" in "N's Zorua". A card's name or an Ability's.
pub(crate) fn has_in_name(name: &str, words: &str) -> bool {
    let ends = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    name.match_indices(words)
        .any(|(at, _)| ends(name[..at].chars().next_back()) && ends(name[at + words.len()..].chars().next()))
}
