# porylabs

The shared language for porylabs, the Pokémon TCG deck-analysis tools. Code, specs, UI text
and conversations use these words. Game terms follow the official rules and PTCG Live wording;
this file covers the words porylabs adds on top.

## Game records

**Game record**:
A whole game (or a solver's tree of games) from the two decks onward, as a start plus a tree
of actions. The format is in `docs/game-format.md`.
_Avoid_: replay (a Replay is a record with its goals and notes), log, save

**Action**:
One main entry in a record: something a player did, or a rule step, with the changes it made.
_Avoid_: event, move, step

**Change**:
One alteration to the state inside an action, such as a card moving between zones or a
reveal. Changes are the only thing that alters the state.
_Avoid_: sub-event, effect

**Node**:
One action's place in a record's tree. The state at a node is everything from the start up to
and including it.

**Main line**:
The path through a record that follows each node's first child.

**Branch**:
A path that leaves the main line at a node: a different decision, or a different draw.
_Avoid_: variation, fork

**Log**:
A record's actions as a list, one entry per action, grouped by turn, as the replay viewer
shows them beside or over the board.
_Avoid_: event log, battle log, history

**Viewpoint**:
Whose knowledge a record holds: one player's, or `all` (everything, as solver output has).
The replay viewer's Viewpoint menu shows an all-seeing record as one player saw it, or as
**Both players** (every fact either player knew, never more). The replay view never shows a
record's full truth.
_Avoid_: perspective, POV

**Projection**:
A record reduced to one player's viewpoint: whatever that player didn't see becomes unknown.

**Instance**:
A single card that can still be told apart from its copies, because it's known where it went.
A shuffle into the deck ends it.

**Bottom group**:
Known bottom cards of a deck whose order among themselves no one knows, such as a hand
shuffled and put on the bottom (Special Red Card). A draw that reaches it takes any of them.
A card put on the bottom on its own is a group of 1.

**Inferred**:
A flag on an action or change the source never stated, but the rules or a known card effect
imply.

**Query**:
A fact worked out from the table and its history rather than stored, such as "played a
Supporter this turn".
_Avoid_: flag, status (for these)

**Turn number**:
The game's single count of turns: 1 is the first player's first turn, 2 the second player's
first, and 0 is setup. Never shown to users.

**Your turn N**:
How the UI counts turns: the player's own count, as players say it.
_Avoid_: showing the turn number

## Live import

**Live log**:
The text log of a game that PTCG Live gives a player, from setup to the end of the game.
_Avoid_: battle log, game log (in our own text: say "PTCG Live log" in the UI)

**Import**:
Turning a Live log and the player's decklist into a game record.
_Avoid_: conversion, parse (in UI text)

**Guess**:
A point in an import where the Live log allows more than one table (which copy, which print),
and nothing in the rest of the log rules all but one out.

**Question**:
A guess as the import asks it: one prompt, its options, and the Live log line it comes from.
_Avoid_: settling question, prompt (for the whole thing)

**Clue**:
Something in a Live log that rules out options of a guess for certain, such as a damage
breakdown naming a Tool, or too little damage for a Knock Out.
_Avoid_: hint

**Settle**:
To pick one of a guess's options. An import isn't finished until every guess is settled.

**Active Replay**:
The Replay open on the replay page: an import in progress or a finished record, with its
goals and notes. Saved in the browser and reopened automatically.
_Avoid_: session (that's the engine's, or a queue run's)

**Saved Replay**:
A Replay kept in this browser, with a name and when it was last opened. Listed as "Your
Replays"; opening one makes it the Active Replay. Every Replay is one, an import at its
questions included.
_Avoid_: save, library

**Replay file**:
A Replay exported from the browser: plain versioned JSON, `<name>.porylabs.json`. How a Replay
is kept elsewhere or shared; replaced the copy-and-paste code.
_Avoid_: code, save

**Share link**:
A short link (`/s/<id>`) to a frozen copy of a Replay file kept on porylabs' server. Opening
it saves that copy as a Saved Replay, unless this browser already holds it unedited. Sharing
again after a change makes a new link; the old one keeps working.
_Avoid_: share code, permalink, live link (it never follows later edits)

**Stop sharing**:
Deleting a share link from the server with its secret token, kept only in the browser that
made it. Copies already opened stay with whoever opened them.
_Avoid_: unshare, revoke

**Menu bar**:
The bar over an open Replay, in place of the site header: logo, the Replay's name, File, View,
Report, and the site nav under a ☰.
_Avoid_: toolbar (the old buttons it replaced)

**Note bar**:
The strip at the top of the board that shows the node's note, unfolding into the box to
write it in. The only place a node's note is read or written.

**Report**:
What a player sends the owner when something looks wrong: its kind (Bug, Suggestion or
Other), their words plus what the site attaches (the node, the import's answers, every goal in
the Replay and the **open goal**: the one whose line the board shows, else the only goal at the
node with Calculate open). Sent to the reports database, or downloaded as a file.
_Avoid_: bug report, feedback (for the thing sent; "Bug" is one kind of report)

## Engine

**Engine**:
The rules of the game as code: which commands are legal in a position, and what they do.
_Avoid_: simulator, rules checker

**Command**:
What a player asks the engine to do: play a card, attach an Energy, evolve, retreat, use an
Ability, attack, end the turn. One command becomes one or more actions in the record.
_Avoid_: move, option

**Choice**:
What the engine asks a player for partway through a command: which cards, which Pokémon, how
many, in what order, or whether to use a "may". The engine asks every choice it reaches; a choice
with **one allowed answer** (read from the choice as offered, duplicates merged:
`docs/engine.md`) is answered with it by whoever drives the engine. On the map, a choice is **settled** when at
most one allowed answer holds every pick the way's own pieces ask for (the card it moves, the
Pokémon that fits it). A choice the way doesn't settle among cards not in play (the hand, the
deck, the discard pile, the Prize cards) is a **node of answers** not listed yet (ADR 0014): its
first answer is the one the way's pieces ask for, and the others, one per count taken from each
lookup class (duplicates merged first), are listed one at a time as the ranking reaches them,
each a line, the node the best of them. Any other choice the way doesn't settle (among cards in
play, or the opponent's) is not judged yet (see **Way**).
_Avoid_: prompt, decision

