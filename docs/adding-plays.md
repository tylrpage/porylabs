# Adding plays, set-up boards and the recorder

How a player adds to a record in the replay view: playing on from any position with the engine,
changing the table by hand, setting up a board for a question, and recording a game as they watch
it. Settled with the owner (grill, 2026-12-22/23); why it isn't Explore again:
[ADR 0018](adr/0018-adding-plays-to-a-record.md). Milestones M9.1 to M9.3 in `ROADMAP.md`.
Built so far: damage counters, moving cards and Special Conditions by hand, and naming an unknown card
("By hand", Built), goals on a branch and removing a branch or a board ("Branches and fixes"), and a board set up from a decklist, with none, or from
a position, with its two dropdowns, its first-turn choice and the opponent's turn to start on ("Set-up boards", Built), and the Calculate tab saying why it is off ("When analysis
is off", Built), and playing an attack or the end of the turn with the engine ("Playing", Built).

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

**Built: attacks and the end of the turn** (M9.2 01), at any position of a game, a branch or a set-up board, for
the player whose turn it is. Rust's `engine::play_on` answers from the record, the node and the moves so far, and
keeps nothing between calls: what it waits for, and once the play is over its actions. They are the actions a
`Session` writes anywhere; nothing in the rules asks whether the page is playing.
- **Play** in the row under the timeline opens the panel (`PlayPanel.tsx`, `usePlaying.ts`), beside By hand: one of
  the two is on at a time. **Tap the Active Pokémon** of the player whose turn it is for its attacks. One that can't
  be used is off and says why. The other Pokémon have none.
- **End turn** ends it. Where the attack is already done, or the turn has ended, the button is **Go on** or
  **Next turn**: what the rules still owe there.
- **What it asks:** a card on the table (a tap, or its button), yes or no, heads or tails, and which cards were drawn or
  taken as Prize cards, one at a time from the cards they can be. A card the record's player can't see isn't asked:
  the opponent's draw and their Prize cards go in as not known.
- **A play is kept whole.** It ends when the next player can act, or the game is over: the attack, the Knock Outs with
  their Prize cards and the new Active, Pokémon Checkup, the next turn and its draw. Until then nothing is in the
  record, and **Cancel** drops it. Its first node has `startsPlay` (`docs/game-format.md`), which only the page reads: **Undo**
  takes back all of the last play, after a reload or from a file too. The caption and the log tag its actions "Play".
- **Prize cards the record names and the player hadn't seen** (a Live log names one only when it is taken, which may be
  later) are forgotten by the play's first action: from there any card they haven't seen may be a prize.
- **What it can't do yet** says so and offers **Set up from here**: an attack whose text isn't supported, and an answer
  the page can't ask (a search's picks, which cards are prized, one of several effects). So does an attack that asks
  what a card nobody has named is: the engine never takes it for no card.
- **An all-seeing record** is played on under Both players: seen as one player, it would ask for cards the board hides.
- Change answers moves plays as it moves changes by hand, and counts the ones that go.
- Not built: every other play (a card from the hand, an Ability, a retreat), correcting an attack's damage, and what the
  turn has used, in the panel's third row.

## By hand

**On set-up boards only** (owner, 2026-12-24; not built yet, the tools still work in games): a game or a branch is changed by playing on, and a table is
rearranged on a set-up board, which **Set up from here** makes from any position. So there are two kinds of branch: one you
played on, and a set-up board. Naming an unknown card stays in games, as an action of its own. A Replay that already has changes by hand
still opens and shows them. The recorder brings the tools back, for itself only.
On a board, By hand on is setting it up, off is playing on from it. You can go back to setting it up at any time: when something was played on
the board, the first change asks, since it deletes the plays, goals and notes made after it. Below, "from any position" is the
older rule.

Tools that change the table outside the engine: move a card anywhere, add or remove damage counters,
Special Conditions, change a card that has the wrong name, and the other common effects. They cover:
- **unsupported cards**: clearly labelled, they do nothing by themselves, and you do their effect by
  hand;
