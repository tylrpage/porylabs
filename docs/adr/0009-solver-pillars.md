# The solver's pillars

The one-model redesign (ADR 0008) was meant to make the solver general: a new card or a new
goal should need no new solver rule. It got part of the way. Rules kept arriving one Analysis
report at a time (#118 to #128, all from one Lucario node), and several judged a card by its
kind or by a feature of its card file: a Stadium refused as a thin because its card file
"raises a cost" though no Pokémon it applies to was in the decklist (#120); a switch counted
as a way to the Active Spot only when a Trainer gave it (#133). The owner caught each in
review. With 103 card files of some 2,200 cards in Standard, that doesn't scale for one owner
and Claude.

Decided (owner grill, 2026-12-11, #129): the pillars below are the solver's design rules, and
**all solver work follows them strictly**.

**Reworded for the forward search, then audited** (owner, 2026-12-21,
[ADR 0017](0017-the-forward-search.md)): the pillars no longer name the map of ways, 4 was folded into 5 and 8,
and 9 and 10 are new. Earlier wording is in git history. Work on the line rules or the map, while the site
still runs them, reads "relevance" as "the map".

1. **One relevance.** Everything that asks "what can still happen or matter this turn" (the
   plays tried, the cards counted together, the best odds still possible, the outs shown) reads
   the same relevance.
2. **Judge a play by its effect, not its source.** A Trainer, an Ability, an attach trigger and
   an action of the game (bench, evolve, the turn's attachment, the retreat) count the same
   when they do the same. Every effect that helps counts: one that gets a piece of the goal,
   makes another play possible, or clears what stops one (a Stadium played over the one that
   raises a cost).
3. **Relevance proposes, the engine decides.** A card is judged by what its effect does on this
   board, never by its kind, a feature of its card file, or a test over the whole decklist.
   Whether a play is allowed now, what it costs and what it does are the engine's alone.
4. *(Folded into 5 and 8 on 2026-12-21; the number stays free, since tickets and code cite
   pillars by number.)*
5. **The solver knows no card, goal or deck.** It only knows kinds of fact (where a card is,
   who is Active, what is attached). What a card does reaches it only through the descriptions
   of the card's words (pillar 8). A goal only says which facts it wants. So a new card changes
   nothing in the solver.
6. **"Can't" means nothing in this game can change it.** A goal is called impossible, or a
   play or a supported part of a card is left out, only when no card the player could still use
   this turn, and nothing in play on either side, changes that. Cards that aren't in this game
   don't count. A rule of the game holds unless one of those cards changes it (evolving on the turn a
   Pokémon was played, moving Prize cards), and the solver checks that each time: it never
   assumes that no card does. A part of a card that isn't supported (an Ability, an attack, or a
   Trainer's or Energy's text) is ignored, the rest of the card still counts, and the player is
   told which part. Two exceptions, each until it is built: plays that only thin the deck are left
   out (owner, 2026-12-21), and so is what a Knock Out during the turn brings (owner, 2026-12-22): no
   play is tried for one, and a line goes no further once the player takes a Prize card, though the
   goal is still checked there, until #285 reads a Knock Out with everything it does. One the player
   takes no Prize card for (their own Pokémon's) ends no line.
7. **A special case needs the owner's OK**, with the general rule it stands in for named.
8. **Everything is written once.** Each card word has one description, and that is all the
   solver learns about cards: this is how pillar 5 works. Each rule the solver has about a kind
   of fact is written once too. A card file says what its card does in words (the card DSL's)
   such as "discard" and "search". A word's description is read from the same fields the engine
   runs, for every value they can hold: what it moves, what it changes and what it needs. The
   solver has no rule for a combination of words, because the engine plays it. A word, or a
   value of one, that isn't read is **not known**: it goes on the one list of how every word is
   read, and the parts of cards that use it count as not supported (pillar 6).
9. **The odds are never too high, and never use what the player can't know.** Every number
   shown is odds a real line reaches: "at least X%" until the search is finished, exact after.
   Draws are chance, searches are choices, the prizes are unknown until the player could know
   them, and the deck's order is unknown after a shuffle. No sampling and no estimates.
   One exception (owner, 2026-12-23): a card already in play that nobody has read, the opponent's or a
   Stadium, is treated as blank even when its text would stop something, and the player is told it is unsupported.
   A second (owner, 2026-12-24): before the player's first look at their deck, ignored cards still in the hand or
   drawn count as alike though they have different numbers of unseen copies (`docs/forward-search.md`, "Merging").
   A third (owner, 2026-12-24): a card in the player's hand that the record doesn't name may still be counted as in the deck, so the odds
   can be too high; the page says how many there are (`docs/adding-plays.md`, "When analysis is off").
10. **Speed never changes the answer.** 20 seconds is the target. A speed-up gives the same
    finished odds as with it off, a test shows it, and it stays only if the measured time pays
    for it.

**How a session checks itself.**
- **The "read from" line.** For every condition a solver change adds, the ticket and the built
  comment say how the code decides it: applied by the engine on this board, read from the
  card file by DSL word, or read by kind; and which existing rules answer the same question.
  The owner and the unblock session read it to spot a rule that breaks a pillar.
- **No silent dead ends** (owner, 2026-12-11; reworded 2026-12-21). What isn't read is named:
  on the list, and as a part of a card that isn't supported. It is never an empty list or a
  catch-all that nobody sees. A card wrongly ignored never over-claims, so a check that the
  odds aren't too high can't catch it; only a loud gap, or an equal answer from a search that
  reads no descriptions, can. (Found in M6c 05–06: a card in the deck fell to a catch-all and
  was dead, so Nest Ball benching Latias ex was never a way.)
- **One list of how every word is read** (owner, 2026-12-12, as the holes list; ADR 0017). Every
  DSL word has a row for each value its fields can hold: what it moves, what it changes, what
  it needs, nothing (and why), or not known. A test writes the list and fails when it is stale
  or a public word has no row. A session that adds a DSL word describes it in the same change,
  or says in its summary that it left it not known. A word read for only some of its values
  ("a discard, from the hand") is not known for the others. The list is `solver/src/solver/words.md`, written from the
  descriptions by `solver/src/solver/tests/words.rs` (#268; it took the place of the map's holes
  list).
- **The solver names no card and no word.** `solver/tests/names_no_card.rs` reads the code of the
  forward search, relevance and the bound and fails on a card's, an Ability's or an attack's name, a print, a word of
  a card file or one of its fields.
- **Checked against a search that reads no descriptions** (owner, 2026-12-21). The exhaustive
  search's usual speed-ups read the descriptions too, so one wrong description could mislead
  both searches. The checks of single words and of pairs run with those speed-ups off.
- **The same card by every route.** A new kind of play is tested from every zone its card can
  come from and by every kind of move that can take it there (a search, a draw, a search
  straight to the Bench, a recovery): the same card reaching the same place gets the same
  judgment.
- **A gap that breaks a pillar is a question, not a default.** A play judged by a card's zone,
  route, name or kind instead of what its effect does, or a rule narrowed to the cases a
  ticket's boards hold, is parked for the owner (or built general), never listed as a default
  or a "known limit". The unblock session checks every default against the pillars before
  recommending it.
- **The by-kind count.** A test lists every place the solver rules ask what kind a card is
  (`is_tool()`, `is_stadium()`, `Kind::`, a Trainer's subtype) against a list with a reason
  for each ("the turn's Stadium play is a limit of the game"). A new one fails the test until
  it is justified in the list or the card is judged by its effect. Claude sorts the list into
  those that are plainly a limit of the game and those that need the owner's judgment; the
  list shrinks as the old solver goes. The test is `solver/tests/by_kind_count.rs` and the list
  `solver/tests/by_kind_reads.md` beside it: a folding tree, group → file → function, with
  each read's count and reason under its function. It counts `solver/src/solver/` but its tests, and the card file's
  kind-only variants (`CardEffect::Tool`, `CardEffect::Stadium`, `CardEffect::Item(_)`) as
  reads too; the engine and the card DSL are not counted.

**Considered options:** keeping the rule as a paragraph in `CLAUDE.md` and the queue
instructions (two copies since 2026-12-10, already worded differently, and nothing a session
could check its work against).

**Consequences:** this file is the pillars' one home. `CLAUDE.md`, `docs/solver.md`,
`docs/queue-instructions.md` and the `tdd`, `ticket`, `card-file` and `to-tickets` skills
point here and don't restate them.
