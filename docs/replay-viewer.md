# Replay viewer (visual)

The design for `/replay` as a picture of the table rather than text. Settled with the owner
on 2026-11-24 (`/grill-with-docs`). PTCG Live's portrait and landscape views and Limitless's
tabletop were the references; we borrow their layout ideas, never their art or look.
Terms follow `GLOSSARY.md` (action, change, log, viewpoint, branch).

## Page

- Full width, filling the window height under the menu bar (an open Replay's, in place of
  the site header), so the board never scrolls the page. The disclaimer footer stays below it.
- **The menu bar** ("The menu bar (M6.3)" below) on top: View holds the **Viewpoint** (Both
  players / Player 1 / Player 2), only for all-seeing records (see Knowledge below); after
  the menus, `check` problems as a warning count that expands into the list.
- **Two views, picked automatically** from the window's shape and width, no toggle:
  - **Horizontal** (landscape and wide enough for board plus log): the log is a column on
    the right, always visible. The timeline spans the board's width.
  - **Vertical** (everything else): top to bottom, menu bar; opponent's hand strip;
    opponent's side; Stadium line with the caption; your side; your hand; timeline and
    controls with a **Log** button, at the bottom where thumbs reach. The Log button opens
    the log as a full-height sheet over the board, closed with ✕. Tapping an entry jumps
    to that action and closes the sheet.

## Board

Laid out like the official playmat: prizes left, deck and discard right, the Active Spot in
the centre with the Bench behind it, the Stadium on the middle line. The top player is
mirrored top to bottom only (Active nearest the middle line), so both players' prizes are on
the left and both Active Spots line up. Drawn in porylabs' own plain style from the theme tokens (light and dark mode),
with none of Live's art, mat, badge shapes or colours.

- **Who's at the bottom:** the record's viewpoint player. For all-seeing records Player 1,
  unless Viewpoint picks Player 2, which flips the board.
- **Card faces:** the small image from `cards.json` (TCGdex / pokemontcg.io CDN, never
  hosted). No image: a drawn placeholder face with name, HP and type.
- **Card backs:** our own back, never the official one: the porylabs p on a field coloured
  by seat (docs/ux-guidelines.md, "Look"; `CardBack` in `replay/CardFace.tsx`). Used for the
  deck, prizes, the opponent's hand, unknown cards and face-down Pokémon. A back outside
  either player's area (a dialog, the caption's strip) takes your colours.
- **Pokémon in play:**
  - Damage as a badge with the damage amount (no remaining-HP figure).
  - Attached Energy as small coloured type circles drawn by us (not the official symbols).
  - Tools as a small card peeking out.
  - Earlier evolution stages barely showing underneath, about a card border's width, just
    enough to see there are cards there.
  - Asleep / Paralyzed / Confused rotate the card as on a real table; Poisoned / Burned get
    markers. Every condition also has a text label (rotation alone isn't accessible).
- **Bench:** one row that shrinks its cards to fit up to 8 (Area Zero Underdepths).
- **Stadium:** a slot two cards wide, since a Legendary Stadium is 2 cards side by side.
  Centred on the middle line, which takes no height (the areas are one gap apart and the
  caption's opaque pill sits over the Active cards' edges), so it reaches into both areas. Horizontal view: a full card wide, half a card in from the left, with both prize
  stacks starting clear of it. Vertical view: three quarters of a card, just right of the
  prize column.
- **Prizes:** a stack straight down the left side with a count; face up where the
  viewpoint's player knew them (Knowledge, below).
- **Deck:** a back with its count; a known top or bottom card shows face up on the pile.
- **Discard:** the top card face up with its count. **Lost Zone:** only when not empty,
  next to the discard.
- **Hands:** the bottom player's hand is a row of full-size cards, centred, that scrolls
  sideways when it doesn't fit (like Limitless's tabletop); a vertical mouse wheel over it
  scrolls it too. The top player's hand is a thin centred strip of small backs; known cards
  face up, still small; tapping it lists them. No hand label or count, so the cards get the
  height; each player's name sits in their area's outer corner, over the board.
- **Fixed size:** every row of the board has a fixed height in card sizes, so neither
  player's area changes size during the game (hands arriving, highlights, conditions) and
  the board never shifts while scrubbing. The areas share the spare height; each mat sits
  against the middle line and the hand against the board's edge, so the spare height lies
  between them, where a Bench past five can grow (owner, 2026-12-19). Special Condition labels sit over the card.
- **Tapping** a pile or a hand opens a list of its cards (with known deck top / bottom).
  Tapping or clicking a card opens a close-up (the small image scaled up). No hover
  previews on the board: the cards are already pictures.
