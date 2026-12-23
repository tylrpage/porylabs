# The forward search replaces the line rules and the map of ways

[ADR 0004](0004-line-rules-not-exhaustive-search.md) had hand-written rules propose the lines, because an
exhaustive search was too slow. [ADR 0010](0010-the-map-of-ways.md) replaced the rules with one graph, the
map of ways, that builds the lines itself. Both must work out in the solver what a line is: which plays, in
which order, with what each one needs. Every combination of cards the solver didn't foresee was a missed
line, and the map grew a reading for each kind of combination.

Decided (owner, 2026-12-21): the solver plays the game forward instead.

- **Relevance** is the graph. It walks back from the goal and answers one question for this board: can this
  card, or this play, still matter this turn? It never builds a line, orders plays or gives odds.
- **The forward search** tries every relevant play the engine allows, in any order, and averages every
  chance step exactly. Cards that can't matter are counted together.
- **One description per card word** ([ADR 0013](0013-the-map-reads-plays.md)'s reading, kept for relevance):
  what it moves, what it changes, what it needs, from its own fields. A word not read is "not known":
  the parts of cards that use it aren't supported, so they are ignored and the player is told which. A new
  card made of words that exist needs a card file and nothing in the solver.
- **Too cautious costs time, too bold costs odds.** A card wrongly counted as relevant makes the search
  slower. One wrongly ignored makes the odds too low. Neither makes them too high.
- **The answer is "at least X%", rising.** The likeliest hands come first, so the number is a floor from the
  first pass on, and exact when the search finishes. 20 seconds is the target, not a cap. No sampling.
- **Three checks** stand in for reviewing every combination: every word is read or listed as not known;
  every word and pair of words agrees with an exhaustive search that reads no descriptions; and the solver
  names no card and no word.
- **Plays that only thin the deck** come last. Until then the odds leave them out, and the page says so.
- **Knock Outs during the turn** (owner, 2026-12-22) are left out until a step of their own (#285), which reads
  one with everything it does: the Pokémon and its cards leave play, its effects end, a new Active, the Prize
  cards. Until then all solver work assumes that no play is made for one and that the player takes no Prize card
  this turn: a line goes no further once they take one, with the goal still checked there. A Knock Out they take
  no Prize card for (their own Pokémon's, as a side effect) ends no line. The answer names the parts of cards
  that could bring one.

**This turn only** (owner, 2026-12-21): the forward search answers goals for the turn the player is in, for now.
Later turns wait.

**The switch** waits for the owner: until then the site runs the line rules. After it there is no falling
back to them, and the line rules and the map are deleted.

**Why** (2026-12-21, 224 questions, both as in the browser, 20 s for the new search, the old one with its
thinning on): level on 155, the new search ahead on 50, behind on 11, and 8 the old one didn't answer in a
minute. Of the 11, 6 need thinning and 5 ran out of time on long draw chains; two of those five were given 90
seconds and passed the old one. On 569 real positions the exhaustive search also finished, it was never
above, and below only where thinning does better.

**Considered options:** finishing the map of ways (10 tickets of reading left, and each new kind of
combination would still need its own rule); keeping the line rules (a new rule for each missed line); the
exhaustive search alone (too slow on real decks).

**Consequences:** replaces ADR 0004's line rules and ADR 0010. Keeps ADR 0011's floor and "no sampling", but
the player sees no ceiling. Keeps ADR 0012 (draw groups split on demand) for the forward search's chance
steps. The map's open tickets are closed at the switch.