**Duplicate options**:
Two options of one choice that lead to the same game (the same card in the same place, come
there alike, nothing a rule reads telling them apart; `docs/engine.md`). The engine offers
them as one option, listed once per copy up to the choice's maximum.
_Avoid_: copies (for options; copies collapse is the solver's speed-up)

**Chance**:
A step whose outcome is random: a draw, a coin flip, a prize taken, a look at the top of the
deck.

**Triggered effect**:
An effect that fires by itself on what just happened ("when you play this Pokémon from your
hand onto your Bench", "when this Pokémon is Knocked Out"), not by a command. A "may" in it
is a choice as it fires; several at once give their controller a choice of order. An
**attach trigger** is a Special Energy's "when you attach this card from your hand", fired
only by the turn's attachment and run inside it. A **put-onto-a-Bench trigger** is the one
trigger for a Pokémon put onto a Bench, whatever card watches it (an Ability, a Stadium):
whose Bench, which Pokémon, from where and when; moving to the Bench from the Active Spot
(a retreat, a switch) isn't putting it there.
_Avoid_: passive, auto-ability

**Called**:
A chance outcome chosen by whoever drives the engine (a line tree's branch, a card test)
instead of left to luck. Internal only: the UI never uses the word; a line tree shows "if you
draw Rare Candy (34%)".
_Avoid_: forced, rigged

**Modifier**:
A continuous effect that changes, sets or ignores one value (damage, a cost, HP, a turn
limit…). Worked out each time, never stored.
_Avoid_: buff, status effect

**Attack rules**:
An attack's own text about its damage rules: "If …, this attack does nothing", "isn't
affected by Weakness or Resistance", "isn't affected by any effects on your opponent's Active
Pokémon". Part of the attack's script, not a continuous effect.
_Avoid_: attack modifier (a modifier is a continuous effect)

**Continuous effect**:
An effect that holds while its source is there (a Tool or Special Energy attached, an
Ability of a Pokémon in play, the Stadium in play): a modifier or a restriction, applied to
the Pokémon or players it names.
_Avoid_: static effect, aura, passive

**Restriction**:
A continuous or lasting effect that makes a command illegal ("has no Abilities", "can't play
ACE SPEC cards", "can't retreat"). Changes no value, unlike a modifier.
_Avoid_: lock (alone), block, ban

**Ability removal**:
A restriction that takes Abilities away ("has no Abilities", Damp's "lose any Ability that
requires the Pokémon to Knock Out itself"). Worked out before any other effect: a remover
works unless a remover that works removes it; removers that would remove each other are
`Unsupported`.
_Avoid_: ability lock, nullify, negate

**Lockout**:
A lasting restriction from an attack on a Pokémon or player for a later turn ("during your
next turn, this Pokémon can't use Mega Brave", "can't attack during your opponent's next
turn"). On a Pokémon it ends when that Pokémon moves to the Bench, evolves or devolves.
_Avoid_: cooldown, attack lock

**Lasting effect**:
A continuous effect an attack leaves on a Pokémon for a later turn ("during your opponent's
next turn, prevent all damage done to this Pokémon by attacks", "during your next turn, the
Defending Pokémon takes 30 more damage"). Held by that Pokémon like a Tool attached to it; it
ends with its turn, or when the Pokémon leaves play, moves to the Bench or evolves.
_Avoid_: buff, debuff, shield

**Provides**:
What an attached Energy card counts as for costs: one or more units, each paying a symbol of
the types it allows (Basic Fighting Energy provides one Fighting; Mist Energy one Colorless).
Worked out each time, from the card and what it's attached to.
_Avoid_: gives, counts as, energy value

**Energy in total**:
The Energy attached to all of the player's Pokémon in play together, for a goal that names none: the
units that count for any of the types asked, each once, or with no type asked, the Energy cards.
_Avoid_: sum, global Energy, board Energy

**Limit**:
How many times something may happen in a turn, or how many fit (one Supporter, a Bench of
5). A query that modifiers can change.

**Pokémon Checkup**:
The rulebook's step between turns, after the turn's end: Special Conditions take effect in
a fixed order (Poisoned, Burned, Asleep, Paralyzed), then any "during Pokémon Checkup"
effects. One `checkup` action in a record, written only when it does something.
_Avoid_: between-turns step, upkeep

**Check ladder**:
The rulebook's checks after each complete action and after Pokémon Checkup, rerun until
nothing fires: "before Knock Out" effects, Knock Outs, Prize cards taken, win or lose,
limits, promoting a new Active. Never in the middle of an action.
_Avoid_: state-based actions, cleanup

**Engine session**:
The engine's working state at one node of a record: the fold's state, the steps still to
run, and what it waits for (a choice, a chance, or a player's command). Never part of the
record.
_Avoid_: session (alone)

**Pending**:
Where cards in the middle of an effect sit in the engine session (looked at, revealed,
about to be chosen) until the effect puts them somewhere.
_Avoid_: limbo

**Unseen cards**:
A player's cards they can't name where they are: their decklist less every card of theirs
they've seen, in any zone. Their deck and their unknown prizes are among them. A search with
unknown prizes asks which unseen cards are prized (a chance).
_Avoid_: remaining cards, outs (for these)

**Play**:
What a player does by the rules, added to a record with the engine: an attack or the end of the turn, with all that
follows from it until the next player can act. It counts for the turn and is undone whole. The log marks its actions "Play".
_Avoid_: move, simulate, explore

**By hand**:
How a set-up board is set up, and only there: placing and moving cards, damage counters, Special Conditions, outside the
rules. On, you set the board up; off, you play on from it. The log marks the changes in older Replays' games "By hand". Naming an unknown card isn't one: it says what was already there.
_Avoid_: cheat, edit, adjustment, override

**Name a card**:
To say which card one the record doesn't know is. It is that card at every later position, until it is
shuffled away. A player knows it only once they have seen the card, and the odds read only what they know.
_Avoid_: identify, fill in (that is an import's prize question), reveal (a player seeing a card)

**Set-up board**:
A position made by placing cards directly, to ask a question about. It is a new game whose
first action places everything: a record of its own, or a line of its own in the record it was set up from. It starts on
your turn, or on the opponent's to play their attack first.
_Avoid_: sandbox, custom board, scenario

**Placing**:
That first action: which card is where on a set-up board, and the damage and Special Conditions on its Pokémon. It can change at any time, which deletes what was played on the board.
_Avoid_: layout, position (that is any node's table)

**Blank card**:
A card with no name, type or text, which fills the rest of a deck typed for a set-up board with no decklist. It can be drawn,
discarded and shuffled back like any card, and is known to do nothing.
_Avoid_: unknown card (one nobody named: it could be any), filler, unsupported card (one with a text porylabs doesn't model)

**Typed deck**:
The deck of a set-up board with no decklist, that board's alone: the cards that matter, and blank cards for the rest. It comes to 60 cards with those on the board until the player sets its size.
_Avoid_: custom deck, partial decklist

**Not stated**:
Something a card's text asks of this turn or an earlier one that the record doesn't hold, such as which Pokémon was
Knocked Out before a set-up board that says only that one was. It is named on the page, never answered "no".
_Avoid_: unknown (that is a card nobody named), assumed

**Recording**:
Entering a game into a record as you watch it, from one player's perspective or both. Odds are off
until it's finished.
_Avoid_: transcribing (in UI text), logging

**Not filled in**:
A gap in a recorded game: a card the recorder didn't see. It is unknown in the record, never guessed,
and can be named later.
_Avoid_: missing card, skipped

**Analysis**:
What the replay view shows of a node beyond the public board: what can be inferred (unseen
cards, known deck top and bottom, the opponent's known cards) and the odds and lines toward a
goal from that node. Its purpose is to show everything the player could have known at that
moment.
The replay view shows it in the **Calculate** tab (a sheet on a phone).
_Avoid_: Explore, what-if, sandbox

**Obstacle**:
Something in the way of analysing a position: what isn't known (the deck, cards in the hand), a deck rule broken, or a table over
one of the engine's limits. It stops the analysis, or is only said where the odds still hold.
_Avoid_: error, invalid position, blocker

**Replay**:
A shareable bundle: a record, the goals set at its nodes (each with its horizon) and notes. It
holds no results: whoever opens it reruns them. Shared as a Replay file or a share link.
_Avoid_: Study (its old name), review, analysis, annotation (for the bundle)

**Note**:
A player's plain text on a node of the record or a goal in a Replay, never in the record
itself. A node's note is read and written in the note bar.

**Horizon**:
When a goal must hold by: **This turn** or **Next turn** (the end of it goes without saying;
next turn plays a passive opponent's turn in between); from node 0, by your turn 1 or 2,
going first or second.
_Avoid_: deadline, depth

## Replay knowledge

**Not seen yet**:
A player's own cards that could still be prizes: in their deck or their prizes, they can't
tell which. Shown in both their deck and prize views until their first deck search, never
after it.
_Avoid_: unknown cards, remaining

**Known in your deck**:
Cards that must be in the player's deck and can't be prizes (shuffled back from their hand,
the rest of a Ruler's Roar). From their first deck search, the whole deck (a whole-deck
search returns its known top and bottom cards to it), plus any prizes
the record never names (a Live log that doesn't show them, the prize question skipped):
the player saw them, the record can't say which they are, so like the solver the deck
list counts them in the deck, with a line saying how many.
_Avoid_: In your deck or prizes (the old split around unnamed prizes)

**In their deck or hand**:
The opponent's cards that went into their deck or hand while the player knew them, less one
per copy of that card seen coming out. A rough picture of their known resources, not
cleared by their draws.

**Seen this game**:
Per card, the most copies of the opponent's known at one moment. A certain lower
bound, shown as a plain number.

## Solver

**Goal**:
What the user wants the deck to reach, written in the goal language (Pokémon in play, attack
payable, a card played or an Ability used this turn, combined with and/or) with a horizon, and checked at the end of the horizon's turn
(when the player would attack or end it). In a Replay each goal is set at a node and reruns
when opened.
_Avoid_: target, condition, win condition, question (that's the import's)

**Out**:
A card or Ability worth having this turn, wherever it is (deck, hand or in play): a card a way
needs (Switch, Riolu for "Riolu in hand"), a card or Ability that can bring one or another out
(a search, a draw, a card back from the discard pile), or a card that meets an out's unmet
requirement (the Basic Fighting Energy Lunar Cycle discards). Worked out from the decklist's
card files, never listed by the player; a result shows the goal's outs.
_Avoid_: key card, answer, needed card, goal card (say "a card a way needs")

**Piece**:
A fact a goal, or a way, needs to be true: cards passing a filter in a place (the hand, in
play, the Active Spot, attached to a Pokémon, the discard pile) and how many, or a fact of the
turn ("Lunar Cycle not used this turn", "the retreat not used", "a Bench spot free"). A goal
part only says which pieces it needs ([ADR 0008](docs/adr/0008-goal-parts-declare-pieces.md));
the goal builder offers some kinds of piece, the map has more. A piece of the goal with no way
left makes the goal 0% this turn. ([ADR 0010](docs/adr/0010-the-map-of-ways.md), M6c, being
built: until then the code's pieces are the goal's only, and a way's are its requirements.)
_Avoid_: step, component, prerequisite, requirement (a way needs pieces)

**Wanted Pokémon**:
One Pokémon a goal asks for, with what it asks of it: which cards can be it, where (in play,
Active, Bench), the Energy it must have, nothing stopping its attack. Parts of one `and` that
name the same Pokémon to attack or hold Energy are about one wanted Pokémon; "2 Dreepy in
play" is two. Internal only: the page never uses the word.
_Avoid_: slot, target, subject

**Way**:
One effect of a card file, or one action of the game (bench, evolve, the turn's attachment,
the retreat), that makes a piece true, whatever it comes from. A way **needs** pieces, narrowed
by the piece it serves (Night Stretcher, as a way to "Basic Fighting Energy in the hand", needs
"Basic Fighting Energy in the discard pile"), and **moves** cards from one place to another.
Two ways conflict when one moves away what the other needs. A way is alive (its pieces hold),
unmet (one doesn't, but has a way) or dead (one has no way left); **dead for the turn** when
that piece can never hold again this turn. A way or piece the map can't judge yet is **not
judged yet** (ADR 0009, "No silent dead ends"): neither alive nor dead, never played, named in
the answer, and counted toward the ceiling, never the floor. An alive way whose play can't be
made for a need of the play itself (its own text or the rulebook) that the map doesn't read
is not judged yet; a play refused for another card's effect, or for a fact of the turn no play
undoes, drops the line. A way to a piece the engine works
out (the Retreat Cost paid) is judged by its card's print, whatever zone the card is in now (the
deck as the player knows it, the hand, the discard pile, attached): the same card gets the same
judgment by every route. A drawing effect is one way to every piece that
wants a card in the hand. A way with no draw between it and the goal is **certain**.
_Avoid_: route, path (a sequence of play is a line), option (that's the line tree's)

**Map** (of ways):
The graph the solver plans on, built for one analysis question (a goal at a position): one
node per piece, one per way (an effect and the piece it serves), and a **lookup** from each
card and Ability to the pieces it meets and the ways it is. Everything that asks "what can
still get me there" reads it: the lines proposed, what the draw groups keep apart, the outs,
"no way", what a play costs. It holds what each effect's own text asks for and does; whether a
play is valid, and what a cost comes to, is the engine's
([ADR 0009](docs/adr/0009-solver-pillars.md), [ADR 0010](docs/adr/0010-the-map-of-ways.md)).
_Avoid_: graph (in UI text), plan, tree (the line tree is another thing)

**Catalogue**:
What each effect of a decklist's cards needs and moves, read from the card files once per
decklist by DSL word, with the actions of the game entered as effects. The map is the
catalogue matched against a goal's pieces.
_Avoid_: index, effect list

**Free, costly, never** (of a play):
What the map says of a play, from the map after it. **Free**: every way alive before is still
alive; made at once. **Costly**: a way died or lost a piece, but every piece of the goal still
has a way; valued made and not made. **Never**: a piece of the goal has no way; not proposed.
_Avoid_: safe, risky, bad

**Range**, **floor**, **ceiling**:
The answer of an analysis: the floor is the best odds over what the solver explored, never
above the truth; the ceiling is never below it; they meet when everything was explored. The
solver works on whatever could still move the answer most and stops when the range is narrow
enough or at the budget ([ADR 0011](docs/adr/0011-the-odds-are-a-range.md)). Never sampled.
A draw group not valued yet is **open**: the floor counts it for nothing, the ceiling for its
**own ceiling**, the goal's ceiling at the group's position (after its outcome). An open group
whose own ceiling is 0 is **closed** without being valued. A way not followed yet is an
**open way**: a way to the goal at a read, or, at any depth, a way to the first need not
holding of a way followed (ADR 0014); the floor counts it for nothing, the ceiling for the
ceiling at its read.
A chance step's draw groups not listed yet are its **unlisted draw groups**, counted
together: nothing in the floor, their chance times the ceiling there in the ceiling. The **width** is how narrow the range must be to stop (1 percentage point
to start). The ceiling is above every line the map holds; a missed line can be above it. A
**hole** (a card of the player's decklist with a word the map can't read yet, ADR 0009) may be
such a line, so with one the ceiling is the goal's ceiling at the node.
_Avoid_: estimate, About, confidence interval, margin of error

**Word list**:
Every word of the card DSL with a row for each value its fields can hold, as relevance reads it: what
it moves, changes and needs, **nothing** (and why), or **not known** (what is missing) (ADR 0009,
pillar 8; `solver/src/solver/words.md`, written by its test).
_Avoid_: holes list (the map of ways' own, gone), unsupported words, gaps list

**Not answered yet**:
A goal the line rules can't answer so far; the page shows "Not available yet".
_Avoid_: not covered

**Spent**:
Of an out: it can't be used again this turn (its Ability used, the turn's Supporter played,
no copy left that could still reach play); its requirements stop making outs. Never undone
later in the turn.
_Avoid_: used up, exhausted

**Covered**:
Of a requirement: the hand already holds enough to meet it for every use left this turn.
Unlike spent, a later shuffle of the hand can undo it.
_Avoid_: satisfied, met (for every use left)

**Sure out**:
A drawn card that by itself gets one of the goal's cards into the hand for sure: the goal card
itself, or a search that can find one while a copy is still in the deck (Ultra Ball only when
the hand has enough other cards to pay its cost). A draw's groups count the sure outs it
gives against the goal cards still missing.
_Avoid_: guaranteed out, hit

**Line rule**:
A rule that proposes plays toward a goal the way a player thinks of them, by what cards do,
never by their names: "search for what's missing", "thin before the shuffle". The solver
tries only the lines its line rules propose. A **getting rule** gets the cards the ways left
need into the hand (search the deck or the discard pile, draw, thin), the same for every goal;
a **board rule** uses them for one piece (bench, evolve, attach, retreat, switch).
_Avoid_: heuristic, macro move, strategy

**Draw group**:
The outcomes of a chance step (a draw, or which cards are prized) that the line rules can't
tell apart, valued once, with one chance from the closed form. Named by its outs: "Riolu and
a search", "No outs", by its thinnable cards when the draw kept them apart ("No outs,
Hariyama drawn"), and by its thinning cards when its line thins ("Basic Fighting Energy,
1 thinning card"). The line tree shows groups with the same name and odds as one entry.
On the map (M6c), a chance step's groups start **coarse**, keeping apart only the cards the
goal's ceiling reads (the goal's own cards) and counting the rest together, and **split on
demand**: when a play on a line in a group reads a card the group counts together (names,
counts or tests it), or a later chance step on it keeps one apart, the group splits by that card's class, never finer than the **lookup** keeps
cards apart (two hands whose cards hit the same nodes). A coarse group is a real group: a line
whose plays don't depend on what it counts together has the same odds in every hand of it
([ADR 0012](docs/adr/0012-draw-groups-split-on-demand.md)). Its ceiling is its own (the
goal's, the same in every hand of it) until its lines reach it; lines that close below it
split it into the lookup's groups. A group above a chance step on its line keeps apart every
class the step does, so when the step's groups split by a class, the group above splits by
it first (bottom up).
In the forward search (M6d) a group starts coarse the same way, and a line's odds count for it by the same rule, but
it splits first by the classes whose cards have most often closed a group, while it is likely enough
(ADR 0012, "In the forward search").
_Avoid_: bucket, class (that was the old search's word), outcome group

**The rest**:
At a draw, every card that is no card the ways left need, no out not spent, no requirement
card of one, and that no line rule can play or read this turn. Draw groups count the rest as
one number, whatever a card's own effect. A card of the rest is **harmless** when it may also
be played as thinning before a shuffle (its play changes nothing). Decided in the speed-up
session (#60), built in M6b 39; the reference search's draws still count only harmless cards
together.
_Avoid_: junk, dead cards, non-outs (an out that is spent is in the rest too)

**Harmless stack**:
For a draw inside earlier draws' groups, the cards each of those draws counted together as
harmless, outermost first. Each later draw must count each entry's cards all together, or a
group's value wouldn't be exact (`NotExact`). Reports carry it for each draw and for an error.
_Avoid_: harmless list, inert stack

**Solver section**:
The part of a report's goal that says how the solver got
its answer: each draw's groups and the source of each (the line rules behind its line), or
for an error the harmless stack where it was raised.
_Avoid_: debug info, trace (the trace is the `trace` feature's printout, not in reports)

**Missed line**:
A line that does better than the solver's answer but that no line rule proposes. **Reported**
when a player's feedback says so; **known** once the owner confirms it or the tests find it,
and then listed until a new line rule covers it or it is accepted.
_Avoid_: known gap, bug (it's a missing rule)

**Skipped line**:
A line the line rules proposed but the engine refused a step of (a command, a choice's answer,
a draw group's example hand), so it was dropped and the analysis carried on with the other
lines ([ADR 0007](docs/adr/0007-refused-line-skipped.md)). The odds may be low, never too
high. The page says "1 line couldn't be checked"; reports carry the card, the step and the
reason.
_Avoid_: refused line (the refusal is the engine's; the line is skipped), failed line, error

**Thinning**:
Getting cards out of the deck the player will draw from, so a draw finds an out more often:
playing cards from the hand before a Supporter shuffles the hand back, or searching cards out.
_Avoid_: dumping, deck thinning (just "thinning")

**Free thin**:
A play of a card from the hand before a shuffle-and-draw Supporter that no way left loses
anything by: the card is no piece and no out requires it (a Basic an out requires only by name
in play is benched too, while the Bench keeps room, when its out can never help; one whose out
can help is benched as a requirement, at every level; a card an out requires as a cost is not), what it spends (the attachment, a
Bench spot) no way needs, and what it changes no way reads or can only help. A Tool or a
Stadium is judged by what it does: applied by the engine on this board, it lowers nothing a
way left can do (no cost a way pays rises, no play a way needs is blocked, no Pokémon a way reads
leaves play), and no recovery out not spent could take back a card a way wants that it puts in
the discard pile; a Stadium also needs the goal to want none in play and no other Stadium of the
decklist to be a way (owner, 2026-12-10). Always made (at the two levels with harmless plays),
one rule for every goal. A **costly thin** spends or worsens something a way could use (the last
Bench spot, a Tool slot, the turn's Stadium play another Stadium way wants, the Stadium in play a
way reads, a cost that goes up), ways being left after it: valued made and kept, the better kept.
A play that leaves no way is never made.
(The specs and code also say **harmless play**.)
_Avoid_: dump

**Thinning option**:
How much thinning an analysis tries, set with its goal: **All thinning**, **No thinning
searches** (no search played only to thin, such as one played before a shuffle taking no card a
way needs; no thinnable cards kept apart; what a goal stored
without a level runs at) or **No thinning** (no harmless plays before a shuffle either; where the
goal builder starts). A lower level only drops lines, so its
odds can be lower, never higher; the page says so under the odds.
_Avoid_: thinning mode, thinning setting, speed setting

**Thinnable**:
Of a card in the deck that helps nothing this turn: a search still usable this turn could
take it out as thinning. A **thinning card** is one a line did thin. Draw groups keep apart
how many thinnable cards stay in the deck, only up to what the rest of the turn could still
use ("enough left"); a group that kept them apart names them as drawn ("No outs, Hariyama
drawn"), and the line tree shows that where it tells entries apart. After the turn's last
possible draw nothing is thinnable.
_Avoid_: thin target, junk card, non-out (too wide: most non-outs are no search's)

**Forward search**:
The solver being built to replace the line rules: it tries every relevant play in every order on the
engine and averages over every draw, the likeliest hands first.
_Avoid_: brute force

**Plain reference**:
The exhaustive search with every speed-up off that reads what a card does: what the forward search's
odds are checked against on small boards, so a wrong description can't agree with itself.

**Relevant** / **ignored** (cards and plays):
Relevant: it can matter to the goal for the rest of this turn, by the graph walked back from the
goal. Ignored: everything else. Ignored cards of one **kind** are alike for the rest of the turn,
and a draw counts them together.

**Line**:
One sequence of play that reaches (or tries to reach) a goal, shown as a game record.
_Avoid_: path, combo, sequence

**Line tree**:
The solver's answer from a node: at each of the player's decisions the options its line
rules offered, each with its odds, the best one first; at each chance step its draw groups,
each with its chance and its best continuation. Each path through it is a line, and it is
shown one line at a time.
_Avoid_: plan, strategy, game tree

**Position cap**:
The most positions the solver may visit before it gives up with "Too big for now": the budget
in positions, so the same goal gives up or not on any machine. On the page a safety limit
sized by the browser's memory, not by time (M6b 47), with a **memory cap** beside it (the WASM
memory a run may hold); the tests keep their own, lower one.
_Avoid_: timeout, limit (that's the engine's)

**Positions baseline**:
The line rules' odds on each kept node (the small boards, the real nodes, the report
fixtures) and the positions they visited, when the one model's build started. The tests
compare with it: a node that answered then must still answer, with odds no lower, and the
rises show where the positions go.
_Avoid_: benchmark, timing (it counts positions, not seconds)

**Goldfish**:
Playing a deck with no opponent interaction, to see how it sets up. From a decklist alone the
opponent is a passive opponent.
_Avoid_: solo play, sandbox

**Passive opponent**:
The opponent when a game starts from a decklist alone: a 60-card deck of unknown cards in deck,
hand and prizes plus a placeholder Pokémon in the Active Spot, and every turn just a draw and
the end of the turn.

**Placeholder Pokémon**:
A made-up Basic with no attacks, Ability or Weakness, shown as "Opponent's Pokémon": the
passive opponent's Active. The only card not from the card data.

**Sequencing**:
Players' word for the order cards are played in within a turn. Not a name for goals that span
several turns.

**Clairvoyant**:
Allowed to see hidden information (deck order, prizes). The solver never is; a real player
can't do it.

## Decklist drilling

**Drill question**:
One question on the Decklist drilling page: some cards of a real deck, and either "which archetype?" or
"how many copies of this card?", or how much Energy, or which of four cards it is likely to play.
_Avoid_: question alone (that is the import's), quiz

**Mulligan question**:
A drill question that asks "which archetype?" from an opponent's mulligan: it shows no Basic Pokémon, and can show Energy.
_Avoid_: archetype question for one of these (that one shows a Basic)

**Kind** (of a Pokémon):
One of several different cards that share a name, such as the two Dunsparce. Prints with the same
text are the same kind.
_Avoid_: print (one kind can have many), version

**Archetype**:
What sort of deck a list is, by the name Limitless gives it, such as "Mega Rayquaza". Its "Other" is
not one.
_Avoid_: variant, build (a list within an archetype)

**Right answer**:
Every answer to a drill question that is reasonable from the cards shown. There can be several, and
any of them scores.
_Avoid_: correct deck, the answer (as if there were one)

**Misfit**:
A card shown that doesn't fit the archetype a player picked: its lists rarely play it, or rarely with another card
shown, and the right answer's do.
_Avoid_: wrong card, clue (that is what settles the right answer)

**Difficulty** (of a drill question):
Easy, medium, hard or very hard, set by the question itself, not by how players do. Every count question is very hard.
_Avoid_: level

**Set** (of drill questions):
All the drill questions the site serves for one day, with the mixed batches. The next day's replaces it.
_Avoid_: pool, bank

**Daily**:
The few drill questions everyone gets on a date, in a fixed shape that gets harder.
_Avoid_: daily set (a set is all of a day's questions), challenge, puzzle

**Endless**:
Drilling one question after another for as long as the player likes, beside the daily.
_Avoid_: practice mode, free play

**Days in a row**:
How many dailies a player has finished without missing a date, whatever the scores.
_Avoid_: streak (that is endless's right answers in a row)

**Mixed batch**:
20 drill questions of every type, ready to ask in order, with archetypes as often as they are played.
_Avoid_: quiz, round

**Thing** (a drill question is about):
What a drill question teaches: its type, archetype, card and other card. A missed one comes back
with other cards shown.
_Avoid_: topic, item

**Drill sheet**:
The local page where the owner judges drill questions and marks the bad ones. Not on the site.
_Avoid_: review sheet alone (that is the draft cards')

**Deck fact**:
How one card in a deck changes the odds of another, within an archetype, such as "Dragapult with
Blaziken ex rarely plays Crushing Hammer". It is a drill question's why.
_Avoid_: clue (that is the import's), insight, tell

**Tech**:
A card that some of an archetype's lists play, 5 to 40% of the distinct ones. The rest play without it.
_Avoid_: tech card for a card most lists play, one-of

## Cards

**Print**:
One printing of a card, named by set code and number as PTCG Live lists it (`TEF-23`).
Reprints with identical game text collapse to one card.
_Avoid_: card ID (in UI text), version

**Live ID**:
The ID PTCG Live's log export "with Pokémon IDs" writes before each card's name
(`(sv6-5_38) Fezandipiti ex`): the card data's set ID with "pt" written "-", and the number.
It names a print (`SFA-38`), so it settles the print and tells copies of different text apart.
_Avoid_: card ID, Pokémon ID (it names Trainers and Energy too)

**Support**:
Whether porylabs models a card's effect: supported, or unsupported (treated as blank: it can
be played but does nothing). Shown to users. A card is supported when every part an offered
analysis could read has its effect ([ADR 0006](docs/adr/0006-support-relative-to-offered-analyses.md));
a Pokémon with such a part missing (its Ability, an attack) is unsupported, only those parts
are blank, and the site names them.
_Avoid_: card status (it has two parts), unmodeled (in UI text)

**Vanilla**:
An attack with printed damage and no text (Sprigatito ex's Scratch), or a card whose attacks
are all like that and that has no Ability or rules text. The engine runs vanilla attacks
without a card file; any other attack needs its effect in the Pokémon's card file, or the
engine rejects it (`AttackUnsupported`).
_Avoid_: plain, simple (for these)

**Template**:
A card text, word for word, whose effect porylabs knows, so every card printing exactly
that text is supported and verified with no card file of its own (Special Condition:
"Your opponent's Active Pokémon is now Poisoned."). The owner approves each template; near
misses ("… is now Burned and Confused.") don't match.
_Avoid_: pattern, rule (for these)

**Card file**:
One Rust file per card under `solver/src/cards/<set>/`, keyed by the card's display print:
its effect in the `card!` DSL, any one-off hook, and its tests.
_Avoid_: card script (the script is one part of it), effect file

**Script**:
A card effect's steps in order, as the card file's DSL builds them (search, reveal, put
into the hand, shuffle). Plain data, so a half-run effect can be held or cloned.
_Avoid_: program, closure

**Cost** (of a card):
What a card's text makes a condition of playing it, done as part of playing it (Ultra
Ball's "only if you discard 2 other cards"). When it can't be paid, the card can't be
played (`ConditionNotMet`). Not an attack's Energy cost.
_Avoid_: requirement, precondition

**Review**:
Whether a supported card's effect has been checked: verified (no text, an approved template,
or reviewed by the owner) or draft (live, not yet reviewed). Users see "Not yet reviewed" on
draft cards.