- **corrections**, where the engine and the table disagree;
- **illegal plays**: shortcuts while recording, corrected later. They never appear among a card's
  legal plays.

The log marks these actions "By hand". Odds carry **no asterisk**: the solver plays forward from the
table as it stands, so an earlier illegal play doesn't matter to it. This replaces the cheats toolbox
and its asterisk.

**A normal play counts, a change by hand doesn't** (owner, 2026-12-23). Attaching from the hand or
playing a Supporter as a play uses the turn's attachment or Supporter, for the player and the solver;
playing a card is always a play, even an unsupported one whose effect is then done by hand. A change by
hand only edits the table and uses none of the turn's limits. The page makes clear which of the two
you're doing. (Built as plays so far: attacks and the end of the turn. Everything else is still by hand.)

A Pokémon put into play by hand during a game counts as **just played**: it can't evolve that turn. By
hand mostly stands in for an effect that puts Pokémon onto the Bench.

**Built: damage counters** (M9.1 02). The record's action is `byHand` (`docs/game-format.md`); Rust's
`game::add_by_hand` adds one after any node and refuses, saying why, what the fold refuses or what
changes nothing. The rest of the site's half is in `web/src/pages/Replay.tsx`:
- **By hand** in the row under the timeline opens the panel (`ByHandPanel.tsx`), on every Replay and
  finished import, not at an import's questions or on a line of a goal's tree. With no tool picked,
  taps open close-ups as usual.
- Each tap is an action of its own. −50 on a Pokémon with 10 damage takes off the 10, and the log says so.
- **Undo** takes back the record's newest change, while it's on the line shown; its note and goals go
  with it. It works after a reload too.
- **A finished import** is made again from its log each time it opens, so once something is added to
  it, its session keeps the record itself (`added`). Change answers moves each change to the rebuilt
  game when every action up to where it was made is the same there but for the prints; the rest are
  counted in the warning before Finish.
- What the rules read as "the action just before" passes over a change by hand: a triggered Ability
  still waits after one, and a Knock Out by an attack's damage stays the attack's.

**Built: moving cards** (M9.1 03). `game::move_by_hand` takes a card, a whole Pokémon or a card from the
deck, and a place, and writes the changes; `Zone::every` is the list of places, and a test tries every
pair. In the page, `web/src/replay/moving.ts` says what each tap does. What the table can't hold is
refused, saying why; what the rules forbid is not:
- A card goes only to its **owner's side**, or onto any Pokémon.
- A card the record doesn't name can't go where everyone sees it (a set-up's face-down cards aside).
- The last card of a Pokémon can't leave what is attached to it: move the whole Pokémon.
- The Active Spot holds one. A **Benched Pokémon sent to a taken Active Spot switches** with it, and so
  does the Active tapped onto a Benched one.
- The table has one place for a **Stadium**: with one there, move that one first.
- A Pokémon out of play by hand and back is a new one, just played. Moved between the Active Spot and
  the Bench it's the same one.
- A move **fires no triggers**: no "when you play this Pokémon" or "when you attach". An Energy attached
  or a Stadium put down by hand uses nothing for the turn.
- **Damage counters** go with a whole Pokémon within play; put onto another Pokémon as its Evolution,
  they don't.
- A known card put into the **prizes** by hand is one the player saw go in: it's face up in their list,
  and the odds never count it as in the deck.
  The other player didn't see which card it was: from a hand they knew cards of, they forget those
  (`docs/game-format.md`, "Projection").
- Taking prizes in play when some are known this way and others aren't is a chance over the whole set, as any
  (`docs/engine.md`, "Taking Prize cards"). The odds take unknown ones first.
- After Change answers, a move the rebuilt table can't hold (its card is now a prize) is counted as lost.

**Built: Special Conditions** (M9.1 04). Each toggle of the **Conditions** tool is a `condition` change of its
own. The fold makes Asleep, Confused and Paralyzed replace each other. Paralysis put on by hand ends as any
does, from the turn it was put on in.

**Built: naming a card** (M9.1 04). The record knowing a card and the player having seen it are separate facts,
and the odds read only the second.
- **Where it's written:** a name isn't a play or a change to the table, so it makes no action and no branch.
  It is a `nameCard` change in the action the position is after, and holds at every later position of every
  line from there, until the card is shuffled away. Earlier positions don't have it.
- **What it's picked from:** the owner's decklist when the record has one, else every Standard card, by name
  and picture, starting with their cards already known in the game.
- **Which card:** the Prize cards as they were set, and the unknown hand of the opponent in your record, can't be
  told apart. The name goes to the first the rest of the game fits, one the game later shows to be that card
  before the others. A player's own cards that came off the deck at different times can be (it weighs what is
  prized), so they are listed apart and one is picked. A card still among the unknown ones of a
  deck isn't a card of the table yet, so it can't be named there.
