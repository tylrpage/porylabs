# Draw groups split on demand

[ADR 0010](0010-the-map-of-ways.md) keyed every chance step's draw groups by the whole map's
lookup: a print is kept apart from another when any live way of the map meets or is it. On
a big map that is nearly every print, whatever the line past the chance step needs. The Mega
Lucario ex game, node 23, "Riolu is Active" (Solrock Active alone, Fighting Gong and a Basic
Fighting Energy in the hand): Fighting Gong is the first look at the deck, so it opens the
`Prizes` chance, and the lookup cut it into 38,649 groups of about 0.13% at most. The line
Fighting Gong → Riolu, bench it, attach the Energy, retreat is worth 99.91% (only all of
Riolu prized stops it), but no single group of it ever outranked the Lunar Cycle line's
bigger groups ([ADR 0011](0011-the-odds-are-a-range.md), "One ranking"), and the position
budget ran out with the range at 6.71% to 99.91%. The line was in the map; its groups were
never valued.

Decided (owner grill, 2026-12-12): a chance step's groups start **coarse** and **split on
demand**, keyed only by what the lines past them need.

- **Every chance step** the map values, a draw or the `Prizes` chance, by one rule (ADR 0009:
  rules written once per kind of fact). A coin flip is unchanged.
- **The first key** is the classes the goal's own ceiling reads (`ceiling.rs`: where the
  goal's cards may be); every other card counts together as the rest. On node 23 that is
  Riolu: 3 groups (0, 1 or 2 prized). Each group's own ceiling is then the same in every
  member of it, so the ceiling stays sound without splitting.
- **Coarse groups are real groups**: they steer the ranking (chance × gap, as ADR 0011) and
  give exact odds, never a guide whose number is thrown away. On node 23, "a Riolu in the
  deck" (99.9%) outranks everything, and Fighting Gong's line in it is its exact value.
- **A line's odds count for its whole group** only when nothing on it, from the chance step
  to the goal check, depends on a class the key counts together:
  - every card of the zones the chance step decided (the deck and prizes, or the hand a draw
    filled) that a command on it reads is of a class the key keeps apart;
  - every later chance step on it has its key's classes kept apart here too: a later draw's
    chances depend only on the deck's counts of the classes its key keeps apart (the deck's
    size is the same in every member), so a group's key holds every class a take or a chance
    step below it keeps apart, read bottom up, and grows when theirs does.
- **Read from the engine** (pillar: the map proposes, the engine decides; owner, 2026-12-12,
  after the pillar review): what a line needs is every card whose print a command played on
  it read, by its check or its effect: a card it names (a search's pick, a card played,
  attached or discarded), and a card it counts or tests over a zone ("for each Energy card in
  your hand", "if you have no Pokémon in your hand"). A choice's list of options is not a read;
  only its pick is (a search's choice shows the whole deck). The engine reports these reads
  for each command; never card files, the map's reading of what an effect may take, or a list
  of checks. Every command reports its reads whether the map reads its DSL word or not, so
  this never waits on #179. Owner, on #190 (M6c 38): the reads run from the command's submit until the
  next command's, with no cut-off where its own steps end; what listing a choice looked at is
  read exactly when the choice had one allowed answer (then that answer was decided by the
  looks); a card that changes zone without a look at its print reads nothing, whatever the
  zone (`docs/engine.md`, "What a command read").
- **A need is an open item in the one ranking** (ADR 0011): a line needing a class its group
  counts together puts nothing in the floor and the ceiling at that point in the ceiling; the
  group splits when the ranking reaches it, so a line that never turns out best costs nothing.
- **Otherwise the group splits** by just the class needed, each count of it drawn or prized a
  sub-group. Classes are the lookup's as today, so a step never splits finer than ADR 0010's
  groups: in the worst case it ends with exactly them. The line is proposed again in the
  sub-groups that have the card; in the others the read proposes what the hand allows, or the
  sub-group closes at a ceiling of 0. Sub-groups are listed lazily, likeliest first, one
  position each (ADR 0011), and keep the parent's own ceiling at no cost (the key still holds
  the ceiling's classes). A coarse valuing that wasn't exact counts its positions; its value
  is dropped.

**Considered options:** keying by the filter of the play that opened the step (Fighting
Gong's filter: 217 groups on node 23, keeping apart Solrock and Makuhita that no line needs;
a draw has no filter); keying by the live ways after the step (today's keys, nearly: Lillie's
Determination after Fighting Gong reads almost every print); coarse groups as a guide only,
picking which line to value first and then valuing it over the fine groups (Fighting Gong's
line still needs every one of its 38,649 groups, and using the coarse number as the answer
would be an estimate, which ADR 0011 rules out); reading the takes from the catalogue (a
search counts as taking every class its filter passes: never finer than the filter, and a
#179 hole couldn't be judged); only the cards a command names (a count or test over the hand
would then be given to hands where it comes out differently, silently over-claiming).

**Consequences:** amends ADR 0010's "the draw groups keep apart exactly what the lookup knows,
for ways not dead for the turn": that is now where splitting stops, not where it starts. The
range on node 23 closes at 99.91% in a few positions. A map's size no longer multiplies the
groups of a chance step whose lines need few of its cards; a line that reads many of them
(Lillie's Determination, then Ultra Ball, then Poké Pad) pays for each split it needs, in
positions, as the ranking reaches it.

## In the forward search (owner, 2026-12-22, #273)

The forward search ([ADR 0017](0017-the-forward-search.md)) keeps this ADR's main rule: a line's odds count for its
whole group only when no command on it read a card the group counts together (the engine's report) and no later chance
step on it keeps such a card apart. It has no ranking, so four things differ. None changes the finished odds, only which
odds come early (as built: `docs/forward-search.md`, "Groups split on demand").

1. **What a group splits by.** The classes whose cards have most often closed a group so far come first, not the class
   one line needed. Splitting by the need was built and measured too: no better on the five questions it was for.
2. **When it stops.** A coarse pass splits a group only while it is likely enough. An unlikely one keeps its floor, the
   lines every hand of it has, and the pass isn't the end of the search.
3. **Full passes take turns with the coarse ones.** They list every group from the start, as ADR 0010 did, and usually
   finish the search: the finest groups need fewer positions in all than splitting down to them.
4. **What the first groups keep apart.** Besides the goal's cards, the cards seen going back into a deck the player
   doesn't know: how likely each is to be drawn, not prized, differs from the other cards'. **Open**: whether they can
   start counted together too (idea #55).

**Consequences:** likely lines through several draws are found early (the five questions gained 10 to 23 points after
20 s). It costs time: the questions that finish take about 30% longer in all, and a few that don't finish are lower at
20 s, one by 5.7 points. The owner accepted both.
