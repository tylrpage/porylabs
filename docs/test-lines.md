# Test lines

Complicated lines a good player takes, given by the owner (2026-12-21, on a call), for testing
the solver. Each has a position, a goal, the best line and its exact odds, worked out from the
card text apart from the solver, with the odds of the mistakes a solver could make.

- A line whose cards all have card files, or need none for their part in it, is a test in `solver/src/solver/tests/real_lines.rs`.
  The test also writes it to `solver/tests/fixtures/test-lines.json`, for the tool that asks both
  solvers (`docs/forward-search.md`); add the line to `lines` there.
- The others **wait** for the cards they name. The ticket that adds the last one turns the line
  into a test there.
- **Filled in** lists what the owner didn't say and Claude chose. The owner corrects it.

In every position it's your turn, you know your prizes, you haven't played a Supporter or
attached an Energy this turn, and Pokémon in play came in before this turn. "Can't help" is
any card that neither draws, searches nor is a piece of the line.

## 1. Mega Lucario ex: retreat for the Energy Lunar Cycle needs (a test)

- **Goal:** Mega Lucario ex can use Aura Jab (Fighting).
- **In play:** Solrock Active with 1 Fighting Energy; Riolu on the Bench.
- **Hand:** Lunatone, Night Stretcher, 4 that can't help. No Energy.
- **Deck (45):** 3 Mega Lucario ex, 8 Fighting Energy, 2 Night Stretcher, 3 Fighting Gong, 29 that
  can't help.
- **Line:** bench Lunatone; retreat Solrock for Riolu, which discards the Energy; Night
  Stretcher takes it back; Lunar Cycle discards it and draws 3. They must hold Mega Lucario ex
  and something for the attachment (Fighting Energy, Night Stretcher or Fighting Gong).
- **Odds: 9.89%** (234/2365). With no Lunatone, 0%. The line rules say 0% (2026-12-21); the
  forward search has it exactly.
- **Filled in:** the deck, and that Solrock is the Active with the Energy.

## 2. Dragapult ex: Recon Directive, Ultra Ball and Rosa's Encouragement (a test)

- **Goal:** Dragapult ex can use Phantom Dive (Fire, Psychic).
- **In play:** Drakloak Active; Drakloak and Dreepy on the Bench. No Energy attached.
- **Hand:** Rosa's Encouragement, Poké Pad, Fire Energy, Boss's Orders.
- **Prizes:** you 4, your opponent 3. **Discard pile:** no Energy or Pokémon.
- **Deck (20):** 1 Drakloak, 2 Dragapult ex, 2 Ultra Ball, 3 Psychic Energy, 2 Fire Energy, 10 that
  can't help.
- **Line:** Poké Pad for the third Drakloak and evolve Dreepy, then the Recon Directives, the
  Active's before it evolves. Ultra Ball discards Fire (and Psychic, if it's there) for Dragapult
  ex; Rosa's Encouragement attaches from the discard pile, the attachment does the rest.
- **Odds: 31.46%** (24389/77520). The forward search has it exactly, in 2.5 million positions (about 100 s,
  2026-12-23), so that test is by hand; the suite has the decision below.
- **Mistakes:** Poké Pad after two Recon Directives 28.44% (its shuffle brings back the cards put on
  the bottom); every Ultra Ball held until the last Recon Directive 31.18%; no Poké Pad 15.52%;
  the Active evolved before its Recon Directive 12.77%.
- **The decision to check:** the first Recon Directive shows Ultra Ball and Psychic Energy. Take
  Ultra Ball and play it at once: its shuffle takes the Psychic off the bottom (57.94% from
  there). Holding it gives 42.65%, taking the Psychic 23.53%.
- **Filled in:** everything but the cards of the line. Until 2026-12-23 the 10 were Lillie's Determination,
  Boss's Orders, Buddy-Buddy Poffin, Night Stretcher and a Darkness Energy. Most of those draw or search, and
  with them the search isn't finished after 100 s.

## 3. Dragapult ex: Nighttime Mine in the way (a test)

- **Goal:** Dragapult ex can use Phantom Dive. Nighttime Mine makes a Tera Pokémon's attack cost
  1 Colorless more.
- **In play:** Dragapult ex Active, no Energy; Nighttime Mine; 2 free Bench spots.
- **Hand:** Poké Pad, Ultra Ball, 2 that can't help.
- **Deck:** Chien-Pao, Meowth ex, Crispin, Fire Energy, Psychic Energy, the rest can't help.
- **Line:** Poké Pad for Chien-Pao, which discards the Stadium; Ultra Ball for Meowth ex, which
  finds Crispin; Crispin attaches one Energy and the attachment is the other.