- **Refused, with a reason** (`game::name_card`): more copies than the decklist holds at any position
  since the card came off it, counting the ones that went back into the deck; a card the game shows to be another, or that the deck didn't have
  left when it came off; a card the record already names.
- **What the player knows** (`project`): a named card is theirs to know once they have seen it: it was in their
  hand, or face up, or one of their prizes when they looked through their deck. So naming a prize before their first
  deck search changes no odds, and from the search on the odds use it. A card that becomes a prize unseen after a
  search is unknown until the next one. A card of their own they had seen before it was named counts as known since it
  came off the deck.
- **Undo** takes back the last name given at the position shown, before anything else.
- **Change answers** gives each name again where the game up to it is the same; the rest are counted in the
  warning before Finish.

## The layout

Picked by the owner from three on a throwaway page (#291, 2026-12-23), for a game and a set-up board
alike: **tools under the board**. The other two were the actions in a card's close-up (it covers the
board) and a tray with the tapped card's plays and by-hand actions together.

The panel under the board has three rows and one height, so the board never changes size:

1. The **Play / By hand** switch, **Undo**, **End turn**, and **Remove** on a branch or a set-up board. A set-up board has no switch (everything
   there is by hand) and no End turn.
2. **Play:** the tapped card's legal plays, or why it has none ("Supporter already played this turn").
   **By hand:** the tools, **Move**, **Damage**, **Conditions** and **Add**.
3. **Play:** what the turn has used (Energy, Supporter, Retreat). **By hand:** the tool's own options.

A line over the board says what the next tap does ("Dipplin: tap where it goes") with **Cancel**. A
set-up board has rows under it with whose turn it is, "This is my first turn" and the two dropdowns, there whatever the tool: Place is on from the start, so in
the line itself they would never be seen.

**The tools:**
- **Move:** tap a card, then where it goes. While a card is picked up, the third row has its own actions:
  **Change card** (it has the wrong name), **Cards on it** (take off an Energy or a Tool) and **Look**
  (its close-up). Tapping a pile lists its cards to pick one from. Into a deck asks: on top, shuffle in
  or on the bottom.
- **Damage:** pick an amount (+10, +50, +100, −10, −50), then tap Pokémon; each tap does it again.
- **Conditions:** five toggles that show and change what the **Active Pokémon** has now. The Active they
  are for glows and is named over the board; tapping the other Active switches to it.
- **Add:** pick a card once, then tap where each copy goes.

**Naming an unknown card is on the Play side** (owner, 2026-12-23): it is the one thing an unknown card
can do. It isn't a change to the table, uses nothing for the turn and isn't marked By hand. Where there
is no Play side (a set-up board), **Name it** is among the picked-up card's actions in Move. It is there everywhere
until the Play side has the hand's plays.

As built so far, the switch is two buttons in the row under the timeline, **Play** and **By hand**, and a set-up board
has both: Place stays off once something was played, until Undo takes it back.

## Branches and fixes

