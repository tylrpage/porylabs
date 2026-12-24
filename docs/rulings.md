# Rulings

Where a card's effect or a rule is unclear, look here before asking the owner. Any
session settles a ruling from these sources by itself when it is confident one of them answers
it (owner, 2026-12-23), and asks the owner only when none does (an unattended session, the work
queue in `tools/queue/`, parks the issue).

## Where to look, in order

1. **Owner rulings** (below): binding for porylabs. They fill gaps the official sources
   leave.
2. **The rulebook**: the latest official one,
   [the DLR rulebook](https://www.pokemon.com/static-assets/content-assets/cms2/pdf/trading-card-game/rulebook/dlr_rulebook_en.pdf).
   When a newer rulebook comes out, the owner replaces this link.
3. **The Pokémon Rulings Compendium** ([compendium.pokegym.net](https://compendium.pokegym.net/ruling/)):
   official rulings (TPCi Rules Team, set FAQs), each with its source and date. Pages are
   large; go straight to what you need:
   - one card's rulings: `https://compendium.pokegym.net/category/<section>/<card-slug>/`,
     sections `1-errata`, `2-meta-rulings`, `3-attacks`, `4-abilities`, `5-trainers`,
     `6-energy`, `7-gameplay` (e.g. `.../category/5-trainers/ultra-ball/`);
   - a keyword search: `https://compendium.pokegym.net/?s=Ultra+Ball` (plain text: it also
     finds other cards that mention the name);
   - general rules: the "… in General" entries of each section.

**Precedence.** Official rules and rulings (2, 3) win over PTCG Live; a difference goes in
`docs/live-differences.md`. If an official source contradicts an owner ruling, don't change
either: ask the owner. A newer official ruling beats an older one.

**When a source settles it:** cite it in the card file's comment (the rulebook's section, or
the compendium ruling's URL and date) and build; no question for the owner.

**When none does:** ask the owner, quoting what each source says (or that it says nothing),
with your default. The owner's answer becomes a row below, dated, plus a test and a comment
in the card file.

Don't ask what the card text plus the general rules already settle (e.g. the
[Playing a card](#playing-a-card) rulings below): there are many cards to write.

## Owner rulings

Where each is built is in brackets; the spec there has the detail.

### Playing a card
- A card can't be played when its text sets a condition for playing it that isn't met
  (Ultra Ball needs 2 other cards to discard; Rare Candy with no Basic and Stage 2 that fit),
  or when what **both players can see** shows every step would do nothing (a search of an
  empty deck or onto a full Bench, a switch with an empty Bench). The shuffle after a
  search isn't an effect of its own. [`docs/engine.md`, "Playing a card whose effect would
  do nothing"; `ConditionNotMet`, `WouldHaveNoEffect`]
- Hidden information never stops a card: Poké Pad plays with no Pokémon left in the deck.
  The check reads only public things (counts, the table), never the deck or prizes.
- An empty deck is public: a card or Ability that searches, looks at or draws from the deck
  can't be used with 0 cards there (Ultra Ball, Poké Pad, Dudunsparce, Meowth ex). Lillie's
  Determination does nothing only with no other card in hand and an empty deck.
  (2026-11-28, confirmed 2026-11-29)
- Failing to find follows the same public-knowledge rule: an effect is carried out as far as
  it can be with what both players know. A search for a kind of card ("a Pokémon", "a Basic
  Energy") may find nothing even when the deck holds one, since whether it does is hidden. A
  search for "any card" must take one when the deck has cards, since that is public.
  (2026-12-07) The compendium says the same: the contents of a deck are unknown, so a search for a
  specific card or a kind of card may find none even when it is there
  ([PUI Rules Team, 2008-05-08](https://compendium.pokegym.net/ruling/903/)). A look at the top cards
  of the deck follows it too: only the player sees them. [`Count::fewest` in
  `solver/src/engine/effect/shared/count.rs`]
- "Up to N" in a Trainer or an Ability, over cards both players can see (in play, the
  discard pile), must take at least 1 when there is one: Tool Scrapper discards at least 1
  Tool, Sacred Ash and Night Stretcher take at least 1 card. With none there, the card does
  nothing and can't be played (above). Over hidden cards (a deck search) it may take 0, as
  above. An attack's "up to" may take 0: Mega Lucario ex's Aura Jab may attach no Fighting
  Energy. (2026-12-07) The compendium says the same and covers every zone: "For effects of
  attacks, if a card uses the phrase "up to X" you can choose any number between 0 and the
  maximum. For other effects (such as the effects of Trainer cards and Abilities), you can
  choose any number between 1 and the maximum." "Any amount" / "any number" may take 0
  ([TPCi Rules Team, 2026-02-19](https://compendium.pokegym.net/ruling/2301/)). Its one exception: an
  effect that searches the deck or the discard pile for any card, and doesn't say what kind, takes at
  least 1, attacks included (Salazzle ex's Nasty Plot, "up to 2 cards"; Talonflame ex's Talon Hunt once
  the player chooses to search: "you may" is declined as a whole, before it). [`Count::fewest`] So a choice
  from the hand takes at least 1 too (Gwynn discards at least 1 Pokémon). [`up_to`,
  `Count::least`, in `solver/src/engine/effect/shared/count.rs`]
- Crispin with only one Energy found: it goes into the hand, none is attached
  ([TPCi Rules Team, 2024-09-12](https://compendium.pokegym.net/ruling/2027/)). [`share_found` in
  `solver/src/engine/effect/attach.rs`]
- The same rules apply to Abilities (activated and triggered). An attack has no costs or
  "would do nothing" check: an attack is legal whatever its effect does.
- Switching by an effect isn't the turn's retreat. An effect putting a Pokémon onto the
  Bench (Precious Trolley) never fires "when you play this Pokémon from your hand onto your
  Bench".
- A Stadium's trigger for a Pokémon put onto a Bench is controlled by the player whose Bench
  it is, and orders with that player's triggers (Risky Ruins). The compendium's Risky Ruins
  rulings don't say. (2026-12-17) [`docs/engine.md`, Triggers]

### Evolving early
- Forest of Vitality: Bulbasaur, Ivysaur and Venusaur in one turn, not on a player's first turn, and
  for a Pokémon that came into play this turn in any way, by an effect too
  ([TPCi Rules Team, 2025-09-25](https://compendium.pokegym.net/ruling/2229/)). [`can_evolve_into` in
  `solver/src/engine/turn.rs`]
- It doesn't change Rare Candy, whose own text says not on a Pokémon put into play this turn: Rare Candy with
  Adaptive Evolution ([TPCi Rules Team, 2023-03-30](https://compendium.pokegym.net/ruling/1815/)) and with
  Broken Time-Space ([PUI Rules Team, 2011-06-09](https://compendium.pokegym.net/ruling/1144/)).
- An Ability that says a Pokémon can evolve the turn it's played also lets it after Strange Timepiece
  devolved it ([TPCi Rules Team, 2026-04-09](https://compendium.pokegym.net/ruling/2327/), of Eevee's
  Boosted Evolution; the same wording on Shelmet, Karrablast and Luxio is read the same).
- A devolved Pokémon counts as put into play this turn, for every rule and text that asks
  ([compendium, 2004](https://compendium.pokegym.net/ruling/1138/); owner, 2026-12-23). So what lets a Pokémon evolve the turn it
  came into play lets a devolved one evolve, with the same limits, and Rare Candy can't be used on it. With
  Forest of Vitality in play (2229, above), not on that player's first turn: Strange Timepiece devolves Shedinja
  into Nincada, a Grass Pokémon, which can then evolve into Ninjask. It wasn't played from the hand, so "when you
  play this Pokémon" doesn't happen. (The engine still refuses Forest of Vitality's, to be built)
- Salvatore, read as Wally: not with no card there is that evolves from one of your Pokémon and
  passes ([TPCi Rules Team, 2018-07-26](https://compendium.pokegym.net/ruling/997/)); on a Pokémon that
  evolved this turn too ([2017-03-16](https://compendium.pokegym.net/ruling/996/)). The card isn't played from
  the hand, so it fires no "when you play this Pokémon from your hand"
  ([2024-09-26](https://compendium.pokegym.net/ruling/2037/), of Grand Tree).

### Attacks
- Coin flips in an attack: a flip that changes the attack's damage ("If heads, this attack
  does 30 more damage", "If tails, this attack does nothing") comes before the damage; a
  flip for a side effect ("If heads, … is now Paralyzed") comes after it, as Zeraora's
  does. Confusion's flip comes before the attack. (2026-11-29)

- "You may shuffle 3 Energy attached to this Pokémon into your deck. If you do, …" (Torrential Pump) with
  fewer than 3: as much as can be done is enough for "If you do", but some Energy has to go; it goes after the
  damage ([TPCi Rules Team, 2024-09-12](https://compendium.pokegym.net/ruling/2031/)). [`you_may` in
  `solver/src/cards/dsl.rs`]
- "You may search your deck …. Then, shuffle your deck." (Talonflame ex's Talon Hunt): a player who leaves the search doesn't shuffle
  either, so cards known on the top or bottom stay there (owner, 2026-12-24, #307).
- "You may …. If you do, …" may be taken whenever the "you may" part can be done, even when what follows can do
  nothing: Pecharunt ex's Subjugating Chains switches in a Benched Darkness Pokémon that can't be Poisoned (it has
  Energy attached, with Festival Grounds in play). What follows does as much as it can. No ruling names this case.
  (Owner, 2026-12-23)

### Energy attached
- "3 or more Energy attached" (Jumbo Ice Cream) counts the Energy provided, not the cards: a card
  that provides 2 counts as 2. (2026-12-23)

### Setup
- Player 0 (the decklist's player) calls the opening coin flip; the rulebook doesn't say
  who calls. (2026-11-28) [`docs/engine.md`, Setup]
- Cards drawn for the opponent's extra mulligans stay in hand: Basics drawn this way can't
  be Benched during the setup, only on the player's turn. (2026-11-28)

### Between turns
- When both players must promote a new Active, the player whose turn would be next
  promotes first. [`docs/engine.md`, check ladder]