- **Odds: 100%.**
- **Mistakes:** Ultra Ball for Chien-Pao, 0% (Poké Pad can't take Meowth ex, which has a Rule Box).
  With only 1 free Bench spot no line works, 0%.
- **Filled in:** the search cards in hand, no Energy attached yet, 2 free Bench spots.

## 4. Alakazam: Meowth ex for Petrel for Rare Candy (a test)

- **Goal:** Alakazam (MEG 56) can use Powerful Hand (Psychic).
- **In play:** Abra Active, no Energy; a free Bench spot.
- **Hand:** Meowth ex, Alakazam. No Kadabra left anywhere.
- **Deck (20):** 1 Team Rocket's Petrel, 1 Rare Candy, 3 Psychic Energy, 2 Lillie's Determination,
  13 that can't help.
- **Line:** Meowth ex finds Petrel, Petrel finds Rare Candy, Alakazam evolves and Psychic Draw
  draws 3 of the 18 left for a Psychic Energy.
- **Odds: 44.24%** (361/816).
- **Mistake:** Meowth ex for Lillie's Determination, which shuffles Alakazam away, 6.30% (651/10336).
- **Filled in:** Abra Active, the deck, 5 Prize cards left (so Lillie's Determination draws 6). The
  out, a Psychic Energy to attack with, is confirmed by the owner.

## 5. Mega Rayquaza ex: 7 Energy, Fezandipiti ex or a second Rayquaza (a test)

- **The goal:** an amount of Energy in total, across all
  your Pokémon (owner: the total only, no count for the Bench), of Fire and Lightning together
  (`Goal::EnergyAttached` with no Pokémon named).
- **Goal:** Mega Rayquaza ex can use Storm Emerald, with at least 7 Fire and Lightning Energy on
  your Pokémon.
- **In play:** Mega Rayquaza ex Active with the 3 Energy it needs, 5 in all; Terapagos ex and
  another Colorless Pokémon among 4 on the Bench, so 1 free spot. One of your Pokémon was
  Knocked Out last turn.
- **Hand:** Fezandipiti ex, Mega Rayquaza ex, Cyrano. **Discard pile:** 2 Basic Energy.
- **Deck (20):** 2 Crispin, 2 Glass Trumpet, 6 Fire or Lightning Energy (some of each), 10 that can't
  help.
- **Line:** bench Fezandipiti ex and draw 3 with Flip the Script for Crispin (one attached, one for
  the attachment) or Glass Trumpet (two attached).
- **Odds: 50.88%** (29/57). Benching Mega Rayquaza ex gives 0%: Ruler's Roar attaches only 1.
- **The same with a Fire Energy in hand:** now 1 Energy from an effect is enough, and benching Mega
  Rayquaza ex is right: 79.34% (3844/4845) that its top 4 cards hold an Energy, against 50.88%.
- **Filled in:** the 5 Energy in play, the deck, the discard pile, and the Bench. The 10 that can't help
  hold no Pokémon ex: Cyrano would take up to 3 of them out of the deck before Mega Rayquaza ex looks at it,
  86.13% (205/238) with the Fire Energy in hand.
- **Terapagos ex** has no card file yet (its attacks aren't built). The line only needs it to be a Colorless
  Tera Pokémon.

## 6. Mega Rayquaza ex: 5 Energy in one turn (a test)

- **Goal:** as line 5.
- **In play:** Terapagos ex Active; Mega Rayquaza ex with no Energy, Latias ex (your Basic Pokémon
  have no Retreat Cost) and another Colorless Pokémon on the Bench; 2 Fire or Lightning Energy, none on
  Mega Rayquaza ex. A Stadium in play.
- **Hand:** Crispin, 2 Glass Trumpet, Blowtorch, Fire Energy. **Discard pile:** 2 Fire or Lightning
  Energy.
- **Line:** Crispin attaches one Energy to Mega Rayquaza ex and the attachment is a second; Glass
  Trumpet attaches the third to it and one to another Benched Colorless Pokémon; Blowtorch
  discards the Fire Energy; the second Glass Trumpet attaches it, the seventh; then retreat.
- **Odds: 100%.**
- **Mistakes:** retreating before the first Glass Trumpet, 0% (it attaches only to the Bench, so Mega
  Rayquaza ex stays 1 short); both Glass Trumpets before Blowtorch, 0% (6 Energy).
- **Filled in:** the Stadium, which Blowtorch needs as something to discard, and where the Energy is
  at the start. The two Glass Trumpets are the owner's (with one, the turn adds 4 at most).

## 7. Mega Venusaur ex: Ultra Ball before Lillie's Determination?

- **Test:** `ultra_ball_before_lillies_determination_or_kept_for_mega_venusaur_ex`, each number of the table
  and the better play.
- **Goal:** Mega Venusaur ex in play.
- **In play:** 1 free Bench spot; no Stadium. **Prizes:** you 2, so Lillie's Determination draws 6.
- **Hand:** Bulbasaur, Ultra Ball, Lillie's Determination, 2 that can't help.
- **Deck:** 1 Forest of Vitality, 2 Ivysaur, 2 Mega Venusaur ex, 1 Poké Pad, the rest can't help.
- **Line:** bench Bulbasaur; then either play Ultra Ball first, only to discard 2 cards that can't
  help and leave a smaller deck, or keep it, to be drawn again as any Pokémon. The answer depends
  on the deck:

  | Deck | Play it first | Keep it |
  |---|---|---|
  | 13 cards | **25.35%** (145/572) | 21.84% (159/728) |
  | 20 cards | 7.93% (1537/19380) | **8.60%** (8686/100947) |
  | 13 cards, only 1 Mega Venusaur ex | 15.15% (5/33) | **16.18%** (162/1001) |

  Playing it first is right up to 16 cards; from 17 it's better kept, by a hair at first. The same
  choice with cards that have files is a test already
  (`ultra_ball_before_lillies_determination_shuffles_its_card_back`): the forward search tries
  Ultra Ball there because it can take a piece of the line.

- **Filled in:** Bulbasaur in hand, what the deck holds (13 cards is the owner's guess). The game's goal was also to attack that turn: that
  adds 4 Grass Energy on your other Pokémon (Solar Transfer moves them) and a way to the Active Spot.