- Playing from any position but the end of a line starts a **branch**. The game itself is untouched.
- **Goals on a branch** (M9.1 05, built): a goal is asked at a position. Which line of the record it is on, and
  whether changes by hand led to it, is never asked, so the same table with the same facts of the turn has the
  same odds by plays or by hand. A goal set on a branch is saved with the Replay like any other.
  - In the setup, going first or second is what the **line through the position** says, not the main line: on a
    branch that leaves the game before anyone chose, the goal asks.
  - From the end of your turn to the start of your next, no goal is asked, whatever led to the position: the end
    itself, Pokémon Checkup, a change by hand or a name given since (owner, M9.1 12). None of them is carried back to
    before the end. What the tab says there: `docs/replay-viewer.md`, "The Calculate tab".
  - A line opened from a line tree isn't in the Replay and takes no goals.
- The game is fixed from the log: each action has **Edit**, **Add before** and **Delete**. The later
  actions are replayed on top. Any that no longer fit are kept and flagged, never deleted.
- **Undo** takes back what you just did.
- **Remove** takes out a whole branch or set-up board, whatever was added since (below).

**Built: removing a branch or a board** (M9.1 16; owner, #297). **Remove branch** or **Remove board**, beside Undo in both
panels, while the position shown is on one.
- **Which one:** the branch nearest to the position, from its first action on, with the branches off it. So on a branch of
  a branch only that one goes. On a set-up board that is the board and everything added to it, unless the position is on a branch of the board's.
- **The record's main line has none:** the game, what was added past its end, and the board a record starts with.
- **It asks first**, and says what goes: the plays (each counted once, whatever its actions), the changes by hand, the names
  given to unknown cards, the goals and the notes. Undo can't bring them back, and goes on taking back only the newest change left.
- **Everything else stays as it is:** the same tables, goals, notes and links. Nodes after the branch get new numbers, and the
  goals, notes and `setUpFrom` follow them. A goal whose node has a new number is asked again when its position is next shown.
- **A board set up from a position that went** stays, as after Change answers, and no longer says where it came from. The log
  lists it as a branch at the first action.
- **After it** the page shows the position the branch left from, or for a board the last position of the main line.

## Set-up boards

For a calculation question with no game behind it. Two ways in:
- **A new board**, from an empty decklist or a pasted or saved one. Cards go straight into play, the
  hand, the discard pile, the prizes and the deck.
- **Set up from here**, off a position in a game: a branch that starts as a copy of that table, then
  rearranged. It is a set-up board like a new one: the turn starts afresh.

**The deck and the prizes** follow the rules the odds already have, with no option of their own (owner,
2026-12-23):
- Prizes you place are known to the player.
- With a decklist, a card not placed is in the deck or the prizes, not yet searched: the odds weigh each
  unseen card's chance of being prized.
- With an empty decklist, you type the cards that matter into the deck and its size, and the rest are
  **blank cards**. Cards put in the deck are in the deck: "20 cards left, 3 outs" is exactly that. The
  prizes are unknown, and the page says the odds count none of the outs as prized.

A blank card has no name, type or text. It is a card like any other to the engine: it can be drawn,
discarded for a cost and shuffled back.

It is the start of your turn, after your draw, with nothing used and every Pokémon in play since an
earlier turn, and a later turn of the game, with no first-turn limits, unless you say it's your first (below). Two dropdowns change that: **Supporter already played**, and **one of your Pokémon was
Knocked Out last turn** (by damage from an attack). Each is **No**, **Yes**, or **Yes, this card…**,
picked from the discard pile, for the few cards that ask which. With a plain Yes, a card that asks which
isn't answered: the page names it and suggests picking one. There are no others (owner: no more options than needed): to have attached,
retreated, used an Ability or just played a Pokémon, set the board up before it and play it.

The opponent has the placeholder Pokémon in the Active Spot until a real one is placed.

**The dropdowns are for now** (owner, 2026-12-24): each goes once playing covers it, so that the log says what happened. Knocked Out
last turn: play the opponent's attack. Supporter already played: play the Supporter on the board. Set up from here still copies both facts
from the game, and shows them.

**Starting on the opponent's turn** (owner, 2026-12-24; Built, below): a board may also be set up on the opponent's
turn. You play their attack with the engine, end their turn, name your draw and ask on your own turn. What lasts into it
(Itchy Pollen's Items, an attack that stops a retreat) and a Knock Out last turn then come from the history, with no
switch for each. On a board that starts on your turn an attack that may have been used last turn counts as not used and
the page names it, so the odds can be too high there: accepted by the owner.

In the record it is still a new game (`docs/game-format.md`, "Start"): the first action places
everything. The queries must be able to answer from that action (what came into play when, the two
switches).

**Built: a new board from a decklist** (M9.1 06). New has **Set up a board**; Rust's `game::new_board`,
`place_cards` and `placed_cards` (`game/set_up.rs`) make the record, and `web/src/replay/setUp.ts` says what a
tapped place takes.
- **The action** is `setUp`, all its cards `fromDeck` changes. It belongs to a turn before the one it leaves the
  board in, so every question about this turn (what was played, attached, evolved, used) and about when a Pokémon
  came into play is answered by the queries as they are. Nothing asks whether a board was set up.
- **Place** is the tool a new board opens with. A tap opens the place's cards: what is there, to take off, and what
  can go there, from what is left of your decklist or, for the opponent, from every Standard card. On a Pokémon:
  its Evolutions, Energy and Tools. An evolved Pokémon can be placed without the cards under it.
- **The prizes** start as 6 unknown cards. Placing one says which one of them is; taking an unknown one off
  means fewer are left. The opponent's hand can hold unknown cards too. Until they are placed they are weighed as in any game before a deck search.
- **The opponent's hand** starts empty. Before the first card file that reads its size (Noivern's Tuning Echo), a hand
  nobody touched has to count as not known there, not as 0 (owner, 2026-12-24).
- **The Lost Zone** is never offered, here or in Move: no Standard card uses it (owner, 2026-12-24). A record may still hold cards there.
- **It can change** until something is added after it, by hand too (a move, a name). Undo that and it can again.
  A goal on the board is asked again after each change.
- **What isn't stated** is found by one question, `queries::knows_turn`: does the record hold anything from before
  that turn's end? Where it doesn't:
  - a text that asks about a **Knock Out last turn** can't be used (`Reason::NotStated`), and the odds leave the whole
    Ability, attack or Trainer text out, wherever in it the question stands. The dropdown states it for the player
    whose board it is, so this is left for the opponent's cards;
  - an **attack that may have been used last turn**, whose effect would last into this one, counts as not used. It
    is listed while the engine's own lockouts and lasting effects would still hold had it been used.

  Both are listed on the Calculate tab (`Session::unstated`), over the goals. They go once a whole turn was played.
- The board is shown as your turn 2 with you first: a turn that is neither player's first, unless it is said to be your first.
- Calculate waits for your Active Pokémon.

**Built: damage and Special Conditions in the placing** (M9.1 15; owner, #296). While the placing can change, the Damage and
Conditions tools change the placing itself (`game::change_placed`), on every Pokémon in play, the opponent's placeholder too. So cards can
still be placed after them, and Undo has nothing to take back: a minus amount or the same toggle takes them off. Once something was added
after the placing, the same tools add a change by hand.
- They do what they do by hand, and are refused where they are there: the fold decides both.
- **They go with the Pokémon.** Taken off the board, it takes them along. Moved to the Bench, it keeps its damage and loses its
  Special Conditions. A real Pokémon placed over the placeholder starts with neither, and so does the placeholder that comes back.
- An Evolution placed on a Pokémon takes nothing off it: a board says what is there, not how it came about.
- They were there before the turn the board starts: your Paralyzed Active recovers after this turn, the opponent's after their next.
  On a board that starts on the opponent's turn, theirs recovers after it and yours after your next.

**Built: the two dropdowns** (M9.1 08). They are `facts` of the `setUp` action (`BoardFacts`, set with
`game::state_facts`): each is left out (No), there (Yes), or there with a `card` of the discard pile. They change only with
the placing. A picked card that is taken out of the discard pile leaves a plain Yes.
- **Read by the queries that already answered.** `supporter_played_this_turn` and `knocked_out_last_turn` read them beside
  the history, so the one-Supporter rule, the texts and the solver ask what they always asked.
- **A Knock Out stated answers** the texts that ask for any of your Pokémon, by damage from an attack or not: it was by
  damage from an attack. A text that asks for **one of a kind** ("any of your Team Rocket's Pokémon") needs the picked card, as does
  one that asks **which Supporter** you played ("if you played Janine's Secret Art"). On a plain Yes it is refused with
  `NotStated`, and the Calculate tab names it with where to pick the card.
- **Nothing else follows from them.** A Supporter said to be played has done nothing: what its text does "during this turn"
  isn't in force. No attack, damage or Prize card is taken from a Knock Out.
- The solver doesn't read the text that asks which Supporter was played: it leaves it out and names it as not supported, even
  with the card picked. In a game too.
- Every board starts with both at No, one set up from a position too, whatever happened in that game.

**Built: your first turn** (M9.1 13). **This is my first turn** is off on every new board, one set up from a position too. Turned
on, it asks going first or second, with going second picked. It is `firstTurn` of the same `facts`, so it changes only with the placing.
- **It sets the turn number and who went first**, as a game has them: turn 1 going first, turn 2 going second. So the engine's
  own first-turn rules hold, and the texts that lift them ("it can evolve during your first turn", "If you go first, you may
  use this card during your first turn"). Nothing asks whether the board was set up. The log says "Your turn 1".
- **Going first** there was no turn before. The Knocked Out dropdown isn't there, a Knock Out can't be stated (choosing going first
  drops one), and no attack is named as one that may have been used.
- **Going second** the opponent had their first turn, so both are asked and named as on any board, whatever their Pokémon could do on
  that turn. You had no turn before, so your own attacks aren't named.

**Built: the opponent's turn** (M9.2 02). **Your turn** or **Opponent's turn**, beside the first-turn choice, is yours on every new
board, one set up from a position too. It is `opponentsTurn` of the same `facts`, so it changes only with the placing.
- **It sets whose turn the board leaves the game in**, after their draw, and nothing else. The placing is then at the end of your
  turn before it. So the record holds their whole turn, and `knows_turn` and the queries answer as in a game: what their attack
  stops, and whether one of your Pokémon was Knocked Out, and which. Nothing asks whose turn the board was set up on.
- **The first-turn choice** is about the player whose turn it is: "This is their first turn", going first or second. Going first they
  can't attack, and your turn after it is your first. Their first turn going second comes after yours. Else their turn is turn 2 of
  theirs, and the one after it turn 2 of yours. Switching whose turn it is keeps the choice as it shows.
- **The two dropdowns** aren't there and can't be stated: switching to the opponent's turn drops them.
- **Calculate** is off until your turn starts, and says to play theirs.
- **Your own turn before theirs** isn't held: an attack of yours that may have been used then, and would last into your next turn, is
  still named there (Mega Brave). One that would last into their turn counts as not used, and nothing names it.

**Built: Set up from here** (M9.1 07). A button beside Undo in the By hand panel, at every position but the start (and
a board nothing was added to yet, which can still change itself). Rust's `game::set_up_from` makes the board.
- **It is the same `setUp` action** as on a new board, on a **line of its own from the start** of the record. So its history
  holds nothing of the game: what the game's turn used, when a Pokémon came into play and whether one was
  Knocked Out last turn are answered as on any board, by the same queries. No rule asks which way a board was started.
  The node says where it was set up from (`setUpFrom`), which only the page reads: the log links the position
  and its boards both ways.
- **It is your turn** (the bottom player's), whoever's turn the game was in.
- **What is on it** is what that player knew there: their view of the record, and their prizes as replay knowledge has them,
  so face down before their first deck search even where the record names them. A card nobody has named is placed as an unknown
  one, in the prizes or either hand.
- **Damage and Special Conditions** come along, as changes of the placing. A Pokémon that goes to the Bench loses its
  Special Conditions.
- **Not carried over:** where a card known to be on the top or bottom of a deck is (it is somewhere in the deck, and the
  page says so), and before the first deck search, which cards must be in the deck and can't be prized. A board has no place for either.
  In the setup, a Pokémon still face down to you isn't placed.
- **Undo** takes the whole board back only while nothing on it was rearranged.
- **Remove board** takes it back at any time ("Branches and fixes").
- After Change answers a board stays, even when the position it came from is gone.

**Built: a board with no decklist** (M9.1 09). **Set up a board** opens with the decklist box empty too.
- **A blank card** is `Card::blank`, print `blank`, of a kind of its own: no Pokémon, Trainer or Energy. It isn't in the card
  data, and every filter decides on it as on any card: it passes when nothing the filter requires has to be printed on the card, so
  "any card", and "not named X", "without Abilities" or "without a Rule Box" with nothing else asked. It is known to
  do nothing, so it isn't listed as unsupported. It can be in the hand, the discard pile, the Lost Zone, the prizes and the
  deck, and not placed in play.
- **The deck** is typed: tap it to add the cards that matter and set its size (`game::type_deck`). It starts at 47 cards, all blank
  (60 less a hand of 7 and 6 prizes), and holds what was typed whatever is placed: a card placed on the board, any
  Standard card, takes none out of it.
- **The prizes** nobody named are blank cards. So every card typed into the deck is in it, the odds need no chance of it being
  prized, and the Calculate tab says so with the deck's size. The page shows them as unknown.
- **In the record** the start's deck lists the board's cards, the typed ones and the blank ones, marked `typed`, with no `decklist` for the
  player (`docs/game-format.md`, "State"). Every line of a record starts with the same deck. So once there is a second board
  (**Set up from here**) or a change by hand, the deck can't be typed, and on that second board a card taken off is in the deck,
  as with a decklist.

## When analysis is off

It says why, and what would turn it on:
- the player whose turn it is has unknown cards in hand (said, but it stays on: below);
- their deck isn't fully known (no complete decklist);
- the position can't be real: it breaks the deck rules (five copies of a card that isn't a Basic Energy)
  or the engine's own limits (more Benched Pokémon than allowed, a Pokémon with no HP left). A limit that
  a card in play with no effect yet might change is not known, and that card is named;
- the game is still being recorded.

**Built** (M9.1 10), but for the recording: `engine::obstacles` reads the position and lists each **obstacle**, with the cards
behind it, the unread cards that might change it, and whether it stops the analysis. The Calculate tab says each
in words, with a button that outlines the card or place on the board.
- **Read as the record has it.** The engine doesn't play on first, so a Knock Out that is due is still to be seen. Which line of
  the record the position is on is never asked.
- **Unknown cards in the hand are said, and don't stop the analysis.** Two of the kept imports have cards in your hand the log
  never named, for most of the game, and their odds stay on. The tab says how many there are, and that the odds
  don't know what they are. So such a card may be counted as still in the deck, and the odds can be a little too high or too low: accepted (owner, 2026-12-24).
- **The deck** stops it only when there is neither a decklist nor a typed deck.
- **The deck rules** (at most 4 cards of a name, Basic Energy aside, and 1 ACE SPEC) are asked of the deck the record starts with,
  or where nobody knows it, of the player's cards the position names. A blank card is no copy of anything. The importer asks
  the same `MAX_COPIES` and `Card::copies_are_limited`.
- **The Bench and Tools** are held against `bench_limit` and `tool_limit`. Over one of them, an unread card in play whose text
  says "have up to" and names the Bench, or Tools, makes the limit not known: the card is named and the analysis stays on.
- **No HP left** is damage at or over the engine's own HP for the Pokémon. When an action of the game left it so, the engine
  Knocks it Out next: a real position, whatever was changed by hand since. Otherwise a board or a change by hand
  put it there, and the analysis is off, since the engine would Knock it Out before anything is asked. An unread card in play
  whose text changes HP is named either way.
- **No Pokémon in play** for either player: the game is over.
- A card is **unread** here when it has no card file, or for the parts its card file leaves out.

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