- **The current action:** the cards it moved or changed glow (one style on every
  card, following the card's rounded corners; prizes and the opponent's hand per card, not
  as a group), and a one-line
  caption of the action sits over the Stadium line (like Live's banner). Results show where
  cards ended up: Poké Pad highlighted in the discard and the found card in the hand; a
  Stadium in its slot; a Tool on its Pokémon. Cards only looked at or revealed, that don't
  move (Pokégear 3.0's look, a card revealed from hand, an opponent's hand revealed), and
  known cards put into a deck (where they can't be highlighted), appear as a small strip of
  cards in the caption, with any that stay on the board highlighted. A search's look at the
  whole deck is never shown: the found cards are highlighted where they went (Ultra Ball:
  the hand; Buddy-Buddy Poffin: the Bench). Not for revealing the starting Pokémon: they're
  face up on the board already. No animation in this pass.
- **Being played:** a played card enters and leaves the pending zone inside one action, so
  there's no display for it. Fallback: if a record ever leaves cards there between
  actions, they show in the centre so nothing silently disappears.
- **Support and review (M4 16):** an unsupported card (`card-support.json`, below) gets a
  small circle-with-a-slash badge in its top left corner wherever it shows full size: a
  Pokémon in play, an attached Tool, the hand, the Stadium, a log thumbnail, a close-up's
  card lists; its label adds "unsupported"
  ("Bench: Mega Lucario ex, unsupported"). The close-up says what has no effect: "Unsupported:
  Aura Jab and Mega Brave have no effect yet." for a Pokémon's parts, "Unsupported: it has
  no effect yet." for a whole Trainer (a Special Energy also "provides no Energy"). A
  draft's close-up says "Not yet reviewed"; drafts get nothing on the board or in the log.
  Support info (the badge, "unsupported" in labels, the close-up's "Unsupported: …") shows
  only with analysis, where it matters to the user (owner, 2026-11-29/30). Built (M6 06): the
  viewer loads the support data the first time the Calculate tab or sheet opens, and the
  board gets it only while one is open (the marks come from the data, so drafts say "Not yet
  reviewed" only then too); the viewer works when the file can't load.
  The site reads each card's support and review from `web/public/data/card-support.json`, which
  `cargo test` writes from `cards.json` and the card files (`cards::support_data`); CI
  checks it's current, and a cards.json test checks every card has one.
- **Accessibility:** every zone and card has a label ("Active: Dartrix, 20 damage, 1 Grass
  Energy, Asleep"). This replaces the old text board.

## Log

- Oldest first, under turn headers ("Setup", "Your turn 2", "Opponent's turn 2"),
  auto-scrolled to keep the current action in view. Actions after the current one are
  dimmed; tapping any entry jumps there.
- Each entry: a thumbnail of the action's main card (none for e.g. "drew 7 cards"), and the
  sentence with player and card names in each player's colour (theme-derived, both
  modes). The action's changes are behind a chevron, opened automatically on the current
  action. Card names keep their hover preview; thumbnails open the close-up.
- `inferred` stays in the record but isn't shown (owner, 2026-11-27). (`guessed` existed
  until M3.5; records no longer hold guesses.)
- Branch switches ("↳ branch label", "Back to the main line") stay in the log.
- UI text says "action", never "event".

## Timeline and controls

- **Timeline** in place of the slider: a horizontal bar split into turn segments, each
  tinted with that turn's player colour (Setup neutral). **KO markers** coloured by whose
  Pokémon was Knocked Out; **branch markers** where a branch leaves the line shown. Hover
  or long-press names a marker ("Psyduck Knocked Out").
- A vertical line with a handle marks the current position; drag it, or click the bar to
  jump. It is a real slider for keyboard and screen readers ("Action 12 of 40, Your turn
  2").
- **Prizes:** a stack at a full stack's spacing, starting by the middle line, so it shrinks
  from its far end as prizes are taken. The count is on the corner by the middle line.
- **Buttons:** previous turn, previous action, next action, next turn, as SVG
  icons (`replay/Icons.tsx`: bar and two arrows for turns, one arrow for actions). No
  first/last buttons (owner feedback); Home / End still jump there.
- **Keys:** ← / → step, Shift+← / → jump turns, Home / End.

## Knowledge (M5)

Settled with the owner on 2026-11-30 (`/grilling`). The board shows only what could be known
at the node, by the viewpoint's player or players, during either player's turn
(ADR 0003). Numbers are what's certain, never a likely guess.

- **Viewpoint is whose knowledge is available.** Player 1 / Player 2: that player's
  projection. **Both players** (was "Everyone"): every fact either player knows at that
  point, both hands included, but not what neither knows (prizes stay face down until
  their owner's first deck search, unsearched deck contents stay unknown). The record's
  full truth never shows in the replay view; it stays on the internal test board.
  Built (M5 04): each side is taken whole from its owner's viewpoint (owner call: a player
  knows at least as much about their own cards as the opponent does; the rare opposite
  case is ignored). Rust `knowledge_for(record, node, Viewpoint::Both)`; the board state is
  each side of its owner's projection, each card as its owner knew it.
- **Your prizes** are face down until your first full deck search (`hasSeenDeck`: any
  look at your whole deck, even finding nothing; not a look at the top N, nor the
  opponent looking at your deck). Then they show face up as a set (no "Order not known":
  prizes have no order that matters). No prize odds on the board.
  Built (M5 01): `knowledge(record, node, viewer)` in Rust (`game/knowledge.rs`, WASM
  `knowledge`) returns a `Knowledge` per node; the viewer asks for the current node only.
  Setting the prizes out names none in the log either, under any viewpoint.
- **Your deck list:** Top, Bottom (when known), **Known in your deck** (cards that must be
  in the deck and can't be prizes: a card shuffled back from your hand, the rest of a
  Ruler's Roar), **Not seen yet** (every card that could still be a prize; before your
  first search they're in your deck or prizes). Your prize list shows the same Not seen
  yet group, with a line under its heading: "47 cards: 41 in your deck, 6 in your
  prizes", and where an unknown card can be named, the prizes themselves under **Face down**, to tap
  and name. No per-card odds. When only one group has cards, its heading is the only
  title; "Order not known" under the deck's own sections, never in a prize list.
  Built (M5 02): `Knowledge.players[p].ownDeck` for the viewer's side (both under Both
  players). The one group's heading becomes the list's title ("Not seen yet", "Known in
  your deck (44)"), its lines under it; after the first search the prize list is "Known in
  your prizes". Before any prizes are set, the whole deck is Known in your deck. The split
  line shows in the deck list too.
  Owner feedback (2026-11-30): Not seen yet is only for before your first deck search.
  After it, a Live import with prizes the log never names (the prize question skipped)
  lists the prizes as one group, Known in your prizes (6), those ones face down in it. The
  deck list doesn't split around them (owner, 2026-11-30): they count in Known in your
  deck (`OwnDeck.unnamed_prizes`), "Includes 2 prizes the log doesn't name", as the
  solver counts them in the deck (Analysis, below). The record holds no guess about which cards they are.
  "Order not known" shows only beside a known Top or Bottom; otherwise it's implied. No counting
  argument (4 copies unseen, 3 prizes left, so 1 must be in the deck) for now.
- **Known top and bottom** come first in the list; a known top card shows face up on the
  pile, until the next shuffle.
- **The opponent's deck list:** Top, Bottom (when known), **In their deck or hand** (every
  card of theirs that went into their deck or hand while you knew it, including the face-up
  cards in their hand strip; one copy leaves when that card is seen coming out of
  their deck or hand: played, discarded, revealed by a search, prized; it isn't cleared by
  their draws), then **Seen this game** (per card, the most copies of theirs known at one
  moment, as a plain number). Their prizes stay face down unless revealed. Deck and discard
  counts are on the piles.
  Built (M5 03): `Knowledge.players[p].opponentDeck` on a single viewer's opponent's side
  (none under Both players: both hands are known there). Groups go by print: a record holds
  settled prints (the import settles them by inference and questions, and a print that would
  give the opponent more than 4 of a name doesn't fit), so two prints of a name are two cards
  (owner, 2026-11-30; it went by name at first because an import gave the alakazam-mirror
  opponent 5 Alakazam). In their deck or hand says "Order not known"; with nothing known, the
  list is "Deck (n)" and that line. Every pile with no known order now says "Order not
  known" (was "Any order"), except prizes, whose order never matters (owner, 2026-11-30).
- **Analysis** (M6) goes in the log's place: on wide screens the right column gets tabs
  **Log | Analysis**, so the board stays beside the line tree; on narrow screens a second
  bottom button opens it as a sheet like the log. The knowledge above stays on the board,
  not in the Calculate tab. Its design is the next section.

## Analysis, Replays and notes (M6)

Settled with the owner on 2026-11-30 (`/grilling`). The solver's side is `docs/solver.md`;
terms (Replay, Note, Goal, Line, Line tree) are in `GLOSSARY.md`. Whatever is open in
`/replay` is a **Replay**: a record, the goals set at its nodes and notes. (Not
"questions": those are the import's.)

### Getting in and out (M6.3)

Grilled with the owner on 2026-12-17; replaces M6's start screen, Copy Replay, Paste a Replay
and Start over.

- **Your Replays** is the home page for now, crude (M6.4 polishes it and removes Deck and
  Odds): one row per Saved Replay, with its name, when it was last opened and **Delete**
  (asks first, in the page). **Sort**, a dropdown right of the bar's buttons, orders the
  rows: **Last opened** (the default) or **Created**, newest first; **Title**, A to Z; or
  **Matchup**, by your deck's main Pokémon then the opponent's (the two pictured), A to Z,
  a side with none last. Ties go most recently opened first; a Replay saved before its
  making was kept counts as the oldest made. The choice is kept in this browser.
  **Favorites:** a star, left of the pictures on each row and left of the Replay's name
  on the menu bar, marks a favorite; favorites are always listed first, and each group goes in
  the Sort order (owner, 2026-12-18). An import still at its questions is listed too,
  with only its title (owner, 2026-12-20); opening it continues the
  questions at the one it was left on. A Replay (and a finished import) opens at the node
  its board was left on, kept in this browser once the board stops moving or the page is
  left (never in a Replay file; the start when the record no longer has that node). Above
  the rows: **New** and **Open a file** (Replay files dropped on the list open too), and one quiet line, "Kept in this browser only. Export a Replay to keep a copy."
  With no Saved Replays yet, the New options show on the page.
- **New** (a dialog, the same from the list and from the menu bar's File): **Import from
  PTCG Live**, **Set up a board** (`docs/adding-plays.md`, "Set-up boards") and **New game from a decklist** (no sample for now; switched off for now, by
  `NEW_FROM_DECKLIST` in `web/src/replay/features.ts`). Making or opening anything
  leaves the Replay that was open saved.
- **New game from a decklist:** a decklist box and **Open**, with **Use a deck from your
  Replays** (every Saved Replay's deck); nothing is filled in from the Deck page. It makes a
  Replay whose record is node 0 of a new game: setup odds are goals set there
  (`docs/solver.md`, One flow).
- **Import from PTCG Live's decklist:** **Use a deck from your Replays** lists only the
  decks that fit the log: every card of yours the log names is in the deck, at least as many
  copies as the log shows. Most recent first; with none that fit, it doesn't show. Picking
  one fills the box, still editable.
  Built (`web/src/replay/replayDecks.ts`, the picker in `ImportStart.tsx`): a dropdown by
  Replay name, beside the box's label (New game: in the zone's heading); a deck two Replays
  share is listed once, under the more recent. A Replay's deck is an import's decklist as
  typed, else the decklist its record was given (none for a board whose deck was typed),
  written as PTCG Live exports a list. "The copies the log shows" is the importer's own
  count (`import::log_needs`, off the main thread): the most copies of each of your cards
  known at once, the count it checks your decklist against ("Your log shows 3 Rabsca at
  once…"). It imports the log once with a 60-card deck whose cards can be any card the log
  names, so the log alone decides; one game text per name (the one whose attacks and
  Abilities the log shows your Pokémon of that name using most), since trying every text
  of a name made the search take seconds. A log it can't follow to the end gives what it
  showed up to there. A deck fits when, per card name, its copies over all prints are at
  least that count.
- **An open Replay is at `/replay/<id>`** (its id in this browser), so Back returns to the
  list and a reload reopens it. An id this browser doesn't have shows "This Replay isn't
  saved in this browser" and the list. `/replay` alone redirects home.
  The start options still show as a page at `/replay` and `/replay/new` (the odds page's
  Odds from here) until those go.
- **Saved in IndexedDB** after every change; the site asks the browser to keep its storage
  (`navigator.storage.persist()`). Storage that's full says so ("Couldn't save: this
  browser's storage for porylabs is full. Delete a Replay you don't need."), never silently.
  A **new** Replay (New, Open a file) the storage refuses still opens, unsaved, at
  its own address, and says why and what it means: full, "This Replay isn't saved: this
  browser's storage for porylabs is full. Leaving or reloading loses it. Export it to keep a
  copy, or delete a Replay you don't need."; turned off, "This Replay isn't saved: this browser
  isn't keeping data for porylabs (a private window, or site data blocked). Leaving or
  reloading loses it. Export it to keep a copy." Your Replays doesn't list it; Export works
  as on any Replay. Built (`web/src/replay/replays.ts`, `saveNewReplay`): it is kept in the
  page's memory only, and each change tries to save it again; once a save works it is an
  ordinary Saved Replay. A later save that fails on a Replay that was saved says so as above.
  No cap on how many, no automatic clean-up. The one session `localStorage` kept before
  becomes the first Saved Replay.
- **Names:** made once, when the Replay is made: your deck's main Pokémon at its highest
  evolution, "vs" the opponent's when the record shows any, then " - " and the date
  ("Alakazam vs Kyogre - Dec 17"; a new game, "Dragapult ex - Dec 17"). The main Pokémon:
  for the opponent, most damage dealt by its attacks in the record first (owner,
  2026-12-18: one game's copies seen say little about their deck; the real fix, later, is
  matching known deck names); then most copies (in your decklist; for the opponent, seen in
  the record), then most attacks made in the record, then the highest stage, then the one
  listed first. The name shows
  the highest-stage Pokémon that evolves from it, directly or through others, by the card
  data's "evolves from": for you, among the Pokémon in your decklist; for the opponent,
  among those seen in the record. The chain may pass through Pokémon in neither (a middle
  stage Rare Candy skips: Abra and Alakazam with no Kadabra name Alakazam; owner,
  2026-12-18, #242). With none, the Pokémon itself. Where its line branches,
  the highest stage wins, then most copies, then the one listed first. After that only
  Rename changes it; names made before stay as they are.
- **Tiles:** each Saved Replay in Your Replays is a cut tile that opens it, with the two
  main Pokémon its name is made from pictured left of the name (yours, then the
  opponent's, the print with most copies, then listed first), and a card back for a side
  with none. The pictures are made when the Replay is made and again each time it opens (an
  import's picks may have changed), so a Replay not opened since they came in shows two
  backs until it is (owner, 2026-12-18).
  Built (`web/src/replay/replayName.ts`): copies are counted per Pokémon name over its
  prints; the opponent's are the most of each print seen at one node of the main line
  (Seen this game, from the end of the main line). Attacks are counted on the main line, by
  the attacking Pokémon's top card in the folded state just before; an attack's damage is
  the damage counters it added to the other side's Pokémon in play, from the state before
  it to the state after it (before any Knock Out), × 10. The highest evolution
  is reached only through names on the same side's list (an Alakazam with no Kadabra listed
  or seen doesn't count for Abra). "Listed first" for the
  opponent is the first put into play. "You" is the record's viewpoint (Player 1 in an
  all-seeing record). An import is named from what its log imports with no answers yet; a
  record with no Pokémon either side, and the session kept before Your Replays, are
  "Replay - Dec 17". **Rename** on a list row edits the name in place exactly as the menu
  bar's name does, through the same field (`replay/NameField.tsx`): Enter or clicking away
  saves, Escape cancels, spaces at either end are trimmed, and an empty name keeps the old
  one. No Save or Cancel buttons.
- **Replay files, not codes:** **Export** downloads `<Replay name>.porylabs.json`, plain
  versioned JSON with the name, the record, goals and notes; an import still at its
  questions exports its log (anonymized, as stored), deck and answers, and opening the file
  continues the questions. A finished import's file also carries its log (anonymized, as
  stored), deck and answers, so the Replay opened from it still offers Change answers; one
  made before that has none and opens as a plain Replay. Copy Replay, Paste a Replay and the old codes' reader go (no
  outside users). Decklist links in the URL stay.
  Built (`web/src/replay/replayFile.ts`): `{format: "porylabs-replay", version: 3, name, …}`
  (version 1 was the code's JSON, not read; 3 added changes by hand) with `record`, `notes` and `goals` (goals as
  stored, without their page numbering), or `import` holding the log (anonymized when
  written), deck, prizes, played prints, answers, stage and question, plus the notes, goals
  and anchors an import carries back to its questions after Change answers. A finished import
  writes the Replay it made (`record`, `notes`, `goals`) and `import` with `stage: "done"`
  (log, deck, prizes, played prints, answers); read back, it is the finished import again,
  with those notes and goals. An import the player added to (`docs/adding-plays.md`) also writes
  `import.imported`, how many of the record's nodes are its own: read back, that record is kept. A bare game record file opens too, as a Replay with nothing else,
  named "Replay · Dec 17". Refused with a message: not JSON or not a Replay file ("This isn't a
  porylabs Replay file."), a newer version, goals this version can't read, a damaged record or
  import. **Open a file** and a drop on the list take any number of files. One file opens at
  once as a new Saved Replay under the file's name. Several are each saved as a new Saved
  Replay and the list stays, showing them first; a file that can't be read is named in the
  message with its reason ("Couldn't open notes.txt. This isn't a porylabs Replay file."), and
  the others still open. One of several the storage refuses isn't kept: the message names it
  and says why ("Couldn't save <name>: this browser's storage for porylabs is full…").

### The menu bar (M6.3)

On `/replay/<id>` one bar replaces the site header, like Google Docs': the **logo** (home,
the list), the **Replay's name** (click to rename in place, in the same field as a list row's Rename),
then menus:

- **File**, grouped as desktop File menus are, with a line between groups: **New** (the New
  dialog) | **Export**, **Share link…** (M6.5, "Share links") | **Rename**, **Change answers** (imports only), **Delete** (asks first,
  then the list) | **Exit** (the list, as the logo does).
- **View** (all-seeing records only): Viewpoint.
- **Report** (below), at the right end beside the ☰, always filled in the tertiary pink with a
  flag icon so it's easy to find (owner, 2026-12-18).
- A **☰** at the right end holds the nav links and the theme toggle.

During the import's questions the bar shows too; its Report replaces the banner's Report a
problem.

Built (`web/src/replay/MenuBar.tsx`): the name is a button that becomes a field (Enter or
leaving it saves, Escape cancels, an empty name keeps the old one). File and View are menu
buttons (WAI-ARIA): Enter, Space or Down opens on the first item, Up on the last; the arrows,
Home and End move and wrap; Escape closes back to the button; Tab or a click elsewhere
closes. View's viewpoints are a choice of one, the current one marked. Report is a plain
button (one action) on every Replay and import, opening the Report dialog (below). Change answers shows on a finished
import only. Export and Share link… show on every Replay and import, at its questions too. The ☰ is a popup (not
a menu: it holds links and a select), closed by Escape or a click elsewhere.

### Report (M6.3)

One dialog for every report, titled "Report a problem or share feedback" (the Report button
says so on hover; owner, 2026-12-19): a "What kind?" dropdown (**Bug**, the default,
**Suggestion**, **Other**; owner, 2026-12-17), a box asking "What went wrong?" for a Bug and
"What's on your mind?" for the others, then what it attaches, said in words:
the node you're on (and the import's question, when it's at one), the import's log (anonymized), deck and answers when it's an import, and
every goal in the Replay, each with its run (and its error when it failed), plus which goal you
have open ("Every goal in this Replay, and the one you have open"). No goal checkboxes (owner,
2026-12-17, #233). **Send report** posts it (below); **Download report**
(`porylabs-report-<date>.json`) is the smaller fallback, for offline or a failed send. A
Report is only the menu bar's (owner, 2026-12-17): no goal card, question panel or prize panel
has a report button, since the report attaches every goal's run, and its error when it
failed. The import's stop note keeps its **Report a problem**. The dialog says what gets
sent; About has a short privacy note.

Built (M6.3 06, `web/src/replay/ReportDialog.tsx`, the JSON in `web/src/replay/report.ts`;
format in `docs/solver.md`, "Missed lines"): Download report only so far. It opens from the
menu bar's Report (on every Replay and import) and the import's stop note's
Report a problem. The list says: "The game and the node you're on (Your turn
4)" where a board shows (not at an import's intro), with ", and the question you're on
(question 3)" (or "(the prize question)") when an import is at one (owner, 2026-12-18; the
file says it in the import's `where`), "The import's log, with both usernames
replaced" and "Your decklist and your answers so far" (", and where the import stopped") on
an import, "Every goal in this Replay, and the one you have open" when the Replay has goals,
and "The site's version" (M6.3 17). The file holds those and the kind, and nothing else: no
notes. A goal not run since the page opened (its node not reached) goes in with `"run":
"notRun"` and no answer. **The goal you have open** (goal cards don't collapse, so it's read
from what's on screen): the goal whose line the board shows, else, with Calculate open, the
only goal at this node; none otherwise (several goals and no line shown, or Analysis closed).
The usernames are also replaced in the import's question text and stop. The repro script
and the `analysis-report` skill read a goal of it, the open one by default; an import's part is
read by hand.

Reports are kept in a free database: a Cloudflare Pages Function (`web/functions/`, the Pages root's, deployed
with the site) takes `POST /api/report` into D1, with a size cap (about 1 MB) and a rate
limit per visitor (Turnstile only if spam appears).

Built (M6.3 08, `web/functions/api/report.ts`): the function stores the body as sent, with
when it came in, in `reports`. It refuses a body over 1,000,000 bytes (413), anything whose
`format` isn't `porylabs-report` (400), and a fourth send within a minute from one visitor
(429). A visitor is a SHA-256 hash of the IP address, kept only in `sends` and deleted once
older than the minute; a report keeps no visitor. The tables are in `web/migrations/`; a new
one is applied with `npx wrangler d1 migrations apply porytools-reports --remote` before the
deploy that uses it (`--local` for the dev copy). The dialog's **Send report** (primary) posts
the same JSON Download report saves; sent, it says "Report sent. Thank you!" and the button
goes. A refused or failed send says why ("This report is too big to send.", "Too many reports
from you in the last minute.", "The report couldn't be sent.", or "Couldn't reach porylabs:
you may be offline.") and "Download it instead and send the file to the site owner."
Download report is always there, the plain button beside it. The list is introduced as "Send
report sends what you write and these to porylabs' reports database, kept so the site's
owner can fix the problem:", then "Nothing else is sent." About's **Privacy** note: nothing
leaves the browser unless you press Send report; what a report holds and why it's kept; no
account, name or IP address kept with it, the IP used scrambled for the rate limit only.
`npm run reports` (`web/scripts/reports/pull.ts`; `--local [--persist-to <dir>]` for a dev
copy) writes each report with an id above the highest already there to
`reports/report-<id>-<date>.json` at the repo root (ignored by git: players' games never get
committed). The D1 database is
`porytools-reports`, bound as `REPORTS` for production and preview in `web/wrangler.toml`,
which Pages reads the project's bindings from (so new bindings and variables go there, not
the dashboard; the build's Node version is `web/.node-version`). Locally,
`npx wrangler d1 execute porytools-reports --local` and `wrangler pages dev` use a copy under
`web/.wrangler/`. `npm run reports` pulls new reports into files the `analysis-report` skill
reads.

### Share links (M6.5)

Settled with the owner on 2026-12-20; why on the server, not in the URL:
[ADR 0015](adr/0015-share-links-on-the-server.md). A **share link** is a short link to a
frozen copy of a Replay: whoever opens it gets that copy saved in their browser as a Saved
Replay. No accounts: anyone with the link can open it.

- **What's shared:** exactly what File ▸ Export writes (the Replay file: name, record, goals,
  notes, and an import's anonymized log, deck and answers). An import at its questions can be
  shared, as it can be exported. The position the Replay was left at, its star and its share
  links' tokens are never in it.
- **The link:** `porylabs.com/s/<id>`, the id about 11 random base62 characters (unguessable),
  and `?at=<node>` when it opens at a position (below).
- **A snapshot:** a link always opens the Replay as it was when shared. Editing afterwards
  doesn't change it; sharing again after a change makes a new link and the old one keeps
  working.
- **Its content's fingerprint:** a hash of the Replay file without its name. Renaming,
  starring and the position left at don't change it; the record, goals, notes and an import's
  answers do. (A plain JS hash, not `crypto.subtle`, which an `http://` LAN address for phone
  debugging doesn't have.)
- **Kept with the Saved Replay** (in this browser, never in a Replay file): `shares`, one per
  link it was shared as or opened from, each with the link's id, the fingerprint of what was
  shared and when; a link this browser made also keeps its secret **token**, which stops it.

**File ▸ Share link…** sits beside Export, on every Replay and import, and opens the **Share
link** dialog:

- It says what gets sent before anything is: "Share link uploads a copy of this Replay to
  porylabs' database: the game, goals, notes, decklist, and an import's log (with usernames replaced).
  Anyone with the link can open a copy. Editing this Replay afterwards doesn't change the
  link's copy." **Create link** (primary) uploads it.
- When this Replay already has a link this browser made whose fingerprint matches its content
  now, the dialog shows that link at once and uploads nothing.
- Made, it shows the link in a read-only field with **Copy** ("Copied" for a moment), and a
  checkbox **Open at this position (your turn 3)**, off by default, the position in the
  player's own turn count; ticked, the link gains `?at=<node>` (the start: no `?at`). Ticking
  it changes only the link, not what's shared.
- **Stop sharing** beside the link deletes it from porylabs, after asking in the dialog
  ("Anyone who opens this link will get 'not found'. Copies already opened stay theirs.").
- **Earlier links to this Replay (2)**: links this browser made for earlier contents, each
  with when it was made and its own Stop sharing; folded by default.
- Errors say why: "Couldn't reach porylabs: you may be offline.", "Too many links made in the
  last minute. Try again shortly.", "This Replay is too big to share. Export it instead."
- A dialog, not a copy straight to the clipboard: Safari refuses a clipboard write that waits
  on a network request.

Built (M6.5 03, `web/src/replay/ShareDialog.tsx`, the fingerprint and upload in
`web/src/replay/share.ts`): File ▸ Share link… sits right after Export (both only where Export
shows). The fingerprint is cyrb53 (53 bits, 14 hex digits) of the Replay file's JSON without
`name`, its `version` hashed as 2 whatever it is, so a format change alone doesn't unmatch older
links; an import at its questions counts its `stage` and `at` as content, as its file does.
The dialog shows the newest link with a token whose fingerprint matches; else Create link
posts the file gzipped (`CompressionStream`, `Content-Type: application/gzip`) to
`/api/share` and adds `{ id, fingerprint, when, token }` to the Saved Replay's `shares` as soon
as it's made. The link is `<the page's origin>/s/<id>`. Open at this position shows only where
the board shows the record the file holds (a Replay or a finished import) and is past the
start: the node is the one kept to reopen at, its label the caption's turn mid-sentence
("your turn 3"; an all-seeing record's "Player 1's turn 2" stays). Copy writes the link to the
clipboard and says "Copied" for 2 seconds; with no clipboard, it selects the field. Errors
beside the three above: any other refusal says "The link couldn't be made. Try again
shortly." About's Privacy note gains a second paragraph with the line below.

**Opening a link** (`/s/<id>`): "Opening a shared Replay…", then:

- If a Saved Replay holds this link and its content still matches the link's fingerprint
  (unedited since it was shared or opened), that Replay opens. Otherwise, edited or never
  opened here, the link's copy is saved as a new Saved Replay under the sharer's name (the
  sharer opening their own link after editing gets a copy too). The new one holds the link,
  without a token.
- The address becomes `/replay/<id>` (replacing `/s/…`, so Back doesn't open it again), at
  `?at`'s node when given and in the record, else the start; with no `?at`, a Replay that
  already existed opens where it was left.
- Storage full or unavailable: it opens unsaved, with the usual message (Getting in and out).
- Errors, on the home page exactly (Your Replays), the error over it, as an unknown
  `/replay/<id>` shows: "This link doesn't exist, or its sharer
  stopped sharing it.", "Couldn't reach porylabs: you may be offline.", and the Replay file's
  own refusals (a newer version, goals this version can't read).

Built (M6.5 04, `OpenShareLink` in `web/src/pages/Replay.tsx`, the rest in
`web/src/replay/openShare.ts`): the Saved Replays are checked first, so a copy that is
already here opens without the network (offline too, and after its sharer stopped sharing).
A Saved Replay matches when one of its `shares` has the link's id and the fingerprint of its
content now; a finished import's fingerprint takes the record it makes, imported again, as
Share link does. Several matching: the most recently opened. Otherwise `GET /api/share/<id>`
(gzip unzipped; a body that isn't gzip is read as it is), read by `readReplayFile`; the new
Saved Replay keeps `{ id, fingerprint, when }`, the fingerprint of its content as read. A
file with no name gets one as a new Replay does. `?at` counts only as a whole number below
the record's node count (an import at its questions has none: the start); it is written as
the Saved Replay's position before the address changes. A server answer other than 404 says
"The shared Replay couldn't be loaded. Try again shortly."

**Delete** of a Replay holding links this browser made asks "Also stop sharing its link?" (for two or more, "its 2 links?")
(a checkbox, ticked) in its confirmation, since their tokens go with it.

Built (M6.5 05, Stop sharing in `ShareDialog.tsx`, `stopShare` and `stopMadeLinks` in
`share.ts`): Stop sharing sits after Copy and opens its question under the link ("Stop sharing
this link?", Cancel and a pink Stop sharing); stopped, the link and its token leave the Saved
Replay and the dialog offers Create link again. `DELETE /api/share/<id>` with
`Authorization: Bearer <token>`; a 404 counts as stopped (nothing opens there any more: stopped
elsewhere, or cleared out), any other refusal says "The link couldn't be stopped. Try again
shortly." and no answer at all "Couldn't reach porylabs: you may be offline."; either keeps the
link. Earlier links are every link with a token except the one shown, newest first, each its
link and "Made Mar 5, 2:30 PM" (as Your Replays says Opened). Delete's checkbox ("Also stop
sharing its 1 link?" for one) shows only with links that have a token, in File ▸ Delete… and
in Your Replays' row; ticked, Delete stops them one by one first, and when one fails nothing is
deleted: the Saved Replay keeps the links it couldn't stop (the stopped ones go) and the
question says why, adding "The Replay wasn't deleted."

**Old links keep opening.** `readReplayFile` brings a file of any older version up to the
current one through a chain of steps, one per version (v2 → v3, v3 → v4, …); each format
change adds its step and a test that opens a kept fixture file of the old version. Only
versions 2 to 5 exist so far; 2 → 3 (changes by hand), 3 → 4 (names given to unknown cards) and 4 → 5 (a set-up board's own decks) change nothing in a file. A file
of a newer version is refused, as
before.

To change the format (`web/src/replay/replayFile.ts`):

1. Before changing the writer, keep a file of the version about to go: write one with
   today's code (a real finished import with goals and notes, as
   `web/src/replay/fixtures/replay-v2.porylabs.json` is) and save it beside it as
   `replay-v<N>.porylabs.json`. Kept files are never rewritten.
2. Append the step to `STEPS`: a function from a file's JSON at version N to the JSON
   version N + 1 writes. It changes only what the new version changed; the chain sets
   `version`. The current version is one past the last step, so the writer moves up with it.
3. Change the writer and reader for the new format, and add a test that the new kept file
   opens. The test that opens every older kept file must still pass: each runs every step
   after its version, in order.

**The server** (Pages Functions under `web/functions/`, a new D1 database `porylabs-shares`
bound as `SHARES`, separate from reports):

- `POST /api/share`: the Replay file gzipped. Refused: over 1 MB as sent or 5 MB unzipped
  (413), not a `porylabs-replay` (400), past a rate limit per visitor (a hashed IP, as reports
  do; 429). Stored: id, the Replay's name (its own column, for the preview), the gzipped
  file, the token's SHA-256 (never the token), created and last-opened dates. Returns the id
  and the token.
- `GET /api/share/<id>`: the gzipped file, or 404. Sets last-opened to today (day precision,
  written only when it changes). No edge caching, so Stop sharing takes effect at once.
- `DELETE /api/share/<id>` with the token: 204; 404 for a wrong token or no such link alike.
- `/s/<id>` serves the app's page with `og:title` set to the Replay's name and
  `og:description` "A Pokémon TCG Replay on porylabs", so Discord and others show a preview;
  an unknown id gets the plain page.
- Links are kept forever. Clearing out is by hand: a script deletes links not opened in a
  given time (e.g. 12 months), run when the owner chooses; nothing expires by itself.
- About's **Privacy** note adds that Share link uploads a copy anyone with the link can open,
  kept until its sharer stops sharing it (or the owner clears out links unopened for a long
  time), with no account, name or IP address kept with it.
- Preview deployments use the same database as production, as reports do.

Built (M6.5 02, `web/functions/api/share/`): `index.ts` takes the POST, `[id].ts` the GET
and DELETE; the helpers both functions share (D1 types, JSON answers, the hashed visitor) are
in `web/functions/_lib/server.ts`. The body is the gzipped Replay file
(`Content-Type: application/gzip`), stored and served back byte for byte; GET answers it as
`application/gzip` (no `Content-Encoding`, so the browser unzips it itself) with
`Cache-Control: no-store`. POST answers 201 `{ id, token }`: the id 11 base62 characters, the
token 22 (both from `crypto.getRandomValues`, uniform). It refuses over 1,000,000 bytes sent
or 5,000,000 unzipped (413, `tooBig`), a body that isn't gzip, UTF-8 JSON with `format`
`porylabs-replay` (400, `notAReplay`), and an 11th share within a minute from one visitor
(429, `tooMany`, `Retry-After: 60`). DELETE takes the token as `Authorization: Bearer
<token>`; a wrong or missing token and an unknown id get the same 404 (`notFound`). Dates are
UTC days (`YYYY-MM-DD`). The D1 database is `porylabs-shares`, bound as `SHARES` for
production and preview in `web/wrangler.toml`, with its own migrations in
`web/migrations-shares/` (`migrations_dir`), applied with
`npx wrangler d1 migrations apply porylabs-shares --remote` before the deploy that uses them
(`--local` for the copy `wrangler pages dev` uses), from `web/`.

Built (M6.5 06, `web/functions/s/[id].ts`): the page is the app's own (`ASSETS` fetch of `/`),
with `og:title` (the stored name, HTML-escaped; "Shared Replay" for a Replay stored without
one), `og:description` and `og:type` `website` added just before `</head>`, nothing else
changed, served `Cache-Control: no-store`. An unknown id, or a database that doesn't answer,
gets the page exactly as Pages serves it. A preview reads only the name and doesn't set last
opened: link checkers fetch it, people don't open it.

Built (M6.5 07, `web/scripts/shares/clearOut.ts`): clearing out links unopened for a long
time is `npm run clear-shares -- <months>` from `web/` (signed in to wrangler), against the
live `porylabs-shares`; `--local [--persist-to <dir>]` runs it on a local copy instead. The
cutoff is today (UTC) less that many months, the same day of the month or that month's last
day when it is shorter (run on March 31 with 1, it is February 28 or 29). It prints how many
links were last opened before the cutoff ("Delete 3 share links last opened before
2025-12-20? Type yes to delete:") and deletes them only when the answer is `yes`; any other
answer deletes nothing, and with none that old it asks nothing. A link last opened on the
cutoff day itself is kept.

### Hidden for now (M6.3)

The nav is **Replays** (home, the list) and **About**. `/deck` and `/odds` work only by typed
address until M6.4 removes them; "Odds from here" goes.

### The node 0 board

A new game from a decklist alone: your 60-card deck on its pile, empty mats, and the
opponent's area only their name ("Opponent"), since the passive opponent's cards are
unknown. The log has one entry, "New game from your decklist", under Setup; the timeline is
a single point and the scrub buttons are disabled.

### The Calculate tab

- **This node's goals**, each a card: the goal in words, the horizon, the thinning option
  (a dropdown that reruns the goal, `docs/solver.md`, "The thinning option"), the result and
  its line tree (folded). Under them **Add a goal**. With no goals here, the tab
  says "Ask how likely you were to reach a goal from here, and how." and the builder is
  already open. At the bottom, "3 more goals in this Replay": links that jump to their
  nodes.
- **Which tab first** (wide view): Log for an import or a Replay with no goals;
  Analysis for New from a decklist or a Replay with goals at its first node. After that
  the user's pick is remembered (browser storage, a convenience).
- **Phone:** a second bottom button, **Analysis**, opens it as a full-height sheet like the
  log. Tapping a line tree row closes the sheet and shows the board there; reopening comes
  back to the same place in the tree, scroll included.
- **Whose knowledge:** always the turn player's, whatever Viewpoint shows (on an
  all-seeing record either player's turns can be analysed). On an imported Live record, a
  node in the opponent's turn shows "Calculate works on your turns" and a button to your
  nearest turn (on an all-seeing record, to the nearest turn of either player). It says the same once
  your turn has ended, until your next one starts, whatever led there: the end itself, Pokémon Checkup or
  a change by hand made since (M9.1 12). A goal already saved at such a node is kept there, with its note
  and Delete, and says "No odds: Calculate works on your turns, until they end."; nothing moves or
  deletes it, and its report can't be reproduced (the repro script says why). Setup nodes of an
  import use the node 0 form (below), with who goes first fixed by the record. While an import is still at its questions, the tab takes no goals
  and says "Calculate opens once the import is finished." (owner, 2026-12-18).
- **Support marks** (the unsupported badge, "unsupported" in labels, the close-up's
  "Unsupported: …") show while the Calculate tab or sheet is open, and only then. The support
  data loads the first time it opens.
- UI text says goal, line, odds; never "question" (the import's word), "solver", "Replay
  analysis" or "called".

### The goal builder

- The odds page's form: rows of conditions, "or" within a group, "and" between groups
  (`(A or B) and C`). Each row starts with a **part**, and the rest of the row follows it:
  - **In hand**: at least N of a card or group (`CardSelect`).
  - **In play**: at least N of a card or group, and where: In play / Active / Bench; a
    Stadium is In play only.
  - **Can attack**: a Pokémon name from your deck, then one of its attacks.
  - **Energy attached**: at least N Energy of a type, or Any, on a Pokémon name.
  - The four are offered from M6b 12 (`docs/solver.md`, "Can attack goal (M6b)"). Which
    combinations the line rules answer is the solver's call: one they don't answer yet
    (Energy attached alone, In play of 2 or more, an `and` whose In hand part doesn't hold
    yet) runs and says **Not available yet**. **Played this turn** (M6 22) is not offered.
- Pokémon are picked **by name**, never as a card on the board: a goal is about the next
  Dragapult ex as much as the one in play, and node 0 has no cards in play.
- **Groups:** the built-ins (Pokémon, Basic Pokémon…) and custom groups made in the
  builder (**New group**), saved in the Replay with the goal.
- **Horizon:** **This turn**; "by the end of" goes without saying. Next turn is shelved
  (M6a): a stored Next turn goal keeps its horizon and its small line, "If your opponent does
  nothing on their turn" (built M6 14), but isn't answered. At node 0 and an
  import's setup nodes: **By your turn 1** / **By your turn 2**, and **Going first** / **Going second** per goal, so one setup
  record compares both (an import fixes it: no going choice, and the result names the
  record's, "By your turn 1, going first"; built M6 15). The small line "If your opponent
  does nothing on their turn" shows when one of their turns comes first: by your turn 2, or
  by your turn 1 going second.
- **Find odds** runs it.

### Running

- A goal runs when set (Find odds). Opening a Replay reruns its goals only when
  you reach their node; results are kept until you leave the page, never saved.
- **One search a goal**, in one Web Worker (`docs/solver.md`, "Running it"); no split across
  workers, no estimates, no "About" anywhere. The worker runs the line rules (`docs/solver.md`,
  "Line rules and draw groups") within the position cap; the site never runs the reference
  search.
- While it runs, its card says "Finding odds…" with the time so far ("12s", "4m 05s", "1h 02m"),
  the **estimated time left** once it means something ("about 20 s left", "about 12 min left",
  "about 2 h left"; `docs/solver.md`, "Running it"), and **Cancel**, which stops it at once.
  Other goals wait behind it ("Waiting"). No partial number: a half-searched
  number misleads. Moving to another node doesn't cancel it.
- Past the position cap or the memory cap (safety limits, M6b 47), or out of memory, the
  card says **"Too big for now"**: no number, no estimate, and
  no other line: the widest draw the line rules built is in the Analysis report only
  (`docs/solver.md`, "Running it"; owner, 2026-12-10).
- A goal of a horizon this version can't answer (a saved Next turn goal, and every setup
  goal: By your turn 1 / 2, owner 2026-12-04, until the line rules cover the opening hand and
  the opponent's turn) says **"Not available yet"** and runs nothing. The builder still offers
  the setup horizons. A goal of this turn always runs; when the line rules don't answer its
  parts yet, the run ends in **"Not available yet"** too (M6b 12), with no report entry.
- A node before the player's first deck search answers like any other (M6a 09): the first
  search's prizes are a chance step.
- A goal that already holds at the node: "Already true here", no number, no line tree.

### The forward search, dev only

Until the switch (ADR 0017), a dev build (`import.meta.env.DEV`) has a **Solver** choice on each goal
card, "Site's solver" (the default) or "Forward search", so that two copies of a goal can be asked of
both (`replay/ForwardGoal.tsx`, `replay/solverChoice.ts`, `game/forward.ts`). The live site has none of it.

- The forward search has a **cap** in seconds (20 at first) or **No cap**. It has no memory cap. Changing
  the solver or the cap reruns the goal.
- While it runs: the time so far, the time until the cap if it has one, and the best odds so far, "at least
  12.3%", rising as each pass finishes. With no cap there is no estimate: how many passes are left can't
  be known.
- It ends with the odds when whole, else "at least", with the positions, the time and a warning naming any
  cards told apart later. The cap, Cancel and running out of memory keep the best odds found; the last two
  can't say whether cards were told apart, since only the search's own answer does.
- "At least" odds are rounded down, to a tenth of a percent.
- It answers this turn's goals only: the choice is off for any other. It never thins, so its card has no thinning
  choice; compare it with the site's solver at "No thinning".
- The choice and the cap last until you leave the page: they are in no Replay, Replay file, share link or
  report. A report has the goal as not run.
- No line is shown: `ForwardResult` has none.

### A result

Top to bottom:

1. The goal in words and its horizon ("This turn"; "Next turn" with "If your opponent does
   nothing on their turn"; at node 0 "By your turn 2, going second").
2. "Best line porylabs found" over the number: **64%**. A 0% answer because a piece of a
   Can attack or In play goal has no way left this turn (`docs/solver.md`, "Pieces and ways")
   says which under the number, in one line: "No way to get 2 more Energy onto Mega Lucario
   ex this turn", "No way to get Mega Lucario ex into the Active Spot this turn", "No way to
   get Mega Lucario ex into play this turn" (M6b 12). An In play or In hand piece reads as the
   goal words its part: a group by its name and the part's place ("No way to get 3 Basic
   Pokémon onto the Bench this turn"), a count with some in play by how many more ("No way to
   get 2 more Dreepy into play this turn"; M6b 45). Other 0% answers have no such line. Whole percents; "<1%" and ">99%",
   never 0% or 100% unless exact. Under it, "With your choices: 52%": the odds with the
   options picked in the line tree (the best where none is picked), every draw group weighted
   by its chance; picking a draw group doesn't change it (M6a 07, owner 2026-12-04).
3. Each of the next lists is one collapsed line (`<details>`) with a count: "Outs (4, 1
   unsupported)" opens to one list, "Riolu (unsupported), Ultra Ball, Fighting Gong, Lunar
   Cycle (Lunatone)": the goal's outs in the deck, in the hand (goal cards too) and in play
   (`docs/solver.md`, "Outs"), each card named once, an Ability in play by its name and its
   Pokémon's, an unsupported one marked "(unsupported)" (M6a 17; one list, owner 2026-12-04). "Outs: none" (not collapsed) when no card can get there (M6 22). Then "Not
   considered (1)" when cards with a card file have an effect no line rule classifies: the
   solver never plays them (`docs/solver.md`, "Outs").
4. "Card support: 2 unsupported cards · 3 not reviewed yet", opening to "Unsupported cards
   (treated as blank): …" and "3 cards aren't reviewed yet".
5. "Includes 2 prizes the log doesn't name: the odds count them as in your deck." when the
   record leaves prizes unnamed after the first search (`docs/engine.md`, Draws from an
   unknown deck).
6. No asterisk after changes by hand (`docs/adding-plays.md`).
7. The line tree, one line with pickers ("The line tree" below).
8. No report button (owner, 2026-12-17): the menu bar's Report attaches every goal, this one
   too ("Report (M6.3)"; `docs/solver.md`, "Missed lines"; `web/src/replay/report.ts`). The goal's entry in the
   report: its `answer.line` is the likeliest line in log sentences, `outs` the card names,
   `notConsidered` the Not considered card names; the report's `record` is the game and
   `cardSupport` the card-support data version. A failed run's entry carries its error.

### The line tree

One line at a time, never nested (M6a 07; `docs/solver.md`, "The line tree"; the rule is in
`docs/ux-guidelines.md`):

- Rows run top to bottom. An **action row** is one action, in its log sentence with its
  thumbnail ("Played Ultra Ball, discarding Drakloak and Iono; put Dreepy into your hand"): a
  card's play and its choices are one row, never a row per engine command. Every action of
  the line has its row, a choice with one answer included (Lunar Cycle's discard with one
  Basic Fighting Energy in hand is in its row's sentence).
- A **decision with options** is a picker titled "Your play" (solid, accent border): each
  option in words with its odds,
  the best first ("Play Ultra Ball · 89%", "Keep Ultra Ball for the shuffle · 87%", "Take
  Judge · 52%", "Use Lunar Cycle · 70%").
- A **chance step** comes after the row of the play that causes it (Lillie's Determination,
  its sentence naming what the group drew; with "No way to the goal" picked, a plain "Play
  Lillie's Determination" row). It is a picker titled "If you draw" (or "If your deck still
  has", "If the coin flip is"; dashed and muted, for looking, not choosing): each draw
  group by its outs with its chance and its odds after ("Riolu, a search for Solrock · 15% →
  100%", "Riolu or Solrock, Basic Fighting Energy · 3% → 70%", "Basic Fighting Energy, 1 thinning
  card · 35% → 13%", "No outs · 1% → 28%"),
  likeliest first, then "No way to the goal · 2%", which ends the line. Groups with the same
  outs, thinning cards and odds are one entry (`docs/solver.md`, "Built (M6a 07)"). Under it, "For example: …", the hand the line deals for that group, the
  cards the group's name counts in a muted orange ("2 Fighting Gong").
- The first deck search's **prizes** (before it they are unknown, M6a 09) are a chance step
  titled "If your deck still has": each group by the goal cards it leaves in the deck, up to
  what the goal is short ("Riolu · 99% → 100%"), then "No way to the goal" (every Riolu
  prized). No "For example": its example's cards would be the prizes.
- A **play choice is one group** with the plays made only because it is picked (play Ultra
  Ball: the picker, Ultra Ball's row and benching Makuhita): a rule down its left, then a gap
  before the plays every option makes (Lillie's Determination).
- Picking another option or group rewrites every row below at once (the solver valued them
  all up front); a picker that exists only under one option appears only then.
- A play whose draw comes once the goal holds (Enriching Energy attached last) ends the line:
  its row in words ("Attach Enriching Energy to Riolu"), then "Goal reached"; the draw isn't
  shown (M6b 21). No step sums outcomes into "N others".
- It opens on the **default line**: the best option at each decision, and at each chance step
  the likeliest group that can still reach the goal. A line ends "Goal reached" or "Can't
  reach the goal".
- **Clicking an action row** puts the board there: the line as picked opens as a branch of
  the record, dealing the example hand of each group picked, shown in the log as branches are
  ("↳ Play Judge, then if you draw Riolu (34%)") and as a branch marker on the timeline; the
  row shown is highlighted. **Back to the main line** (or Esc; **Back to the branch** when the goal is on one)
  returns to the goal's node.
  Lines are temporary: never in the Replay, gone on reload or when the Replay closes, and they
  take no notes (the note bar is hidden on them) and no goals (no Add a goal while one is open; deleting
  the goal closes its line). The picks and the tab's scroll are kept by the page, so a phone's sheet reopens
  where it was.

### Goals and notes

- A goal card has **Edit** (reopens the builder with its goal and horizon; Find odds
  replaces it in place and reruns, keeping its note) and **Delete** (at once; asks first
  only if it has a note). More goals at a node: Add a goal again.
- **Notes** (M6.3, owner 2026-12-17; like a slide's speaker notes): plain text, up to 2,000
  characters, the count against the limit always shown under the text (owner, 2026-12-17). Any node of the record takes one (node 0 of a
  new game and branches included); the temporary lines from the line tree don't.
- **The note bar** is the only place a node's note is read or written: one plain text box
  at the top of the board, under the menu bar, with a note icon at its left and a chevron at
  its right (▾ folded, ▴ unfolded). Folded, it is one line: the
  note's first line (an ellipsis when there's more), or a muted "Add a note". A tap unfolds
  the same box down over the opponent's area to about the middle of their Bench (their
  Active, the caption and your side stay in view), saved as you type; emptied, the note is
  gone. It folds when it loses focus (a click anywhere else; owner, 2026-12-17), on its ▴,
  or on Esc.
  The same on phones.
- **A goal's note** is its own section at the bottom of the goal card: a divider, a small
  "Note" label, the text box, set apart from the result and the line tree.
- **Markers:** the timeline gets a note marker (the note icon) and a goal marker where a node has them. A
  log entry with a note shows a **Note** button (our note icon, a page with two lines of text, bigger,
  at the entry's left edge over its card and the gap beside the log), never the text: it jumps
  there and unfolds the note bar. Hovering the timeline's note marker or the Note button shows
  the same tip: "Note: " and the note on one line, capped near 20 characters at a word with
  "…" (owner, 2026-12-17). The goal icon jumps there and opens Calculate.
  Built (`web/src/replay/NoteBox.tsx`): folded, a button in the box's place (aria "Note:
  <first line>" or "Add a note"), kept hidden in place while unfolded so the board never
  moves; unfolded, the textarea grows from the same top edge, its height measured to the
  middle of the top area's Bench row (10rem until measured), focused with the cursor at the end. Switching to another
  window doesn't fold it. A note with only spaces counts as empty. The log's Note button is "Note"; on a
  phone it closes the log sheet. A goal's note is a fieldset ("Note" legend under a divider)
  that also saves as you type.

## Built (choices made while building)

- Player colours go by seat, not by player number: the bottom player is blue, the top one
  red (both modes), so "you" keep one colour when Viewpoint flips the board.
- The Stadium sits near the left of the middle line (half a card in from the edge; in the
  vertical view right of the prize column), with the caption centred on the board and kept
  clear of it.
- The horizontal view needs a window at least 60rem wide with width/height ≥ 0.97. The
  owner's roughly square desktop window (about 0.96) is just on the vertical side.
- The timeline's pointer handling is on the bar; a hidden range input under it is the
  slider for keyboard and screen readers.
- Damage badges are neutral (text colour), so they never read as a player's colour.
- Special Energy is a ringed neutral circle; its name is in the label and the close-up.
- The Calculate tab (M6 06): setup nodes have setup goals (M6 15); the end of the
  game says "Calculate works on your turns" like the opponent's turns (with the jump on a
  player's record). A cancelled goal says "Cancelled" with **Find odds** to run it again
  (Edit and Delete came with 07). The builder has **Cancel** when the node already has
  goals. "Unsupported cards" and the drafts count cover the turn player's whole decklist
  (what a run could draw), not only the cards a run touched. A run that fails says
  "Couldn't find the odds:" and why (the opponent has a choice, a card the engine can't run).

- The line tree (M6 09, redone in M6a 07, `replay/LineTreeView.tsx`): an action row is the
  log sentence of a record node of the line; a card whose action waits for a chance (Lillie's
  Determination's draw) shows its row under the chance step's picker, since its sentence
  depends on the group. Pickers are native selects (`aria-label` "Options", or the chance
  step's title). A line opens on its own record (the record as you knew it, cut at the goal's
  node, with the line after it), never the Replay's, labelled by what was picked on its way
  ("Play Judge, then if you draw a search for Makuhita (17%)"; with nothing to pick, "The best
  line"). A class of many alike cards in a group's name reads "5 other cards"; the example
  hand names them. A tree from the reference search (no groups) names each outcome by its
  cards, and an outcome it lists without a line can't be picked.

- Goals in the Replay (M6 07): a goal is stored as the builder's rows (typed parts, so Edit
  reopens it exactly) with its horizon and note; results are never stored. A code with a goal
  part or horizon this version can't read refuses to open, with a message. A goal is set on any
  node of the record, branches included (M9.1 05, `docs/adding-plays.md`). A goal's link under "n more goals" reads "Turn: goal in words".
- Goal parts (M6 12, 13): each builder row starts with a **Part** dropdown (In hand, In play,
  Can attack, Energy attached); changing it starts the row afresh. Can attack lists the deck's Pokémon
  names that have attacks, then that name's attacks (every print's, by name). Energy attached
  offers **Any** and the types of the deck's Basic Energy, at least 1 up to the deck's
  matching Energy cards. Each part reads whole in words ("At least 1 Ultra Ball in hand and
  Riolu can attack with Accelerating Stab", "At least 2 Fire Energy on Dragapult ex").
  In play's **Where** (In play, Active, On the Bench) is left out when the card or group is
  only Stadiums. **New group** under the rows opens the odds page's group editor (shared,
  `components/GroupEditor.tsx`); the goal's groups with cards are saved with it in the Replay
  (`ReplayGoal.groups`), and Edit reopens them.

## Later

- Sharper close-ups would need a second, large image URL per card (CLAUDE.md allows one
  today). Check on real phones whether the scaled small image is good enough.
- Animation of moves.
