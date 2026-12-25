# Game engine

The rules of the Pokémon TCG as code: which commands are legal in a state, and what they
do. Its purpose is to let the solver enumerate every legal line of a turn and price its
chance steps, for analysis in the replay view ([ADR 0003](adr/0003-analysis-not-explore.md));
rules work follows what analysis of real turns needs. Card tests and later the importer's
card knowledge use it too. Designed with the owner on 2026-11-25/26 (`/grill-with-docs`);
terms are in `GLOSSARY.md`. The record format it writes is
`docs/game-format.md`; the solver on top of it is `docs/solver.md`.

## Decisions

| Topic | Decision |
|---|---|
| Scope | The **full two-player rules** from the start, built in layers: (1) setup and mulligans, (2) your turn (play, attach, evolve, retreat, once-per-turn, evolution timing, attack costs), (3) attacks, damage, Weakness/Resistance, KOs, prizes, (4) Checkup, Special Conditions, win and lose. The solver needs only 1–2 plus attack costs. |
| Rules authority | The official rulebook and rulings. Where PTCG Live behaves differently, the engine follows the official rules and the difference goes in `docs/live-differences.md` (the importer still reads Live's behaviour). The owner rules on anything unclear; owner rulings and the sources to check first are in `docs/rulings.md`. |
| One mutation path | The engine never changes state itself. It turns a command into record **actions with changes**, and the fold (`solver/src/game/fold.rs`) applies them. Engine output is therefore always a valid, viewable record. |
| One implementation | The solver, card tests and the test board run the same engine over the fold's state + history. No second, compact rules implementation. Solver-specific caches (per-turn summaries, transposition keys) live in the solver, not in the engine; the engine's queries stay plain. |
| Hidden information | The engine runs on any viewpoint. Chance outcomes come from what the acting player could get (decklist minus every known card, prizes unknown). Unknown opponent cards stay unknown until they're named by hand. |
| Opponent | No special goldfish mode: the engine always plays the real rules. A solver run from a decklist alone uses a **passive opponent** (below). |
| Effects | A Rust DSL, one file per card ([ADR 0002](adr/0002-card-effects-as-rust.md)). |

## Commands, choices, chance

- A **command** is what a player asks the engine to do: play this card, attach this Energy
  to that Pokémon, evolve, retreat, use an Ability, attack with position 2, end the turn.
  One command resolves into one or more record actions (an attack can also yield
  `knockOut`, `takePrizes`, `promote`).
- A **choice** is what the engine asks for partway through: its candidates, who chooses,
  and how many (min–max). "Choose up to 2 Basic Pokémon from your deck", "choose 2 cards to
  discard", "choose a Benched Pokémon", "you may…", the order of simultaneous triggers.
  "Up to n" is 1 to n in a Trainer or an Ability and 0 to n in an attack (`Count::least`). For cards
  from the deck (searched, or looked at) or the discard pile, `Count::fewest` is the one place that says
  how few: of any card the number the text says, at least 1 for "up to", in an attack too
  ([2301](https://compendium.pokegym.net/ruling/2301/), 2026-02-19); of a kind 0 from the deck, which only
  the player sees ([903](https://compendium.pokegym.net/ruling/903/), 2008-05-08), and `least` from the
  discard pile. The kind may be the filter's or what the effect does with the card (evolves one of your
  Pokémon). Never more than there are; "any number" is 0 (`docs/rulings.md`, "Playing a card").
- A **chance** step has a random outcome: a draw, a coin flip, a prize taken, a reveal or
  look (Metang's Metal Maker looks at the top 4). Every chance step lists its possible
  outcomes, so it can be resolved **randomly** or **called** (the driver names the outcome:
  a line tree's branch, a card test; never a word in the UI) with one mechanism. New cards add outcomes, not new mechanisms.

### Duplicate options

Every choice merges its **duplicate options** when the session pauses at it, by one rule for
every kind of choice (M6c 12, `engine/duplicates.rs`): two options are duplicates when choosing
either leads to the same game. As the code checks it, two options naming cards `a` and `b` are
duplicates when all of these hold:

- the same card in the card data (reprints with the same text are one card), known to the
  viewer;
- the same place: the same player's hand, discard pile, Lost Zone or pending area; attached to
  the same Pokémon; or both on the same player's Bench (a Pokémon is picked by its bottom
  card). Anywhere else (the deck, the prizes, the Active, a card under the top of a stack, the
  Stadium) an option is never a duplicate;
- they came there alike: the turn of the last change that moved each there (none: from the
  start), who saw it taken from the deck, the reveals that named it since, and the actions
  that named it since (the one that moved it included) by turn and role (played, attached,
  used an Ability, attacked, …);
- no step queued to run after the choice names either, and the step that asked names both or
  neither;
- for two Benched Pokémon, also: the cards of their stacks pairwise and their attached cards
  as sets alike (each card by the two conditions above), the same damage counters, Special
  Conditions and face-down state, the same turns they came into play and last evolved, and
  alike in whether they used an Ability or devolved this turn, when a Paralysis ends, and the
  lockouts on them.

A card the choice lists more than once already (each Benched Pokémon once per damage counter,
where repeats are picks of the same card) is never merged. Coins, players, counts and the deck
search's prints are not cards and are left as they are (the deck search already lists one
option per copy, by print).

The merged choice offers the first of each set of duplicates in today's order, **listed once
per copy up to the choice's `max`**, so a choice that picks several can still take identical
copies; `Choice::alike` holds each merged option's card with the cards it stands for. `min`,
`max` and `only` (its sets mapped to the options, the same set once) work on what is left; a
choice merging leaves with a single allowed answer is still asked ("Choices with one allowed
answer" below). An answer may name the merged option as often as it is listed, or name any of
its cards (`Choice::option_for`); the step gets the cards named, and each further pick of a
merged option takes the next of its cards not yet taken. Example: two Basic Fighting Energy
attached to Riolu in the same action are one option for Energy Switch; one on Riolu and one on
Makuhita stay two; one attached a turn later stays apart too.

### Choices with one allowed answer

Whether a choice has **one allowed answer** is read from the choice as the engine offers it,
its duplicate options already merged, by one helper, `Choice::only_answer` (M6c 36). As the
code decides it, the choice's one answer is: its one `only` set when `only` has a single set;
else all its options when `min` is their number (and `max` allows it); else `min` of its
options when every option is the same pick (a merged option listed once per copy, or a
Benched Pokémon listed once per damage counter) and `min` is `max`. Any other choice has no
answer from the helper. The helper tells options apart only as the choice lists them (picks
equal or not); which cards are alike is the merge's to say. Every driver that answers the
engine's choices answers such a choice through it: the expectimax (its own choices and the
opponent's, then one answer at probability 1), the line rules and their board simulations,
the map's ways, and the test drivers (`tests/common/engine.rs`). The importer answers no
engine choice (its choices are questions about a log).

**The engine always asks** (M6c 37): every choice it reaches is offered, whatever its
allowed answers, and nothing in the engine answers a choice in the player's place. One
target, card or mode left, exactly as many cards as the count (Ultra Ball with exactly 2
other cards; Lunatone's cost with one Basic Fighting Energy in the hand), a Retreat Cost with
one way to pay it (Energy discarded), one option left after merging (Energy Switch with two
merged Basic Fighting Energy on one Riolu; two identical Benched Pokémon to promote): each
pauses at its choice like any other, and the answer is kept in the record like any other
(`engine/one_answer.rs`). A step with nothing to pick (no option at all, a free Retreat, a
`max` of 0) asks nothing and does nothing for it: that is no choice, not an answer.

### What a command read

For every command played, the engine reports the cards it **read** (`Session::reads`, M6c 33,
38): the cards whose print the engine looked at for it, so the map can tell when a line's odds
hold in every hand of a coarse draw group (ADR 0012, "Read from the engine"). One rule for
every command and every DSL word, with no list of checks: the engine notes a card each time it
looks up an instance's print (`Session::card`) from the command's `submit` (its check
included) until the next command's, through the answers and outcomes of its choices and
chances and what the rules run after its own steps (the check ladder, Checkup, the next turn
up to its first command). There is no cut-off where the command's own steps end (owner,
#190). As the code decides it, a command read:

- **the cards it names**: the card played, attached or evolved with, the Pokémon it goes onto,
  the Pokémon using an Ability, the Pokémon retreated to (`Command`'s fields);
- **every pick** of a choice with more than one allowed answer: a card picked, or for a print
  picked from the deck the card it becomes. What the engine looked at to list such a choice's
  options (and to merge its duplicates) is not read: a search shows the whole deck, Ultra
  Ball's discard lists every other card, and only the picks are read;
- **what listing a choice with one allowed answer looked at** (`Choice::only_answer`, M6c 36):
  that answer was decided by the looks, so they are read, and its picks are not read as picks.
  The merge of duplicates counts as listing when only the merge left one allowed answer.
  Lunatone's cost with one Basic Fighting Energy in the hand looks at every card in it to list
  the one, so it reads the whole hand; Ultra Ball with exactly 2 other cards lists them
  without a look ("2 other cards" is of no kind), so it reads only itself and the Pokémon it
  takes. When a step finds nothing to pick and goes on without a choice, what it looked at to
  find that is read too;
- **every card a test or a count looks at**, passing or not: a condition or a count over a
  zone looks at the print of each card of it, so it reads every card it tested (Rare Candy's
  "a Stage 2 card in your hand that evolves from that Pokémon" reads every card in the hand;
  Lunatone's "Solrock in play" the Pokémon in play; an Ability's check reads the Pokémon in
  play it tests for a restriction). A test is never cut to the cards that passed: whether no
  card or how many cards of a kind are there depends on each one. The Knock Out check after
  every action looks at the HP of every Pokémon in play, so every command reads them.
- A test or a count of **no kind** ("2 other cards", "for each card in your hand") looks at no
  print and reads nothing.

**A card that changes zone without a look at its print reads nothing, whatever the zone**: the
cards drawn (a chance, not a look), a hand discarded (Carmine) or shuffled into the deck
(Judge), the cards of a one-answer choice listed without a look. A rejected command reads
nothing: `reads` still gives the last command's. Example: the turn's Energy attachment reads
the Energy, the Pokémon and the Pokémon in play the check ladder looks at, nothing in the hand;
Fighting Gong reads itself and the Riolu it takes, never the deck it shows.

Whoever drives the engine answers choices and chance: the solver's policy or search, a
test, the test board, or (later) the importer. A called outcome is stored as an ordinary
change on a node marked `called`; its probability is a query over what the player knew,
never stored. Only outcomes that are still possible can be called.

## The loop

After Pichu's resolver (the owner's earlier C# engine, `tylrpage/ptcg-pichu`):

1. **Legal commands: generate, then check.** Candidate commands are built from the state
   and filtered through the same check that runs on submit. Every rejected candidate has a
   **reason** (`SupporterAlreadyPlayed`, `BenchFull`, `FirstTurnGoingFirst`, …), for tests
   and debugging.
2. **Step queue.** A command queues steps; a step produces changes (applied by the fold)
   and may queue more steps at the front, so complex effects build on simple ones. Steps
   are **plain data**, so an in-progress effect can be cloned (the solver branches at a
   choice) and held between clicks (the test board). Card effects compile to steps, not closures.
3. **Pause** at a choice or chance step until the driver answers.
4. **Check ladder** when the queue is empty, rerun until nothing fires (the rulebook's
   checks between actions):
   1. "Before Knock Out" effects (they can still save a Pokémon).
   2. Knock Outs: every Pokémon with damage at least its HP, on both sides.
   3. Prizes owed: each player takes theirs. The order changes nothing, because the win
      check comes after both.
   4. Win/lose. A player wins by taking their last Prize card, or when the opponent has
      no Pokémon to promote. If both win at once, the one who wins in both ways wins; if not, it's a
      tie (`endGame` with no winner; the tiebreaker game is a new record).
   5. Limits: a Bench above its size, or a Pokémon with more Tools than allowed (after the
      Stadium or effect that raised the limit is gone), discards down to the limit; the
      owner chooses which.
   6. Promote a new Active wherever one is missing. When both players must, the player
      whose turn would be next promotes first (owner ruling).
5. The **engine session** (fold state + step queue + pending choice) is not part of the
   record. A record gets an action only once it is complete: a half-played Ultra Ball lives
   only in the session. Cards in the middle of an effect (the top 4 that Metang's Metal
   Maker looks at, a revealed hand) sit in a **pending** area of the session, visible to
   the players who may see them, until the effect puts them somewhere.
6. **Step limit**: an effect that queues more than a fixed number of steps (Live uses 1,000
   per command) stops with an error instead of looping forever.

Randomness is seeded and deterministic (as Pichu's `TinyRNG`), for reproducible tests and
solver samples.

### The session in code

`solver/src/engine/` (M4 02, turns in 03). `Session::new_game(cards, decklist, opponent, seed)` starts an
all-seeing record from a decklist against the passive opponent (or a second decklist);
`Session::new_game_from_your_view(cards, decklist, seed)` starts one from player 0's view
against the passive opponent (setup odds: node 0 of a new record);
`Session::at(cards, record, node, passive, seed)` opens any node (new actions extend the
main line from its end, or start a branch anywhere else). The session runs steps until it
has to wait, and `pause()` says for what:
- `Choice` (who, what kind, options, min–max, duplicates merged as in "Duplicate options"):
  `answer(picks)`.
- `Chance` (a coin flip, N cards from a deck with the pool they could be, which unseen
  cards are a search's unknown prizes, or which Prize cards a player takes, M8 01): `roll()`
  (seeded) or `call(outcome)`;
  `Chance::probability(outcome)`. Cards the viewer can't know (the passive opponent's)
  are drawn as unknown instances without a pause. A draw from a deck with known top or
  bottom cards (M5 05) takes the known top cards first, then the pool, then the known
  bottom cards from the top down; only the pool's part is a chance (N is the cards it
  gives), and a draw of known cards alone doesn't pause. A bottom group with no order (a
  hand shuffled onto the bottom, Special Red Card's; issue #45) is the exception: a draw
  that takes part of it, when its cards differ, is a second chance by print over the group. A shuffle returns them all to the
  pool, and so does a search of the whole deck as the player looks at it (M6a 21), so the
  search finds them like any other card. A draw from the player's own deck when its contents aren't known is a chance too
  ("Draws from an unknown deck" below; M6 ticket 01): its `unknown` (`UnknownDeck`) holds
  Known in your deck and the deck's size, the rest of the pool being Not seen yet. The
  session reads `own_deck` with the action in progress included, so cards an effect just
  shuffled back count before its draw.
- `Commands(player)`: `legal_commands()` lists the generated candidates, each with its
  check's verdict; `submit(command)` runs one.
- `Ended` (the game is over: `State::result`), or `Stopped(error)`, e.g. the step limit.
Every rejection (a command, an answer, a called outcome) is a `Reason` and writes nothing.
The setup runs straight on into turn 1; there is no pause between them.

`Session::on_table(cards, start, viewpoint, state, player)` (#222) is a session for queries
on a table built elsewhere: the Live importer's, as far as it has read a log. Nothing runs;
it waits for `player`'s commands. `check_command` gives the verdict `submit` would,
`pending_triggers` the triggers waiting (a card's own trigger by the card, a triggered
Ability by the Pokémon's bottom card), and `has_trigger` whether a card's card file gives it
a trigger the engine fires. On such a table a card whose print isn't known (a hand the log
never showed) could be any card, so it passes every filter: Lunatone's cost of a Basic
Fighting Energy from the opponent's unseen hand can be paid, and the log's next lines show
what was discarded.
`follow` (#224) runs one logged play's effect on that table: a waiting trigger (by its card,
or a triggered Ability's Pokémon) or a command, until the session has to wait. It gives the
changes the play's action wrote before its first choice or chance (all of them when it needs
none) and, when it waits on a choice partway through the effect, that choice with the step of
the effect that asks it. Ids for cards it makes start past the table's.

### Setup

The rulebook's order, from two decks to the start of turn 1:
1. **Coin flip.** Player 0 (the decklist's player) calls it; the winner chooses who goes
   first. (The rulebook doesn't say who calls; owner ruling, 2026-11-28.)
2. **Opening hands**, 7 each. A player with no Basic Pokémon mulligans (reveal, shuffle back,
   draw 7) until they have one.
3. **Place** a Basic face down as the Active and up to the Bench limit face down on the
   Bench (the `PlaceStart` command: `NoActive`, `NotBasic`, `NotInHand`, `BenchFull`).
4. **Prizes**, 6 each.
5. **Extra draws**: a player whose opponent took more mulligans may draw up to that many
   (a choice of how many). The cards stay in hand: Basics drawn this way can't be Benched
   during the setup, only on the player's turn (owner ruling, 2026-11-28).
6. **Reveal** both players' Pokémon.
What comes next is worked out from the history, so a session opened at any setup node goes
on from there. The passive opponent never mulligans (their hand is unknown) and their
placing is automatic: the placeholder Pokémon to the Active Spot, nothing on the Bench.

### Turns

Rules layer 2 so far (M4 03–05, `solver/src/engine/turn.rs`; playing cards in `playing.rs`, their effects in
`effect.rs`),
worked out from the history like the setup:
- **Start of turn**: `startTurn` with the draw for turn; both players draw on their first
  turn. A player with no card to draw loses: `startTurn` with no draw, then `endGame`
  (`deckOut`).
- **Commands** (`Commands(player)`):
  - `PlayBasic(card)`: a Basic from the hand onto the Bench (`NotInHand`, `NotBasic`,
    `BenchFull` at the `bench_limit` query).
  - `AttachEnergy(card, onto)`: the turn's one Energy attachment from the hand, onto one of
    the player's Pokémon in play (`NotInHand`, `NotEnergy`, `NotInPlay`,
    `EnergyAlreadyAttached` from the `energy_attached_this_turn` query).
  - `Evolve(card, onto)`: an Evolution card from the hand onto one of the player's Pokémon
    in play whose top card it evolves from, by name (Stage 1 onto the Basic, Stage 2 onto
    the Stage 1): `NotInHand`, `NotInPlay`, `DoesNotEvolveFrom`, `FirstTurn` (global turns
    1 and 2: either player's first turn), `PutIntoPlayThisTurn` (the `entered_play_turn`
    query), `EvolvedThisTurn` (`last_evolved_turn`), `DevolvedThisTurn` (an effect devolved it). The
    last four are lifted, each as far as the effect's text goes, by an effect that lets this Pokémon evolve into this card early
    (`can_evolve_the_turn_played`: not on the first turn, nor one devolved this turn;
    `can_evolve_on_your_first_turn_or_the_turn_played`: all four),
    when it is in force on this board, its condition included. An effect that evolves a Pokémon with its
    own text's limits keeps them: Rare Candy never evolves a Pokémon put into play this turn (rulings:
    `docs/rulings.md`). One `move` onto the stack; the record
    names the Pokémon by its bottom card. The fold keeps its Energy, Tools and damage and
    clears its Special Conditions.
  - `Retreat(to)`: the turn's one retreat (`retreated_this_turn`; switching by an effect
    doesn't count). The Active's Retreat Cost is its top card's printed cost, paid by
    discarding attached Energy cards whose units (Provides, below) add up to at least the
    cost, a **minimal** set. With more than one minimal set, a `RetreatCost` choice: when
    every card provides one unit, any `cost` of them (min = max = the cost); otherwise its
    options are the cards in some minimal set and the choice's `only` lists the sets. With
    one minimal set, a `RetreatCost` choice of its cards (min = max = their number: its one
    allowed answer, still asked); a cost of 0, no choice. Then the Benched
    Pokémon `to` becomes the Active: one `move` of the Energy to the discard pile, then a
    `switch`, as the importer writes it; the fold clears the retreated Pokémon's Special
    Conditions. Offered once per Benched Pokémon, so not at all with an empty Bench
    (`NoActive`, `NotOnBench`, `Asleep`, `Paralyzed`, `AlreadyRetreated`,
    `RetreatCostNotMet`). A Confused Active can retreat.
  - `Attack(position)`: the Active's attack by position on its top card (`NotAnOption`,
    `FirstTurnGoingFirst` on global turn 1, `Asleep`, `Paralyzed`, `AttackUnsupported` for
    an attack with text that its card file doesn't give, or with damage other than a flat
    number that its card file doesn't work out, `AttackCostNotMet`). M4 13: a Confused attacker flips a coin first (a chance,
    rolled or called; a `coinFlip` change in the `attack` action): tails, the attack does
    nothing else and the Pokémon puts 3 damage counters on itself (a `counters` change, so
    no Weakness or Resistance), and the turn still ends. Then the printed damage is placed
    and the attack's text (its card file's script) runs, in the same `attack` action. The cost is paid from the units the Active's attached Energy
    provides (Provides, below): a matching of units to symbols, each typed symbol by a unit of
    its type, {C} by any left over. The damage is one `damage` change onto
    the opponent's Active, worked out in the damage order (Modifiers, below; M8 02): the
    printed base damage, effects on the attacker, ×2 when the Defending Pokémon has Weakness
    to one of the attacker's types, −30 for Resistance, effects on the Defending Pokémon,
    prevention; never below 0 (0 writes no change).
    Attacking ends the turn: the check ladder runs first (Knock Out, prizes, win check, the
    opponent's promote), then the engine writes the `endTurn` (M8 01; "Knock Outs, prizes
    and attacks (M8)", below). The placeholder, with no HP, takes damage and is never
    Knocked Out.
  - `PlayCard(card)`: a Trainer from the hand. An Item or Supporter is one `playCard`
    action: the card moves to pending, its card file's script's costs and then its steps run
    (pausing at choices and chance), and it moves to the discard pile; without a card file
    it does just the two moves (blank, M4 16). Offered for each Trainer in the hand
    (`NotInHand`, `NotATrainer`, `ConditionNotMet` when a cost can't be paid,
    `WouldHaveNoEffect` when what both players see shows it would do nothing, below). A
    Supporter also gets `FirstTurnGoingFirst` on global turn 1 and `SupporterAlreadyPlayed`
    from the `supporter_played_this_turn` query (M4 07), with a card file or not. M4 16, no
    Tool or Stadium has an effect yet: a **Tool** attaches to one of the player's Pokémon
    with room for one (the `tool_limit` query, 1; an `InPlay` choice when more than one
    has room, the Active first; `NoRoomForTool` when none has), one `playCard` with a
    `move` to `attached`. A **Stadium** goes into the Stadium spot, and the one it replaces
    to its owner's discard pile, one `playCard` with those two `move`s, as the importer
    writes it (`StadiumAlreadyPlayed` from the `stadium_played_this_turn` query,
    `SameStadiumInPlay` while one with the same name is in play). Neither has a
    first-turn rule.
  - `UseStadium` (M6c 15, **Using a Stadium**): "Once during each player's turn, that player
    may …" (Surfing Beach), the script of the Stadium in play, either player's, from its card
    file (`once_during_each_players_turn:`). One `useStadium` action holding its script's
    changes. Offered while the Stadium in play has such a script; refused with `NoStadium`,
    `StadiumUnsupported`, `StadiumAlreadyUsed` (the `stadium_used_this_turn` query: once per
    player's turn for that Stadium card; one played after it is another card), then as a
    card's script (`ConditionNotMet`, `WouldHaveNoEffect`). Not an Ability: what stops
    Abilities doesn't stop it. A switch by it is not the retreat.
  - `UseAbility(pokemon)` (M4 10): the activated Ability of the top card of one of the
    player's Pokémon in play (any card of it; the record names it by its bottom card), from
    its card file. One `useAbility` action holding its script's changes. Offered for each
    Pokémon in play whose top card has an Ability (`NotInPlay`, `NoAbility`,
    `AbilityUnsupported` when its card file doesn't give it (M4 16), `AbilityAlreadyUsed` for "once
    during your turn" from the `abilities_used_this_turn` query, then the script's
    `ConditionNotMet` / `WouldHaveNoEffect` as for a played card). A triggered Ability is
    offered with `TriggeredAbility`: it isn't used by a command.
    **From the hand** (#307): an Ability whose card file says it is used from the hand (Talonflame ex's
    Excited Dive) is the same command and action with the card's own id, offered for each such card in
    the player's hand. In play it is refused with `NotInHand`; a card in the hand whose Ability is used in
    play stays `NotInPlay`. Ability removal reads Pokémon in play, so it doesn't stop one used from the hand
    ([TPCi Rules Team, 2025-05-29](https://compendium.pokegym.net/ruling/2147/)). Putting itself onto the
    Bench isn't playing it from the hand: "when you play this Pokémon" doesn't fire.
  - `EndTurn`.
- **The passive opponent's turn**: `startTurn` with an unknown draw, then `endTurn`, with no
  pause.
- **Promote** (M4 10, the check ladder's last rung so far): after any action and its Knock
  Outs, a player with
  no Active (Dudunsparce shuffled itself into the deck) promotes a Benched Pokémon: a
  `Promote` choice with 2 or more, none with one; one `promote` action with a `move` to the
  Active Spot, as the importer writes it. With nothing on the Bench they have no Pokémon in
  play and lose (`endGame`, `noPokemon`). When both players must, the player whose turn
  would be next goes first.
- **Triggers** (M4 11, `solver/src/engine/trigger.rs`): after an action, before the check
  ladder, the triggered Abilities it fired resolve. Which are waiting is worked out from the
  history: what the latest action that isn't a `useAbility` fired (nor a change by hand, which
  fires nothing), less each one used since, less each whose card or Pokémon a change by hand moved,
  and each one declined (a declined "may" leaves no action, so it's kept in the engine
  session, as declined mulligan draws are), and less any that can't be used now (its limits
  and the card rule on effects that would do nothing). A player with 2 or more waiting
  chooses which resolves first (a `TriggerOrder` choice, asked again while 2 or more are
  left); the turn player's resolve before the opponent's (kept as built, owner, 2026-11-29;
  Live orders them itself, `docs/live-differences.md`). One with "you may use this
  Ability" asks a `May` choice (the Pokémon as the one option; picking nothing declines);
  a yes, or a trigger with no "may", writes one `useAbility` with its script's changes, so
  only a yes counts toward the player's limits (owner, 2026-11-28). **One trigger for a
  Pokémon put onto a Bench** (`Trigger::PutOntoBench`, M6.2): its fields say whose Bench (the
  watching card's owner's, or either player's), which Pokémon (the watching Pokémon itself,
  or any whose top card passes a filter), from where (played from the hand, a `playBasic`; or
  any route, an effect's search onto the Bench too) and when (any time, or only during the
  turn of the player whose Bench it is). It fires once for each Pokémon an action puts onto a
  Bench during a turn (a `move` or a deck `fromDeck` to a Bench) whose fields all pass, for
  each watching card: the Stadium in play and each Pokémon in play whose Ability has it. The
  setup never fires it, and neither does a Pokémon already in play moving to the Bench (a
  retreat or a switch is a `switch`; a `move` of a card that was in play before the action,
  read from the record folded to before it, is skipped): retreating to the Bench or devolving
  there isn't putting it onto the Bench (compendium 2329 and 2328, 2026-04-09). "When you play
  this Pokémon from your hand onto your Bench" (Meowth ex) is this Pokémon, your Bench, played
  from the hand, any time: an effect that puts it onto the Bench (Precious Trolley) never
  fires it, since Trolley puts it straight onto the Bench (owner, 2026-11-29). A Stadium's
  (Risky Ruins, `whenever_put_onto_bench`) resolves as a card's trigger, one `trigger` action of
  the Stadium per Pokémon, controlled by the player whose Bench it is, with no "may"; its
  script acts on that Pokémon (`on_that_pokemon()`). Several from one card resolve in the order
  the Pokémon were put onto the Bench (the order choice is among cards); a card's resolved and
  declined triggers are counted off that order, from the history. A Tool's or Special Energy's "is damaged by an attack" trigger
  (M8 08, "Knock Outs, prizes and attacks") is waiting the same way: what the latest action
  that isn't a `useAbility` or a `trigger` fired, less the cards whose `trigger` came since; it
  has no "may" and writes a `trigger` action of the card.
- **Pokémon Checkup** (M4 14): after every `endTurn` (yours, the opponent's, the passive
  opponent's), before the next `startTurn`. The Special Conditions block, in the rulebook's
  order: Poisoned (1 damage counter), Burned (2 damage counters, then a coin flip: heads, it
  recovers), Asleep (a flip: heads, it wakes up), Paralyzed (it recovers at the Checkup after
  its owner's next turn, the `paralysis_ends` query: a Pokémon Paralyzed during its owner's
  own turn stays Paralyzed until the Checkup after their next turn). Within each condition,
  the Active of the player whose turn just ended goes first (both owner, 2026-11-29). Damage counters are `counters` changes (no
  Weakness or Resistance); each flip is a chance, rolled or called, written as a `coinFlip`
  and, on heads, a `condition` removal. All of it is one `checkup` action, written only when
  the block does something (a Confused Active alone writes none, like Live's log). Knock
  Outs from Checkup (M6 14): after the block, the check ladder runs as after any action
  (below). "At the end of your turn" effects (before
  Checkup) and "during Pokémon Checkup" effects (ordered around the block by the player whose
  turn is next) come with their cards.
- **The check ladder** (M6 14 after Checkup, M8 01 after every complete action: an attack,
  an Ability, a played card, a retreat, any action): `turn::next` runs it whenever no action
  is in progress, so never in the middle of one. Every Pokémon with damage at least its HP
  after modifiers (`continuous::hp`) is Knocked Out (`knockOut`: it and its attached cards to
  the discard pile), the turn player's first; each player takes the Prize cards owed
  (`takePrizes`: 1, 2 for a Pokémon ex, 3 for a Mega Pokémon ex; player 0 first), a player who
  took their last wins (`endGame`, both ways counted as in "The loop"), then promoting and "no
  Pokémon" as before. **Taking Prize cards** is a `TakePrizes` chance over the taker's whole
  prize set as the viewer knows it, rolled or called: the prizes' prints when the record
  knows them; for your face-down prizes in a record from your view, the unseen cards with
  the prize weights (as a draw from an unknown deck), the cards revealed to you as you take
  them (as the importer writes a prize the log names). When the record knows some of yours and
  not others, it is the weighted combination of the two (M9.2 01, `Session::prizes_known_in_part`): each split of the
  whole set, as likely as the prize weights and the known ones make it. Prizes the viewer can't know (the
  opponent's in a record from your view, the passive opponent's, those of a deck with no decklist) go to the hand
  as unknown instances without a pause; if the record knew some of them and not all are taken, any may be the ones that
  went, so it knows none of them from there (`conceal`). A take with one possible outcome doesn't pause either. A session the
  solver opens takes your own prizes unseen (`Session::take_prizes_unseen`: unknown
  instances, so they never count toward a goal). It takes face-down prizes first, so a
  prize set the record knows only in part works while the take needs no more prizes than
  are face down (the known ones stay in the prizes). A take that needs a prize the record
  knows still stops the session (`Unsupported`): moved to the hand it would stay known and
  could count, and turning it into an unknown card would add it back to the cards the
  deck could hold (a draw could then "find" it). The solver doesn't consider prize cards
  taken mid-turn (owner, 2026-12-11).
  For later, when it does (an Ability that Knocks Out mid-turn to take a prize that enables
  a line), the owner's rule (2026-12-11): known prizes, a random card from the known set;
  unknown prizes, a random card from the cards not seen, weighted as a draw from an unknown
  deck; a prize set known in part, the weighted combination of the two. The engine takes prizes so in a game that is
  played; the solver doesn't use it.
- Not yet: "before Knock Out" effects (M8, below).

### Knock Outs, prizes and attacks (M8)

Settled in the M8 grill (owner, 2026-12-10). M8 builds the rules layers card text needs,
before the big card-writing run, plus the DSL words of the cards already known to need them;
a gap found later is a word on a finished layer, never a missing layer (`ROADMAP.md`, M8).
Engine only: the this-turn and setup analyses don't read Knock Outs.

Built so far: when the check ladder runs, HP, taking Prize cards and the solver's rule
(M8 01, "Turns" above); the whole damage order and self-damage (M8 02, Modifiers below;
`engine/damage.rs`); the Knock Out queries and Prize-card modifiers (M8 03:
`queries::knocked_out_last_turn`, `knocked_out_by_attack_damage`, `continuous::prizes_owed`);
damage counters placed by an effect (M8 06); "is damaged by an attack" triggers (M8 08); an
attack's damage to Pokémon other than the Active (M6d 11, Damage to other Pokémon below).

- **When the check ladder runs**: after each complete action (an attack, an Ability, a
  played Trainer, a retreat) and after Checkup, never in the middle of one: a Pokémon that an
  Ability's damage counters bring to its HP is Knocked Out once the Ability has resolved.
  After an attack it runs before the turn ends: Knock Out, prizes, win check, the opponent's
  promote, then `endTurn` and Checkup. Live's logs agree (each "was Knocked Out!" follows the
  whole attack); its one known difference, a prize logged before its Knock Out, is the
  importer's (`docs/live-import.md`).
- **HP**: Knock Outs read HP after its modifiers (Checkup's too, which read printed HP
  until now). The placeholder Pokémon takes damage but its HP has no limit, so the passive
  opponent never loses it.
- **Taking Prize cards**: always chance over the player's whole prize set; cards in it known
  by inference are just part of that chance (the player picks a face-down card, never a known
  one). The outcome can be called like any chance. This replaces the `Unsupported` stop on
  taking known prizes.
- **Prizes owed**: read from the Pokémon as it was when Knocked Out: 1, 2 for a Pokémon ex, 3
  for a Mega Pokémon ex, changed by the Prize-card modifiers in force then (Lillie's Pearl
  counts though it goes to the discard pile with the Pokémon), each only when its own
  condition matches how the Pokémon was Knocked Out. Built (M8 03): every Pokémon the check
  ladder Knocks Out is read before any leaves play. "Takes 1 fewer" (Lillie's Pearl, a Tool)
  and "take 1 more" (Briar, a Supporter's "During this turn") both count; changes add up,
  not below 0. A "During this turn, …" step of a played card is in force for its player for
  the rest of the turn, whatever its kind, once the step has run (M8 12: see "Choose 1"
  modes).
- **"Knocked Out by damage from an attack"**: a Knock Out right after an `attack` action
  whose `damage` change hit that Pokémon (earlier damage counters on it don't matter). Not
  counters an attack's text placed, not Checkup, not an Ability. One query for every card
  that says it.
- **Non-flat damage**: one generic word works out step 1 of the damage order from the
  printed sign: "20×" is 20 × the count, "20+" the printed damage + 20 × the count, "150-"
  the printed damage − 20 × the count, not below 0. The count is an argument (Benched
  Pokémon, Energy attached, cards in hand, damage counters, Prize cards taken, coin heads).
  Coin flips that change the damage come before it (owner, 2026-11-29). Built (M8 04): the
  attack's first step, `damage_for_each(per, count)`, flips its coins (one `coinFlip` each)
  and places the damage itself, worked out from the sign, then the rest of the damage order
  (so Weakness doubles the worked-out base); the engine places no printed damage for that
  attack. An attack with damage other than a flat number is offered only with it. Counts so
  far: coin heads (n coins, or until tails), Prize cards your opponent has taken and cards in
  your hand; another
  count is a new arm.
- **Damage counters placed by an effect** skip the whole damage order (Weakness,
  Resistance, "prevent all damage") but not prevention of effects ("prevent all effects of
  attacks", Battle Cage's counters from attacks' and Abilities' effects). "In any way you
  like" is one `InPlay` pick per counter; their order doesn't matter. Built (M8 06):
  `Effect::Counters` (`damage_counters`, `damage_counters_for_each` with a count of non-flat
  damage that needs no coin flip) writes one `counters` change per Pokémon; "in any way you
  like" is one `InPlay` choice listing each Pokémon once per counter, min = max = the counters,
  so an answer says how many go on each. A Pokémon protected from them stays an option, and
  the counters put on it are stopped. In an attack, "prevent all effects of attacks" on the
  target stops them; Battle Cage's kind (counters on Benched Pokémon from effects of attacks
  and Abilities) is a modifier kind still to add with its card. A Knock Out they cause waits
  for the check ladder after the action; after an Ability or a Trainer the turn goes on.
- **Self-damage** ("This Pokémon also does 70 damage to itself") is damage from an attack,
  placed after the damage to the opponent, in the same damage order as any other damage the
  attack does (Damage to other Pokémon, next). When both Pokémon are Knocked Out, each player
  takes their prizes and the promote order is as above. Built (M8 02): a step of the attack's
  text (`self_damage(n)`, Hariyama's Wild Press), so after the damage to the opponent. An effect
  that changes the damage the Pokémon's attacks do changes it, unless it names the opponent's
  Pokémon; so does "takes less damage from attacks" on the attacker
  ([compendium 1822](https://compendium.pokegym.net/ruling/1822/), 2023-03-30;
  [995](https://compendium.pokegym.net/ruling/995/), 2011-11-17; until M6d 11 the engine left
  both out). Only a prevention that covers the Pokémon's own attacks stops it ("prevent all
  damage done to this Pokémon by attacks"), not one limited to "attacks from your opponent's
  Pokémon".
- **Damage to other Pokémon** ("This attack (also) does 30 damage to 1 of your opponent's Benched
  Pokémon", "… to each of your Benched Pokémon"): one step, `Effect::Damage` (`damage_to`), for
  every such attack. Its fields say whose Pokémon, where (the Bench, or anywhere in play), which of
  them (a filter, "that has any damage counters on it"), and how many the player chooses, or all of
  them; it is the attack's whole damage when the card prints none and on top of it otherwise. "Both
  yours and your opponent's" is two steps. Built (M6d 11):
  - **The damage order** is the one of all attack damage (`engine::damage::steps`, asked with the
    Pokémon hit): Weakness, Resistance and "isn't affected by any effects on your opponent's Active
    Pokémon" count only on the opponent's Active. An effect on the attacker changes it, unless it
    names whom the damage is done to ("to your opponent's Active Pokémon")
    ([437](https://compendium.pokegym.net/ruling/437/), 2011-12-15;
    [158](https://compendium.pokegym.net/ruling/158/), 2019-05-02;
    [2345](https://compendium.pokegym.net/ruling/2345/), 2026-05-21). Effects on the Pokémon hit
    and prevention apply wherever it is; "by attacks from your opponent's Pokémon" doesn't stop
    damage to the attacker's own side.
  - **All at once.** The step works out every amount before any lands, and Knock Outs wait for the
    check ladder after the attack, so an Ability that prevents damage still protects the others
    while its own Pokémon takes enough to be Knocked Out
    ([2160](https://compendium.pokegym.net/ruling/2160/), 2025-05-29).
  - **The choice** is one `InPlay` pick of that many different Pokémon, or of all of them when there
    are fewer (no ruling found; the attack does as much as it can). One whose damage is prevented
    may be chosen.
- **A look at the top cards of the deck** ("Look at the top 7 cards of your deck. You may reveal a
  Supporter card you find there and put it into your hand. Shuffle the other cards back into your
  deck"): one step, `Effect::Look` (`look_at_top`), for Abilities, attacks and Trainers. Its fields say how many
  cards, which may be taken, how few and how many, where they go (the hand, or onto
  the player's Pokémon), whether both players see them, and what becomes of the others. Built (M6d 13; onto
  Pokémon M6d 19):
  - **Which cards**: as a draw's: the known top cards, then the pool's (a `Cards` chance), then the known
    bottom ones. The unknown prizes count in that chance as in a draw's. A deck with fewer shows all it
    has ([1976](https://compendium.pokegym.net/ruling/1976/), Twilight Masquerade FAQ, 2024-05-23); with an
    empty one the look would do nothing. They wait among the player's pending cards.
  - **The choice** is a `Search` one among the cards seen that pass, by card. Of a kind the player may
    take none, as in a search ([903](https://compendium.pokegym.net/ruling/903/), 2008-05-08): only they
    see them. Of any kind they must take the number, or all there are
    ([968](https://compendium.pokegym.net/ruling/968/), 2013-08-15, of Computer Search), and "up to" is at
    least 1, in an attack too (`Count::fewest`; [2301](https://compendium.pokegym.net/ruling/2301/), 2026-02-19). With none that pass it
    isn't asked.
  - **The others** are shuffled in (the whole deck, also when every card was taken:
    [2377](https://compendium.pokegym.net/ruling/2377/), 2026-07-09), put on the bottom as one group in
    no known order (one card is in a known place), or discarded.
  - **Onto Pokémon** ("attach any number of Basic Energy cards you find there to your Pokémon in any way
    you like"): the cards taken wait beside the others, and each is attached as `attach` does it (all on
    one, one each, in any way), or to this Pokémon with no choice. Then the others go where the text says.
    No more may be taken than there is room for: one for each Pokémon when each gets one. With no Pokémon
    that may get one, the look would do nothing. It attaches from the deck, not from the hand
    (Metal Maker, TPCi, 2024-03-21, [1950](https://compendium.pokegym.net/ruling/1950/)).
  - **A card being played and the cards seen are both pending**: `Session::card_being_played` and
    `looked_at` tell them apart.
- **Cards leaving play** ("Put this Pokémon and all attached cards into your hand", "Discard 2 Energy
  from this Pokémon", "discard a Stadium in play"): one step, `Effect::Leave` (`leaves_play`), for
  Abilities, attacks and Trainers. Its fields say which cards (attached ones that pass a filter, whole
  Pokémon, or the Stadium), how many, from which Pokémon (this one, some the player chooses, or
  every one; whose, and where), and where they go (the hand, the discard pile, or the deck, then
  shuffled), each card its owner's. Built (M6d 12):
  - **After the damage**, whichever the text says first: the player chooses the Energy, does the
    damage, then discards ([2002](https://compendium.pokegym.net/ruling/2002/), 2024-07-11). The
    engine asks after the damage: nothing the damage does changes the choice.
    "Before doing damage, discard …" isn't built.
  - **How many.** "2 Energy" counts what each card provides there ("2 Energy cards", which counts
    cards, isn't built: [2340](https://compendium.pokegym.net/ruling/2340/), 2026-04-16); never more cards than the
    number ([2127](https://compendium.pokegym.net/ruling/2127/), 2025-03-27, of the Retreat Cost);
    with fewer there, all of them ([2031](https://compendium.pokegym.net/ruling/2031/), 2024-09-12).
    A Special Energy is of each type it provides
    ([1776](https://compendium.pokegym.net/ruling/1776/), 2022-10-13).
  - **What it was doing ends** when it leaves, as each effect is asked of what is in play. A Pokémon
    played again is a new one: it can't evolve that turn, and may use its "once during your turn"
    Ability, but not one limited by name
    ([72](https://compendium.pokegym.net/ruling/72/), 2020-08-13).
  - **The Active leaving** makes its player promote (above); a player with no Pokémon left loses.
  - In an attack, nothing leaves an opponent's Pokémon protected from the effects of attacks (Mist
    Energy).
  - As a cost of an Ability ("You must discard a … Energy from this Pokémon"), only cards attached
    to that Pokémon.
- **An attack's own damage rules** (**attack rules**), on the attack's script in its card file: "If …, this attack
  does nothing" (checked before any damage or text; no damage, no text, the turn still ends);
  "isn't affected by Weakness or Resistance" (skips steps 3–4); "isn't affected by any
  effects on your opponent's Active Pokémon" (steps 5 and 6 leave out every effect **on** that
  Pokémon, prevention included: its Ability, a Tool or Special Energy attached to it, an
  earlier attack's effect left on it; an effect held elsewhere still applies though it covers
  the Pokémon: the Stadium, another Pokémon's Ability, a card played this turn; Weakness and
  Resistance stay. [Compendium 2095](https://compendium.pokegym.net/ruling/2095/), 2025-01-16:
  Safeguard on the Active doesn't stop Demolish; [1877](https://compendium.pokegym.net/ruling/1877/),
  2023-08-31: an earlier attack's +90 on the Defending Pokémon doesn't count;
  [2214](https://compendium.pokegym.net/ruling/2214/), 2025-09-25: an effect on the attacker
  still does; [874](https://compendium.pokegym.net/ruling/874/): Weakness isn't such an
  effect. Built in M8 13 as "the Pokémon holds the effect"; an earlier attack's lasting effect
  is held by its Pokémon from M8 14, so it is left out too). Cosmic Beam's "Lunatone on your
  Bench" is `in_play_named("Lunatone").on_bench()`. Built (M8 05): the rules sit on the
  attack's script; "does nothing" is checked as the attack resolves, after Confusion's flip,
  and the attack is legal either way (a Can attack part reads only that).
- **A second attack** (Festival Lead: "this Pokémon may use an attack it has twice"): after
  the first attack and its check ladder, the turn doesn't end; `Attack` is offered again
  (any of its attacks, its cost met again by the Energy still attached, Confusion flipped
  again) beside `EndTurn`. Only attacks printed on the card, never one a Technical Machine
  gives ([compendium 1972](https://compendium.pokegym.net/ruling/1972/), 2024-05-23); no TM has
  a card file yet, so whoever writes the first one keeps this. A failed check on the first
  attack (Confusion, Sand Attack) doesn't stop the second
  ([2430](https://compendium.pokegym.net/ruling/2430/), 2026-07-30;
  [1588](https://compendium.pokegym.net/ruling/1588/), Barrage, 2021-08-26). After a Knock Out it waits for the opponent's promote; a won game
  ends it; a Pokémon no longer Active can't use it. Built (M8 07): a modifier on the holder,
  `attack_twice()`, here `.when(stadium_in_play("Festival Grounds"))` (a continuous effect's
  board condition, read for its holder's owner). After one attack this turn by a Pokémon
  still Active that it applies to, the turn's commands are its attacks and `EndTurn`; any
  other command is `AlreadyAttacked`, and after a second attack the turn ends. A Confusion
  tails still uses the first attack. Seaking PRE-21 first.
- **"Is damaged by an attack (even if this Pokémon is Knocked Out)"** triggers (Lucky
  Helmet, Handheld Fan, Spiky Energy): fire after the attack's damage, before the check
  ladder removes the Pokémon. "When this Pokémon is Knocked Out" and "before Knock Out" wait
  until a played card needs them. Built (M8 08): a Tool's or Special Energy's
  `when_damaged_by_an_attack` fires after an `attack` action whose `damage` change (more than
  0) hit the Pokémon it's attached to while that Pokémon was its owner's Active (read from
  the record folded to just before the attack). It resolves as the triggers below: one
  `trigger` action of the card, its owner its controller, before the check ladder, skipped
  when its script would do nothing; as Live logs it ("Spiky Energy was activated." after
  the attack, its text included). "The Attacking Pokémon" is the Pokémon that used the
  attack, wherever it is now. The Knock Out query looks past these `trigger`s to the attack.
  Spiky Energy first.
- **The solver never counts prize cards toward a goal** (owner, 2026-12-10): a line whose
  attack or played card Knocks Out a Pokémon is valued as usual, the prize cards it takes
  never helping the goal, so its odds can only come out low.

Build order: the M8 tickets, each ending with its first card's file.

## Effect kinds

1. **One-shot**: Trainers, attack effects, on-play effects. A script of steps that pauses at
   choices and chance.
2. **Activated**: Abilities ("once during your turn"). A legal command while its condition
   query holds.
3. **Triggered**: "when you play this Pokémon from your hand onto your Bench", "when this
   Pokémon is Knocked Out", between turns. Fire on matching changes; when one player
   controls several at once, they choose the order (a choice). Cards underneath an evolved
   Pokémon never trigger; a trigger works from the hand, deck or discard only if its text
   says so.
4. **Continuous**: Tool +HP, Stadium rules, cost changes, "can't be affected by…". Never
   stored; worked out as queries over the table each time they matter (see **Modifiers**).
5. **Replacement / prevention**: "prevent all damage…", "instead of…". Hooks at fixed steps of
   the damage pipeline (below) and of a few other events (Knock Out, discard, moving a
   card: "put it into your hand instead of the discard pile").

**Where an effect's code is** (M8 32). `Effect` in `solver/src/engine/effect.rs` is the list of what a script's
step can be. Everything the engine does for one is in its own file, named after it, in
`engine/effect/` (`Effect::DrawFor`: `draw_for.rs`), as a `Handler`: whether it would do nothing, how it runs, how
it goes on after a choice (`resume`, and a `NextStep` for each later step), and which values aren't built
yet. A type only that effect uses is there too. A **new effect** is a new file, its entry in `Effect`, and its line in
`handler`, the one match that hands an effect to its file (with the file's `mod` line); it doesn't compile
without them. An effect's file never uses another effect's file: what two or more use is in
`engine/effect/shared/`, in a file named for what it does (`pokemon.rs`, `attaching.rs`, `deck_search.rs`), and
counts, filters and conditions are always there. Whether a card, an Ability or the Stadium can be played or used, and the
steps of its script, is `engine/playing.rs`. What a lasting effect does once it is in force is with the
query that reads it (`continuous.rs`, `lockout.rs`).

### Trigger points

What a triggered or replacement effect can hook, as a checklist for the DSL:
- **Around a command**: before, during and after playing a Trainer (with an "attempt" step
  before, where it can be stopped), using an Ability, attacking, attaching Energy,
  evolving, retreating, using a Special Energy, and taking a Prize card.
- **Turn phases**: start of turn (before the draw, the draw, after the draw), end of turn,
  Checkup.
- **Changes on the table**: a Pokémon comes into play (built: put onto a Bench,
  `Trigger::PutOntoBench`, "Triggers" above); moves within play (switch, retreat,
  promote); leaves play (Knocked Out, back to the hand or deck, discarded). These three are
  different events: moving within play never fires "leaves play". Also: cards discarded,
  damage taken, a Pokémon evolves or devolves, a card is revealed.

### Modifiers

Continuous effects come in a closed list of kinds, each changing one value: damage done,
damage taken, attack cost, Retreat Cost, HP, type, Weakness and Resistance, Prize cards
given up, turn limits, and where a moved card goes. Each modifier either **changes** the value
(+/−), **sets** it, or **ignores** something ("ignore Resistance"). When several apply:
- A **set** beats changes ("no Retreat Cost" wins over "+1"). Values never go below 0.
- **Damage**, in the rulebook's order (Live matches it):
  1. Base damage, with the attack's own text ("+30 for each…").
  2. Effects on the attacking Pokémon ("during your next turn, this Pokémon's attacks do 40
     more damage"; this turn's "During this turn" boosts of played cards): sets, then reductions, then boosts; not below 0.
  3. Weakness (×2), then 4. Resistance (−30). Attack effects can ignore either.
  5. Effects on the Defending Pokémon ("takes 30 less damage"): boosts, then reductions,
     then sets. "This attack's damage isn't affected by any effects on your opponent's
     Active Pokémon" leaves out the effects on that Pokémon here and in step 6, not Weakness
     (see the attack rules).
  6. Prevention ("prevent all damage done to this Pokémon by attacks") last, then 0 or less
     means no damage counters.
  Built in M8 02 (`engine/damage.rs`): each step reads the modifiers in force; within a step
  several sets give the lowest; a value never goes below 0 at any point. Weakness and
  Resistance are the printed ones unless a modifier changes them (the first in force wins,
  the Stadium's, then the Pokémon's). "Prevent all effects of attacks used by your
  opponent's Pokémon" (Mist Energy) stops an attack's Special Condition on the Pokémon and a
  lockout on it as the Defending Pokémon, judged on the board as the attack was used, so a
  prevention attached later doesn't remove the lockout; damage isn't an effect.
  Damage counters placed by an effect ("put 6 damage counters") skip all of this.

### Turn limits

"One Supporter per turn", one manual Energy attachment, one retreat, a Bench of 5 and one Tool
per Pokémon are **limits**: a query that starts at the rule's number and that modifiers can
change or set (Area Zero Underdepths raises the Bench to 8). The count so far comes from
the history. "Take another turn" belongs to the same family.

### Continuous effects, Provides, restrictions, lockouts (M6b)

Owner grill, 2026-12-05 (`docs/solver.md`, "Can attack goal").

- **Provides.** What an attached Energy card provides is a query, `energy_provided(card,
  pokémon)`: a list of **units**, each a set of types it can pay (Basic Fighting Energy:
  {Fighting}; Mist Energy: {Colorless}; an "every type" card: all types). Conditions come from
  the card file (what it's attached to, what else is attached). Never stored. An attack's cost
  is met by a matching of units to symbols (typed symbols first, {C} by any unit left). A
  Retreat Cost is paid by discarding Energy cards whose units add up to at least the cost; the
  `RetreatCost` choice offers only **minimal** sets (no card could be left out and still
  cover it): cost 1 with a 2-unit Energy and a Basic attached, either one, never both. The
  Energy attached goal part counts units that can pay a type (a Colorless-only unit counts for
  no type; an "every type" unit for each, but once when the part asks several types); **Any** counts Energy cards. M8's "for each Energy
  attached" reads the same query. Built in M6b 01: a Special Energy's card file says what it provides
  (`energy: provides(Colorless)`, with `.when(filter)` for a condition on the Pokémon's top
  card; no file, nothing), and the solver's ceiling reads the most a card may provide anywhere
  (`cards::energy_may_provide`), so it never falls short.
- **One declaration.** A Tool, a Special Energy, an Ability or a Stadium states each continuous
  effect in its card file as a **modifier** or a **restriction** with: a **source** (attached
  to a Pokémon, the Ability of a Pokémon in play, the Stadium in play), a **target** by role
  (the holder, your Pokémon, the opponent's Active, each Tera Pokémon in play; M8 adds the
  attacker and the Defending Pokémon), a **condition** ("has a Tool attached", "no Rule Box",
  "has Energy attached") and a **kind**. Each value's query collects the effects that apply.
  An Ability's effects apply only while its Pokémon has the Ability (after removal, below).
  Built in M6b 02 (`engine/continuous.rs`): a card file declares `ContinuousEffect`s (kind a
  modifier or, from M6b 04, a restriction) as `tool: …`,
  `stadium: …`, `energy: …, continuous: …` or a Pokémon's `continuous: …` (its Ability; one
  marked `.of_attack("…")` is that attack's own), and `card!` sets the source from where.
  Targets are roles relative to the source's owner (the holder, your Pokémon, the opponent's
  Active, each Pokémon in play), narrowed by a filter on the target's top card
  (`.that(pokemon().tera())`) and, from M6b 04, by where it is in play (`.that_is(…)`: has
  Energy attached); the condition is a filter on the holder's top card (`.when_holder(…)`)
  and, from M6b 04, where the holder is in play (`.while_holder(…)`: in the Active Spot, has a
  Tool attached); a Stadium is on no Pokémon, so a condition there never holds. The
  queries read every Stadium in play, then both players' Pokémon in play: the top card's
  Ability and attack modifiers, and each attached Tool's and Energy's, less the effects of an
  Ability that was removed (M6b 04).
- **Kinds built in M6b**: attack cost, Retreat Cost, restrictions. **Declared from M6b,
  applied in M8**: HP (M8 01); damage done (step 2), damage taken (step 5), prevention (step
  6), Weakness and Resistance (M8 02); Prize cards (later in M8). Brave Bangle (holder has no Rule Box, target the
  opponent's Active ex, damage done by the holder's attacks to it; card file M6b 03, with the
  `.ex()` filter) and Fairy Zone (Weakness of the opponent's Dragon
  Pokémon) fit as written, so M8 applies kinds card files already declare and never reopens
  them. Checkup Knock Outs read printed HP until then.
- **Cost modifiers** (attack cost and Retreat Cost): a **set** wins over changes; then
  **additions** (Nighttime Mine: +{C} for each Tera Pokémon's attacks, both players'); then
  **reductions**, removing {C} unless the text names a type; a reduction with nothing left to
  remove does nothing, and no symbol goes below 0. An attack's own "costs {C} less for each…"
  is a modifier whose source is the attack. Air Balloon: Retreat Cost {C}{C} less. Several
  sets (no card yet): the one with the fewest symbols. A Retreat Cost is all {C}, so it's a
  count. Built in M6b 02 (`continuous::attack_cost`, `continuous::retreat_cost`,
  `modified_cost`): Nighttime Mine ASC-197 and Air Balloon ASC-181 have card files.
- **Restrictions** make a command illegal (a reason of its own), never change a value: "has no
  Abilities" (Flutter Mane PRE-43: the opponent's Active, except Midnight Fluttering), "lose
  any Ability that requires the Pokémon to Knock Out itself" (Psyduck ASC-39's Damp, by DSL
  word on the Ability's script), "can't play ACE SPEC cards" (Genesect SFA-40 with a Tool
  attached), "can't be affected by Special Conditions" (Festival Grounds: a Pokémon with any
  Energy attached recovers from all of them and can't get one). **Ability removal** is worked
  out first: an Ability that removes Abilities works unless removed by another that works.
  Your Active Flutter Mane facing their Active Psyduck: Psyduck has no Abilities, so Damp stops.
  Their Active Flutter Mane removes your Active's Abilities. Two removers that would remove
  each other: `Unsupported`, never a guess.
  Built in M6b 04 (`continuous::ability_removal`, the restriction words in `dsl.rs`): removal
  is the grounded fixpoint over the Ability removers in play (a remover works when every
  remover that would remove it doesn't; it doesn't when one that works would); any remover
  left undecided is a cycle, and the session stops with `Unsupported` when it would pause for
  commands. Damp's restriction removes only Abilities whose card file marks them
  `.knocks_out_itself()`. A target may also be a player (`.to(your_opponent())`). Reasons:
  `AbilitiesRemoved` ("has no Abilities"), `KnockOutAbilityLost` (Damp), `AceSpecRestricted`
  (an ACE SPEC card, `aceSpec` in `cards.json`). Festival Grounds has no reason: a protected
  Pokémon's Special Conditions are removed at the end of whichever action made the
  restriction apply (the Stadium's `playCard`, an `attachEnergy`), as `condition` changes in
  that action, and a Special Condition put on it writes nothing. "Confused Pokémon don't recover from that Special
  Condition when they evolve or devolve" (Dizzying Valley PFL-88, `keeps_when_evolving(Confused)`) has no reason either: the
  fold ends every Special Condition of a Pokémon that gets or loses a card of its stack, and the engine writes a `condition` change that adds
  Confused again in the same action (`Session::change`), so evolving by an effect and devolving do too. The import of a
  Live log doesn't keep it yet: it writes an evolution without the engine. Card files: Flutter Mane
  PRE-43, Psyduck ASC-39, Genesect SFA-40, Festival Grounds PRE-108,
  Tool Scrapper ASC-212 (`leaves_play`: a `Discard` choice of the Tools on both sides' Pokémon,
  each to its owner's discard pile).
- **Lockouts** are lasting effects from an attack, read from the history (the turn and its
  boundary, "The turn and when effects end"): "during your next turn, this Pokémon can't use
  Mega Brave" (Mega Lucario ex ASC-113, Riolu ASC-112) and the opponent's ("the Defending
  Pokémon can't attack / retreat during your opponent's next turn", "can't play Items"), when
  that card has a card file. A lockout on a Pokémon ends when it moves to the Bench or evolves
  (Mega Brave again after Switch and back; Riolu evolved is free).
  Built in M6b 05 (`engine/lockout.rs`): an attack's script states a lockout as a step that
  does nothing as it runs (`this_pokemon_cant_use_next_turn("…")`,
  `defending_cant_attack_next_turn()`, `defending_cant_retreat_next_turn()`,
  `opponent_cant_play_items_next_turn()`); only a step the attack always runs counts (not
  under a condition or a coin flip). The Lockouts query reads the player's own attack of
  global turn t−2 and the opponent's of t−1 from the history, with the attacking Pokémon's
  top card then, and keeps a lockout on a Pokémon while it has stayed in the Active Spot since
  the attack (no switch of its owner's Active, no card put onto it, no card of it moved): so
  devolving ends it too, as it ends Special Conditions. "The Defending Pokémon" is the locked
  player's Active, if it has stayed there since. Reasons: `AttackLockedOut`,
  `RetreatLockedOut` (switching by an effect stays legal), `ItemsLockedOut` (Item cards only:
  Pokémon Tools aren't Items). An opponent's attack with no card file has no script, so no
  lockout. The solver's Can attack reads it (`attack_ready`), and the position key holds the
  lockouts in force. Card files: Riolu ASC-112, Mega Lucario ex ASC-113 (Mega Brave),
  test-only Clinging Test Pokémon (the opponent's three).
- **What evolving does for a retreat** (#323, `Session::evolving_helps_retreat`): whether the Active could retreat with a card put
  on top of it when it can't as it is, or for less. The card may be anywhere, in the deck too. The engine puts a
  new card of that print on the Active on a copy, by the same code as the turn's own evolving, and compares the two boards: what stops
  a retreat whatever the cost (the check `Command::Retreat` makes), the Retreat Cost, the fewest attached Energy cards
  that pay it, and effects that make it cost more, also where another hides that now ("no Retreat Cost" over "{C} more"). Each is compared on its
  own, since the others may still change this turn.
- **Lasting effects of attacks** (M8 14): "During your opponent's next turn, prevent all
  damage done to this Pokémon by attacks", "… this Pokémon takes 30 less damage", "during your
  next turn, the Defending Pokémon takes 30 more damage", and any other continuous effect an
  attack leaves for a later turn. The card file wraps a continuous effect it already has
  (a modifier or a restriction, its target relative to the holder as a Tool's is) and names
  its holder and turn: `during_opponents_next_turn(effect)` or `during_your_next_turn(effect)`,
  held by this Pokémon, or with `.on_the_defending_pokemon()` by the Defending Pokémon
  (`Effect::Lasting`, `Source::LeftByAttack`). As its step runs it writes a `choose` change
  into the attack, `what: "duringNextTurn"`, `value` its place among the attack's lasting
  effects (script order, modes, heads and conditions included), so it is in force only when
  its step ran: a coin flip's heads, the mode chosen, a condition as checked. On the
  Defending Pokémon the step writes nothing when the effects of attacks done to it are
  prevented then (Mist Energy). `continuous::left_by_attacks` is one more source in
  `placed()`, beside `this_turn()`: from each attack one or two global turns back, each
  marked effect whose turn is now (the opponent's next turn: one back; your next turn: two
  back) and whose holder has stayed in the Active Spot since the attack (as lockouts: leaving
  play, moving to the Bench, evolving or devolving end it). "This Pokémon" is the Pokémon
  that attacked; "the Defending Pokémon" its opponent's Active now, if that has stayed Active
  since. The holder owns it, as a Tool attached to it, so every query reads it as an effect
  on that Pokémon: the damage order, costs, HP, restrictions, and an attack "not affected by
  any effects on your opponent's Active Pokémon" leaves it out (compendium 2095, 1877). A
  remover of Abilities that isn't an Ability's (a lasting "has no Abilities") always works:
  nothing can remove it. A record without the mark (a Live import) has none in force. The
  position key holds the lasting effects each Pokémon holds (a switch can end one during the
  turn). Test-only Lasting Test Pokémon. Lockouts stay their own kind: "can't" effects that
  are no continuous effect.
- **The opponent's board.** From a replay node, restrictions and modifiers come from the
  opponent's real public board (their Active, Tools, Stadium, last attack); their unknown hand
  is never read. From a decklist or the setup horizons the placeholder has no effects.
- **Attaching by an effect** is one step, `Effect::Attach` (`attach`), wherever the cards come from
  (`AttachFrom`): which cards, how many, which of the player's Pokémon may get them, and all on one, one
  each or in any way. Built from the discard pile, from the deck, and from another of the player's Pokémon ("Move a
  Basic Energy from 1 of your Pokémon to another of your Pokémon", Energy Switch: one card so far). A card
  never goes onto the Pokémon it is on already: moving is to a different Pokémon
  ([2400](https://compendium.pokegym.net/ruling/2400/), 2026-07-16). Moving isn't attaching to an effect
  that asks for that ([1653](https://compendium.pokegym.net/ruling/1653/), 2022-02-24). The record has the
  same `move` onto the Pokémon for each; where the card came from is the state before it.
  - **From the deck** it is a search (`SearchDeck`, `SearchFound`, as `Effect::Search`): it may find fewer than the
    text allows, or none, and does nothing only with an empty deck, or with no Pokémon that may get a card
    while none goes into the hand. The cards found wait in the pending area, then each goes to one place:
    first `to_hand` of them into the hand (Crispin: a choice of which, only when more are found; the only one
    found goes into the hand, [2027](https://compendium.pokegym.net/ruling/2027/), 2024-09-12), then the others onto
    the Pokémon. "Of different types" lists the sets the search may take (`Choice::only`). With one card
    each, the Pokémon are chosen before the deck is seen ("Choose up to 2 of your Darkness Pokémon. For each of
    those Pokémon, search your deck", Janine's Secret Art). "If you attached Energy to your Active Pokémon in
    this way" reads this action's `move`s onto the Pokémon now Active.
- **Attach trigger.** "When you attach this card from your hand to a Pokémon": fires only on
  the `attachEnergy` command, never on an attachment by an effect. Its changes go inside that
  `attachEnergy` action, as a played card's script sits inside its `playCard`; a choice
  (Telepathic Psychic Energy's "up to 2") pauses inside it. Enriching Energy draws 4. "To a
  Psychic Pokémon" reads the Pokémon's top card after the attachment; onto another, nothing
  fires. It isn't a card played: the attachment is legal whatever the trigger would do. The
  trigger takes the "would do nothing" check of cards and Abilities (owner ruling, M6b 16):
  when what both players can see shows every step would do nothing, it doesn't run at all.
  Telepathic onto a Psychic Pokémon with a full Bench, or with an empty deck, attaches with
  no search and no shuffle, so the known deck top and bottom stay; with Bench room and cards
  in the deck it searches (it may find nothing: the deck is hidden) and shuffles.
- **"Choose 1" modes**: a card file offers its modes as a choice (Kieran: switch, or +30
  damage this turn to the opponent's Active ex and V, the latter applied in M8). A mode that
  would do nothing, from what both players can see, isn't offered (the card rule on effects
  that would do nothing): Kieran with an empty Bench offers only the damage mode, which then
  just runs; the card would do nothing only when every mode would. The solver's facts read
  each mode as its own effects. Built in M6b 07 (`choose_one`). A "During this turn, …"
  continuous effect from a played card (`during_this_turn`, `Source::ThisTurn`) is in force
  for its player for the rest of the turn once its step runs, wherever the step sits: always
  (Briar, M8 03), in the mode chosen (Kieran's damage mode), on a coin flip's heads, or under
  a condition that held when it was checked (a later change of the board doesn't turn it on
  or off). As the step runs it writes a `choose` change, `what: "duringThisTurn"`, `value`
  its place among the card file's "During this turn" effects (script order, modes, heads and
  conditions included); `continuous::this_turn` reads those marks from this turn's `playCard`
  actions, the same for every card (M8 12). It is the one rule for these effects: "During
  this turn, your Pokémon's attacks do 30 more damage to your opponent's Active Pokémon" (the
  test-only Damage Item, Premium Power Pro's shape) is `during_this_turn(damage_done(30)
  .to(opponents_active()))`, damage step 2 like any damage done (M8 15). So every Trainer's "During this turn" effect
  counts as applied for support as its kind is; one in a Pokémon's script (an attack or
  Ability) isn't read yet. A record without the mark (a Live import) has none in force.

### The turn and when effects end

A turn ends in this order:
1. "At the end of your turn" effects.
2. **Pokémon Checkup**: Special Conditions in the rulebook's order (Poisoned, Burned, Asleep,
   Paralyzed) as one block, plus any Ability or Trainer effect that happens during Checkup
   ("between turns"). The player whose turn is next decides the order of those effects
   around the Special Conditions block (a choice), but the block is never split.
3. Knock Outs from Checkup are checked after all of it (the check ladder).
4. The next player's turn: before the draw, the draw, after the draw.

An effect with a duration ("during your opponent's next turn", "until the end of your next
turn") ends at a named boundary: the end of a given turn, **before** or **after** its
Checkup. These are queries over the history (the spec's state and query registry), and each one
names its boundary. Live distinguishes 9 such end points.

### Pokémon in play

A Pokémon in play has one identity that survives evolving and devolving. Its Energy, Tools,
damage and effects stay with it. Each lasting effect on a Pokémon names what ends it (it
leaves play; it evolves; it moves to the Bench). Rules that end things:
- Evolving, devolving (owner, 2026-12-04) or moving to the Bench removes all Special Conditions (a card effect can say
  otherwise).
- Leaving play ends every effect on that Pokémon.
- Moving within play ends only effects whose text says so ("as long as this Pokémon is
  your Active Pokémon").

### Copied attacks

Metronome, Foul Play and Technical Machines run another card's attack steps with the
using Pokémon as the attacker. Attack effects are plain step data, so a card file can
point at another card's attack.

### Cross-check with PTCG Live

The outline above comes from the rulebook. It was cross-checked on 2026-11-28 against how
PTCG Live 1.44.0 plays (trigger timing, simultaneous triggers, order of continuous and
replacement effects) and, where the rulebook is silent, follows Live. Notes are in our own
words. Where Live differs from the rulebook, the row is in `docs/live-differences.md`.

### Playing a card whose effect would do nothing

Owner ruling: a card can't be played when
- the card's text sets a condition for playing it that isn't met (Ultra Ball needs 2
  other cards to discard), or
- what **both players can see** shows its effect would do nothing (Buddy-Buddy Poffin with
  a full Bench).

What only hidden cards could tell never stops a card: Poké Pad can be played with no
Pokémon left in the deck, because no player can see that from the table. So the check
reads only public information, never the deck's contents or the prizes; each rejection has
its reason (`ConditionNotMet`, from a card's `only_if` cost, M4 05; `WouldHaveNoEffect`,
M4 06, when every step of the card's effect would do nothing: a search of an empty deck or
onto a full Bench, a switch with an empty Bench; the shuffle that follows a search isn't
an effect of its own). Live has an event for an action that
"fizzled".

An empty deck is public (both players see its count), so a card whose effect searches or
looks at the deck can't be played when the deck is empty: Ultra Ball and Poké Pad give
`WouldHaveNoEffect` with 0 cards in the deck (owner, 2026-11-28; confirmed 2026-11-29).

## Card files

One Rust file per card under `solver/src/cards/<set>/`, keyed by the card's display print,
with the effect in a declarative DSL, any one-off hook, and its tests:

```rust
// Ultra Ball (30C-128): "You can use this card only if you discard 2 other cards from your
// hand. Search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle
// your deck."
card! {
    name: "Ultra Ball",
    print: "30C-128",
    review: Draft,
    item: only_if(discard(Hand, 2))
        .then(search(Deck, pokemon(), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}
#[cfg(test)] mod tests { #[test] fn discards_the_2_chosen_cards_then_… () { … } }
```

The DSL (`solver/src/cards/dsl.rs`) is a handful of plain functions that build the engine's
step data (`engine::Effect`), so a half-run effect stays cloneable. **Each word is documented
in its doc comment in `dsl.rs` (the card text it means, its choices, the changes it writes,
when it would do nothing or can't be played) and in one row of the table in the card-file
skill (`.claude/skills/card-file/SKILL.md`, section 5). Not here.** This section keeps the
general rules:
- A **script** is steps run in order, joined with `.then(…)`. `only_if(step)` marks a
  **cost**: the card's text makes it a condition of playing the card, so the check fails
  with `ConditionNotMet` when it can't be paid, and doing it is part of playing the card.
  `provided(condition)` is a condition of playing it, checked first (`ConditionNotMet`).
- A Supporter's card file says `supporter: …` instead of `item: …`; a Pokémon's activated
  Ability says `ability: …`. The card rule above applies to Abilities too, activated and
  triggered: one that would do nothing can't be used or isn't offered (Dudunsparce's Run Away
  Draw with an empty deck). So does an Energy's attach trigger: one that would do nothing
  doesn't run (the attachment still happens).
- **A step the player may leave** ("You may …. If you do, …", `you_may`, #310) is a "Choose 1" of one mode
  that may be declined, in a Trainer, an Ability or an attack. It is asked as the step is reached, and only
  when the optional step would do something then; the rest of the mode runs only with it. Taken, it does as much
  as it can: Torrential Pump with 2 Energy attached shuffles in both and does its 120
  ([TPCi Rules Team, 2024-09-12](https://compendium.pokegym.net/ruling/2031/)).
- **Attack effects**: a Pokémon's card file gives each attack with text by its printed name,
  `attack "Poison Jab": script` (after its `ability:`, if it has one; a test checks the name
  is one of the card's attacks). The engine places the attack's damage first, then runs the
  script's steps in the `attack` action; an attack's script has no costs or "would do
  nothing" check (an attack is legal whatever its effect does). Copied attacks and damage
  modifiers will use the same script, looked up by card and name.
  **Coin flips in an attack** (owner, 2026-11-29): a flip that changes the attack's damage
  ("If heads, this attack does 30 more damage", "If tails, this attack does nothing") comes
  before the damage; a flip for a side effect ("If heads, … is now Paralyzed") stays after
  it, as Zeraora's Shocking Knuckle does. Confusion's flip comes before the attack. Built
  for non-flat damage (M8 04): the flips are part of `damage_for_each`, before its damage.
- A word kept out of the solver's line rules until a rule reads it is "not considered"
  (`rules::classified`; the solver reads every word through `solver/facts.rs`).
- The deck's search, draws and shuffles follow the rules below for a deck the session doesn't
  fully know. When the session knows the deck's pool (an all-seeing game, a player-view
  record with all six prizes filled in, or any search after one that settled it), nothing is
  random: a search's choice is among the pool, never a prized copy.
- **Unknown prizes** (M4 18, owner 2026-11-28). When the session doesn't know the pool (a
  player-view record with prizes not filled in, as projection or a Live import gives), the
  search starts with a `Prizes` chance: which `count` of the player's **unseen** cards (the
  `unseen` query: the decklist less every known card of theirs, in any zone) aren't in the
  deck. They are the unknown prizes (and any other unknown card of theirs outside the deck,
  such as a hand the Live log never listed). It is rolled or called like any chance:
  - **Before the first search**: the rest of the unseen cards are the deck, the
    `lookAtDeck` carries those `contents`, and the choice is among them. From then on the
    pool is known, so later searches are plain choices. `Chance::probability(outcome)` is
    the outcome's chance over the unseen cards (hypergeometric: the ways to pick each
    print's copies over C(unseen, count)); an outcome the unseen cards can't give is
    `NotPossible`. The solver plays from what the player knew: before their first search
    (`has_seen_deck`) that is no prize at all, even ones filled in later, so it runs on a
    record whose prizes are unknown there. Explore's `assume()`, which skipped this chance
    by assuming the prizes weren't the cards searched for, was removed with Explore
    (owner, 2026-11-30): before the first search the player didn't know their prizes, so
    assuming would overstate the odds.
  - **After the first search** (owner, 2026-11-29): once the player has seen their deck
    (`has_seen_deck`) but the record still doesn't know its pool (a Live import whose log
    didn't list the search's contents), the engine itself makes
    that assumption: no `Prizes` chance, the choice is among every unseen card that passes
    the filter, and the `lookAtDeck` has no `contents`. Each part of the search finds at most
    the cards left in the deck (M6a 20): with 1 card left and 7 unseen, Poffin's "up to 2"
    takes 1, and once a part empties the deck a later part (Hilda's Energy search) finds
    nothing, with no choice; the shuffle still happens. Which part takes the last cards is
    the player's pick (owner, 2026-12-07; the line rules compare them, `docs/solver.md`,
    "Searches sharing a deck"). Before the first search the chance
    stays, since the solver needs it.
  - **Known top and bottom cards** (owner, 2026-12-07; M6a 21): a whole-deck search ends
    with a shuffle, so the deck's known top and bottom cards rejoin the pool as the player
    looks (the fold does it at `lookAtDeck`), prints counted, and the search finds them.
    "The unseen cards less those outside the deck" leaves them out, since they're known
    instances until then: the search adds their prints to that deck (the `lookAtDeck`'s
    `contents` and the choice's pool). They aren't unseen, so the `Prizes` chance never
    prizes them. With only known cards left in the deck (an empty pool) every unseen card
    is outside it: no chance, and the search finds among the known cards alone. After the
    search they're seen cards in the pool: later draws count them in Known in your deck,
    with the unnamed prizes still beside them. A look at the top N isn't a whole-deck
    search and leaves them where they are (below).
  With no unknown card outside the deck (prizes unknown once, all taken since) the unseen
  cards are the pool and there is no chance. A search of a deck whose decklist the session
  doesn't know (the opponent's, in a player-view record) stops with
  `EngineError::Unsupported`.
  The prizes are picked only from **Not seen yet** (M5 02's `own_deck`): a card known to be
  in the deck (shuffled back from the hand, the rest of a Ruler's Roar) can't be a prize, so
  an outcome that prizes it is `NotPossible` (owner, 2026-11-30; M6 ticket 01).
- **Draws from an unknown deck** (owner, grill 2026-11-30; M6 ticket 01). The solver plays
  turns from the turn player's view, where their deck's contents often aren't known. A draw
  from the player's own deck, when the session knows their decklist but not the deck's
  contents, is a `Cards` chance over **only the cards drawn**. The prizes are never rolled
  as a hidden step first: later decisions would depend on something the player couldn't
  see. The odds are from what the player knew at that node:
  - With no card of theirs seen going back into the deck since the setup, every unseen card
    is equally likely (4 unseen copies, 41 in deck and 6 prizes: 4/47).
  - Once one has, the prizes' weights below ("Exact after seen cards go back in", M6 30),
    so cards seen going back in come out likelier. (M6 01 used a lower bound here: Known
    in your deck 1/D each, the rest of Not seen yet sharing the other places evenly.)
  - After the first search with prizes the record never names (a Live import with the prize
    question skipped), the unnamed prizes count as **in the deck** (owner, 2026-11-30): the
    player knew them, so they never lower the odds of a line. The solver's deck is every
    unseen card (decklist − cards seen, D + k cards for k unnamed prizes), the k prizes are
    blanks that match nothing, a search can find any unseen card, and a draw takes each
    unseen copy at 1/(D + k). Deck-out still goes by the real deck count D: the k prizes
    count for odds only (owner, 2026-11-30). The results say so: "Includes 2 prizes the log doesn't name:
    the odds count them as in your deck." Before the first search nothing changes: the
    player really didn't know their prizes, so the search's `Prizes` chance stays.
  - **Exact after seen cards go back in** (owner, grill 2026-12-02; M6 ticket 30). The rule:
    the prizes were dealt at random from the deck after the opening hand and mulligans; a
    card of theirs the player saw after that isn't a prize; a card they saw go back into the
    deck is in it. A draw's odds are Bayes over where the prizes may be, given only what the
    player saw. The lower bound above (drawing a print that's also Known in your deck
    forgets which copy it was) is wrong both ways once a seen card is back in the deck: one
    seen Makuhita shuffled back by Lillie's Determination, one never seen (47 unseen, 6
    prizes), a Makuhita drawn: the other is prized 6/88 (6.8%) of the time, not 6/47. So the
    engine keeps the player's **prize splits** (how many of each print are prized), each
    with a weight, and each draw reweighs them by how likely the drawn prints were under
    each split and takes them out of the deck. A draw tells the engine the prints, never
    which copy, exactly what the player sees: it's one outcome, so no later decision can
    depend on the copy. The weights stay even (the uniform split above) until a seen card
    goes back in, and only prints seen going back in can become uneven, so there are few.
    A deck search still settles the prizes. Position keys include the weights. The
    knowledge lists (`own_deck`: Known in your deck, Not seen yet) stay as they are, the
    certain view the board shows; the weights only feed the chances. Built: the knowledge
    walk keeps the weights (`game::knowledge::PrizeWeights`, registry row "Prize weights") for
    each print seen going in; a chance's `UnknownDeck` carries them with the unknown prize
    count, its pool being the deck and the prizes together, and a draw's or a split's chance
    is a product over prints (a polynomial in the prizes). The first search's `Prizes` chance
    carries them too once any print is listed; with none it stays every set equally likely.
    A prize taken and seen before the first search reweighs its print by how many were
    prized. Checked against a brute-force deal of a small deck (`engine/exact_draws.rs`).
  - Out of scope until a card needs it: a card that moves cards into or out of the prizes
    unseen, the only face-down pile (Redeemable Ticket: the prizes to the bottom of the
    deck, the top cards as new prizes). Today's rules assume the prizes are one deal at
    setup; such a card needs its own handling (and turns the solver's ceiling off while it
    can be played) when its card file is written.
  - Known top and bottom cards come first and last as above; only the pool's part is the
    chance. A whole-deck search returns them to the pool (M6a 21), and from then on a draw
    counts them in Known in your deck, the unnamed prizes still outside the real deck. The opponent's draws (no decklist) stay unknown instances with no pause.
  - A new game from a decklist alone can start in the player's view: the opening hand and
    mulligan redraws are this chance, and the prizes are dealt face down with no chance
    step until a search.
- `card!` expands to a `def()` with the card's name, display print, review status and
  effect; `solver/src/cards/mod.rs` lists every card file and looks them up by display
  print. A test checks each print is a display print in `cards.json` with that name.
- Card-file tests use `cards::testing`: a board against the passive opponent built from
  called outcomes (hand, Bench, prizes, the draw for turn), then the card is played and
  its choices and changes asserted.

- **Vanilla** cards (no text beyond cost and damage; 1,009 of the 2,827 attacks in
  `cards.json`), Basic Energy, and attack text that exactly matches an approved **template**
  get no hand-written file: their effect is worked out from the card's data as the engine
  is given it (M4 15, `solver/src/cards/generated.rs`), so no card data is built into the
  WASM. `cards::attack_script(card, position)` is the one rule for which attacks the engine
  can run: the card file's script for that attack (by name) wins, else none for an attack
  with no text, else the template's; only printed flat damage (or none) for now, otherwise
  `AttackUnsupported`. `cards::energy_provided(card, holder)` is what an Energy provides
  attached to `holder`: a Basic Energy one unit of its type, a Special Energy its card file's
  `provides` (nothing without one).
- Templates so far (each approved by the owner before it counts as verified): **Special
  Condition** (approved, owner, 2026-11-29), an attack whose whole text is "Your opponent's Active Pokémon is now Asleep."
  (or Burned, Confused, Paralyzed, Poisoned). It matches 77 attacks in `cards.json` (none
  Paralyzed); near misses such as "… is now Burned and Confused." or "… is now Poisoned.
  During Pokémon Checkup, …" don't match and stay unsupported until a card file covers them.
- The rest are written by Claude, with tests, as drafts.
- Card text comes from `cards.json`. Errata and rulings the owner gives become a test plus
  a comment in the card's file.
- Tests run under `cargo test`: set up a small board, play the card, assert the changes and
  choices.
- The M3.5 importer's per-card table (`solver/src/import/table.rs`) moves into the card
  files once the DSL exists.

### Order of work

By how much a card is played in the meta: a build step ranks card names from
`data/test-decklists.json` (refreshed daily) and ships **only the order**, never counts or
shares. The same order sorts card options in the UI (guess options, card pickers).

### Status: support and review

Two separate things, together `cards::status(card)` (M4 15): `Supported(Verified | Draft)`
or `Unsupported`. A card is supported when every part of it that some offered analysis could
read has its effect ([ADR 0006](adr/0006-support-relative-to-offered-analyses.md), M6b 03,
`solver/src/cards/support.rs`). Its parts: a Pokémon's Ability (from its card file, a script
or its continuous effects) and each of its attacks (`cards::attack_script`), a Trainer's card
file, what an Energy provides, and each continuous effect a card file declares. Each part
names what it can affect: a **value kind** (attack cost, Retreat Cost, damage done, damage
taken, prevention, HP, Weakness, Resistance, Prize cards) or a **script** (during the turn, or
an attack's text, after which the turn ends). `support::reads` maps that to the goal kinds and
horizons that read it, and `cards::status` checks the parts without their effect against the
offered list (`support::OFFERED`: every goal kind and horizon today). All three are exhaustive
matches on Rust enums (`GoalKind`, `Horizon`, `ValueKind`), so a new one doesn't compile until
its row is filled in; `cargo test` writes `card-support.json` against the list. The rows today:
- A script during the turn (a Trainer, an Ability, a card file's missing text): every goal.
- An attack's text: every goal under a horizon past an attack (next turn; by your turn 2,
  which spans your turn 1), so attack text still counts.
- Attack cost: Can attack, and every goal past an attack. Retreat Cost: every goal.
- The damage order's kinds and HP: no goal yet, since the passive opponent never attacks
  and the offered analyses don't read Knock Outs. They are applied (HP in M8 01, the damage
  order's kinds in M8 02), so Brave Bangle (WHT-80), Mist Energy and Growing Grass Energy stay
  supported when a goal kind reads damage. Prize cards are applied from M8 03 (Lillie's
  Pearl, Briar); a "during this turn" effect is applied as its kind when the played card
  always runs it, never inside a mode (Kieran's damage mode). A goal kind's ticket names the
  kinds it reads.

One status per card, site-wide, not per goal. Its review is its card file's if it has one (a
card file wins over what would be generated), else verified. So Mr. Mime (TEF-63), with Eerie
Wave in its card file but not Look-Alike Show, is unsupported as a card while Eerie Wave works.
In `cards.json` today: 307 vanilla Pokémon, 27 Pokémon by the template, and the 8 Basic
Energy are supported and verified with no card file.
- **Support** (shown to users with analysis only): *supported*, or *unsupported* (treated as
  blank). Analysis results list "Unsupported cards" and mark them inside the line tree; the
  plain replay board shows none (owner, 2026-11-29/30): the site hands the board the support data only while the Calculate tab or sheet is open. A partly
  supported Pokémon is still unsupported.
- **Review** (shown to users, lightly): *verified* (vanilla, an approved template, or
  reviewed by the owner) or *draft* (live, with Claude's confidence, on the owner's review
  list). A draft card's close-up says "Not yet reviewed" on the test board (the replay viewer
  loads no support data); solver results note how many cards in the deck aren't reviewed yet. No
  warning on the board.

The owner reviews drafts in batches on a **test board**: the card's text, its effect, and
its tests running on a board: an internal page, not in the site's nav (Card coverage in
`ROADMAP.md`).

### Unsupported cards

| Kind | Behaviour |
|---|---|
| Item, Supporter | Can be played (counts as the Supporter for the turn); goes to the discard and does nothing. |
| Pokémon | Can be played, benched, evolved, retreated; takes damage and can be Knocked Out. Per part: an attack without an effect isn't offered (`AttackUnsupported`), nor an Ability without one (`AbilityUnsupported`); its supported attacks work. |
| Tool, Stadium | Can be attached or played (one Tool per Pokémon, one Stadium per turn); does nothing. |
| Special Energy | Can be attached (uses the attachment for the turn); provides nothing (with a card file, what the file says). |

The forward search never plays or attaches a Trainer or Special Energy with no card file, since blank it skips the
card's own costs and conditions (`docs/forward-search.md`, "Not known").

A Pokémon with some parts supported (Mr. Mime TEF-63's Eerie Wave) is still unsupported as a
card, and the site names the parts without an effect. Built in M4 16; the tests are in
`solver/src/cards/unsupported.rs`.

**Blank cards in tests** (M6 26): a test that needs "a Trainer with no card file" uses the
test-only cards in `solver/src/cards/testing.rs` (`BLANK_ITEM`, `BLANK_ITEM_2`,
`BLANK_SUPPORTER`, set code `TEST-`), which `testing::cards()` adds to the card data. No real
card has their prints, so no card file can claim them, and writing a card file never breaks a
test about something else. Real cards stand in only where a test is about that card (and
`unsupported.rs`, which asserts each card it uses is unsupported). Real cards the solver tests
still rely on as blank (Alakazam, Hariyama…) are listed in `testing::USED_AS_BLANK`; a
fast test fails, naming the card, once one gets a card file. `testing::real_cards()` is the
data without them (the card support data).

The goal is every card supported; unsupported is the fallback, not a plan.

## Changes by hand and the passive opponent

- **By hand** (M9.1): the tools that set up a board, outside the rules. They edit its placing (`game::change_placed`,
  `game::move_placed`). Older Replays have them in games, as `byHand` actions with free changes (`game::add_by_hand`,
  `game::move_by_hand`). They fire no triggers. Analysis runs as usual, with no asterisk. Spec:
  `docs/adding-plays.md`, "By hand".
- **What the record doesn't state** (M9.1 06 and 08, `engine/unstated.rs`): a script with a condition about a turn the
  record doesn't hold (the opponent's side of a set-up board's last turn), or about which card it was when a board says only that
  it happened (`BoardFacts`), is refused with `NotStated`, before anything else about it is
  checked. `Session::unstated` lists every text that asks one, and the attacks that may have been used and would last
  into this turn.
- **Passive opponent**: when a solver run starts from a decklist alone, the
  opponent has a 60-card deck: 59 unknown cards (7 in hand, 6 prized, 46 in the deck) and a
  **placeholder Pokémon** in the Active Spot, and takes every turn as draw then end turn. The
  placeholder is a made-up Basic with no attacks, Ability or Weakness, shown as "Opponent's
  Pokémon" (the one card not from `cards.json`). A set-up board can replace it or add Benched Pokémon (so Boss's Orders has a
  target). From a real record, the opponent is whatever the record holds; analysis past the
  end of your turn plays their turns as draw then end turn, keeping their real board
  (`docs/solver.md`).

## Format additions

Added with the code that first writes them:
- `called` on a node whose chance outcome was named (M4 02, the setup).
- The placeholder Pokémon's print, `"placeholder"`, and the passive opponent's 60-card start
  deck it comes out of (M4 02; `docs/game-format.md`, "State").
- `byHand`, the action for changes by hand, with free changes (M9.1 02).
- `nameCard`, the change that names an unknown card for the record (M9.1 04).
- `setUp`, the action that places the cards of a set-up board (M9.1 06), `setUpFrom` on its node (M9.1 07), and its `facts` (M9.1 08).
- `typed` on a player's start deck, and the blank card's print, `"blank"` (M9.1 09).
- `start` on `setUp`, the decks that board starts with, and `fills` on a typed deck nobody set the size of (M9.1 19).
- `startsPlay` on the first node of a play made in a record with the engine (M9.2 01).
