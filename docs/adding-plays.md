# Adding plays, set-up boards and the recorder

How a player adds to a record in the replay view: playing on from any position with the engine,
changing the table by hand, setting up a board for a question, and recording a game as they watch
it. Settled with the owner (grill, 2026-12-22/23); why it isn't Explore again:
[ADR 0018](adr/0018-adding-plays-to-a-record.md). Milestones M9.1 to M9.3 in `ROADMAP.md`.
Nothing here is built yet.

It is one feature: **adding actions to a record from the node you're on**. Trying another play,
setting up a question and recording a game differ only in where you start and who picks the draws.

## Playing

- As in PTCG Live: tap a card and see what it can do where it is, **legal plays only** (a Pokémon in
  hand never shows its attacks). The engine runs the play and stops at each choice and chance step.
- You name what happened: the cards drawn, a search's picks, heads or tails.
- With a decklist, a search picks from it. Without one, you pick any card (below, "The card picker").
- Attacks apply the engine's damage without asking. Tap the damage to correct it; the correction is
  By hand.
- There is no bot. The opponent does only what you enter.

## By hand

Tools that change the table outside the engine: move a card anywhere, add or remove damage counters,
Special Conditions, name an unknown card, and the other common effects. They cover:
- **unsupported cards**: clearly labelled, they do nothing by themselves, and you do their effect by
  hand;
- **corrections**, where the engine and the table disagree;
- **illegal plays**: shortcuts while recording, corrected later. They never appear among a card's
  legal plays.

The log marks these actions "By hand". Odds carry **no asterisk**: the solver plays forward from the
table as it stands, so an earlier illegal play doesn't matter to it. This replaces the cheats toolbox
and its asterisk.

## Branches and fixes

- Playing from any position but the end of a line starts a **branch**. The game itself is untouched.
- The game is fixed from the log: each action has **Edit**, **Add before** and **Delete**. The later
  actions are replayed on top. Any that no longer fit are kept and flagged, never deleted.
- **Undo** takes back what you just did.

## Set-up boards

For a calculation question with no game behind it. Two ways in:
- **A new board**, from an empty decklist or a pasted or saved one. Cards go straight into play, the
  hand, the discard pile, the prizes and the deck.
- **A branch off a game**, its piles then rearranged by hand.

With a decklist, every card not placed is in the deck or the prizes. With an empty one, you type the
cards that matter and a deck size, and the rest are **blank cards** that do nothing.

It is the start of your turn, after your draw, with nothing used and every Pokémon in play since an
earlier turn. Two switches change that: **Supporter already played**, and **one of your Pokémon was
Knocked Out last turn**. There are no others (owner: no more options than needed): to have attached,
retreated, used an Ability or just played a Pokémon, set the board up before it and play it.

The opponent has the placeholder Pokémon in the Active Spot until a real one is placed.

In the record it is still a new game (`docs/game-format.md`, "Start"): the first action places
everything. The queries must be able to answer from that action (what came into play when, the two
switches).

## When analysis is off

It says why, and what would turn it on:
- the player whose turn it is has unknown cards in hand;
- their deck isn't fully known (no complete decklist);
- the position can't be real (five copies of a card that isn't a Basic Energy, more Benched Pokémon
  than allowed);
- the game is still being recorded.

## The recorder

The aim is to stand behind a player at a tournament and record the game on a phone as it happens.
Practice comes first, on videos that can be paused.

- **For a phone, held in the hand:** big targets, little typing, the board always on screen, and an
  **End turn** button always there. It works on a computer too.
- **Perspective**, picked at the start: one player's (in person: their hand is filled in, with gaps),
  or both (a stream that shows both hands). The opponent's cards get their names as they're played.
- **The decklist is optional.** Cards you name collect as the cards seen so far. A full list can be
  added at any time and is checked against what was played. The rest is never guessed.
- **Nothing holds you up.** The draw for turn happens by itself. Draws go into the hand at once as
  unknown cards, which you name in any order while recording goes on.
- **A search has three answers:** the card they took, **something, but not known what**, and
  **nothing**.
- **Playing a card that wasn't recorded in their hand:** it was one of their unknown cards. You may say
  which ("from Poké Pad, turn 2", "drawn, turn 3"), then or later, or "Not sure". The app never decides.
- **Not filled in** lists the gaps and jumps to each. Naming a card names it at every later position,
  until it's shuffled away.
- **No odds until "Finish recording"**, and the page says it isn't for use during your own match.
- **Offline:** once the site has been opened, recording works with no signal and saves on the device
  after every tap. Card images not loaded before show as plain cards with the name. If keeping the site
  on the phone proves more than a small job, it doesn't hold up the recorder.
- Players are "Player 1" and "Player 2" (or You and Opponent), never names.

### The card picker

1. The cards that player has already used, most recent first.
2. Typing searches every Standard card, ordered by how much it's played in Standard and by what this
   deck is likely to hold given the cards seen (the model of ADR 0016).

The second order is an exception to "no public tool predicts the deck" (owner, 2026-12-23): it only
orders the picker. It never names a deck, shows odds or lists what it expects. It comes from Limitless
results, so it waits for their answer; until then the order is Standard play alone. Cards that share a
name but not their text are picked by picture.

## Card coverage

`Support` is relative to the analyses offered ([ADR 0006](adr/0006-support-relative-to-offered-analyses.md)),
which is too weak for playing a card: here **every** part must work. So this needs a second reading of
the card files, "works in play", beside support.

On 2026-12-22, 436 of 2,175 cards were supported. In the 50 test decklists that was 69% of the cards by
count, no list was complete, and 108 different cards were missing. "Works in play" may add to the 108.
They are written first, beside M9.1 and M9.2, then the rest in ranking order. Every card is the goal;
nothing waits for it.

## Open, to settle when its ticket is written

- How a record holds "one of these unknown cards, not sure which" without a guess (ADR 0001).
- An all-seeing record with unknown cards in it, for a game recorded from both perspectives.
- The `byHand` action's shape in the format, and the first action of a set-up board.
