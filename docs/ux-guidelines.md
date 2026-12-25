# UX guidelines

Rules for the site's UI, mostly from the owner's feedback while using it. Read this before
UI work. Add a rule when feedback points at a pattern, not a one-off. Keep each rule short,
with the reason.

## Tables

- **One row-separation cue: faint zebra stripes, no row borders.** Separation is drawn on
  every row all the time; stripes and borders both do that job, and using both reads as
  busy. Stripes help follow long rows of numbers, on touch screens too. Stripe data rows
  only; section header rows don't count and the stripes restart after them. A rule under the
  header row is fine: it separates names from data, not row from row.
- **One focus state, in the same neutral tint as the stripe, only stronger.** Hover shows
  which numbers belong to which card. No click-to-pin highlight: it was tried and dropped
  as clutter. Mouse only
  (`@media (hover: hover)`): on touch screens a tap highlight lags the tap and adds little,
  so phones get the stripes alone. Don't colour it with the accent: keep the accent for
  links, focus rings, and meaningful highlights. Use the shared `--row-stripe` /
  `--row-hover` tokens, derived from the theme colours so they work in dark mode. Rows set
  `--row-tint` and cells paint it.
- **Tables must be readable without hover.** Touch screens have none, so never put
  information only in a hover state.
- **Label column sticks when a table scrolls sideways** (`.sticky-col`, opaque, layering the
  row tint over the page background), so the card name stays in view on a phone.
- **Header row sticks to the top of the window while the table is in view**
  (`.table-scroll.sticky-head` + `useStickyHead`). Use native `position: sticky`, never a
  script that moves the header on scroll: that lags a frame behind, so rows flash over it and
  it sits low on phones. Sticky only works if the wrapper doesn't scroll sideways, so the
  hook turns sideways scrolling on only when the table doesn't fit. Keep tables narrow
  enough to fit a 360px phone (smaller text, two-line column names) so the header sticks there.
- Numbers right-aligned with `tabular-nums` so digits line up; the label column is left-aligned,
  and so is its header (`th.label-col`). Mark it by class, never by column position: a
  positional rule leaks into other tables.
- Wide tables scroll inside `.table-scroll` instead of widening the page on mobile.

- **Column explanations go in header tooltips** (`HelpHeader`), not in a paragraph above
  the table. Each one opens on hover, keyboard focus, or tap, closes on Escape, and is read
  by screen readers. Dotted underline marks headers that have one. Never use only the native
  `title` attribute: it doesn't work on touch or keyboard. Keep must-read information
  visible, not in a tooltip.

## Card lists

- **One card order everywhere** (`sortEntries` in `web/src/deck/order.ts`, applied in
  `useDeckText`): tables, dropdowns, group checkboxes and the deck view all list cards the
  same way, so a card is always where you expect it. Pokémon, then Trainers, then Energy.
  Trainers and Energy go by count, then name. Pokémon keep each evolution line together,
  most basic stage first, and lines go by their total copies. Exported decklists and share
  links keep the user's own order.
- **Every card picker is a `CardSelect`** (`web/src/components/CardSelect.tsx`): any
  dropdown that picks one of a deck's cards or groups (a "card identifier"). It lists them
  under Pokémon / Trainer / Energy / Groups separators (native `optgroup`, empty sections
  left out) and labels same-name cards with their print. Never hand-roll a `<select>` of
  cards; extend `CardSelect` instead, so all pickers keep the same behaviour and look.

- **Print choices list the newest print first** (`CardDb.newestFirst`: set release date,
  then number), wherever you pick which print a card was. Recent prints are the likeliest.
- **Card names show the card's image** (`CardName` in `web/src/components/CardName.tsx`):
  wrap every card name in a table or list with it, so look-alike cards (several Applin) can
  be told apart. It opens on mouse hover after a short delay (instant while moving between
  names), on keyboard focus, or on tap; Escape, a tap elsewhere, or scrolling closes it. The
  preview never catches the pointer, so it doesn't block the names under it. The image is
  the card's display print (the same print everywhere). When it fails to load, the backup
  URL is tried (`useCardImage`), then the card is drawn without an image. Same-name cards also get their print
  in the label (`cardLabeler`), because tables must be readable without hover.
- **Anything that opens on hover gets the dotted underline** (help headers, card names), so
  the one cue means "more here" everywhere. Where it repeats down a whole column (card
  names), draw it fainter and go full strength on the one being pointed at, so lists don't
  look busy.

## Board views (replay, later the recorder)

- **Our own look, never a copy of PTCG Live.** Borrow layout ideas (the official playmat
  layout, a log beside the board), not their art, mat, badge shapes or colours, and never
  the official card back or Energy symbols: draw our own. It keeps the fan site clearly
  separate from the product.
- **No hover previews where cards are already pictures.** Tap or click opens a close-up;
  hover previews stay on card _names_ (log, tables).
  The unsupported badge is the exception: hovering it says at once, in our own tip
  (`.hover-tip`, never the browser's `title`), which parts of the card have no effect, as the
  close-up does.
- **No state shown by colour or rotation alone.** Rotated cards (Asleep, Paralyzed,
  Confused), player colours and highlights always come with a text label or aria label.
- **One automatic layout per window shape, no toggle.** Wide landscape gets the log as a
  column; everything else gets it behind a button.
- **Every card in play is one size** (owner, 2026-12-16): Active, Bench, prizes, Stadium,
  deck and discard all take the board's card width, which leaves room for a five-card Bench,
  so no zone shrinks on its own; when room runs short they all shrink together. The one
  exception: a Bench past five (a Stadium allows up to 8) changes on its own side only: one
  row, or two rows of four (filling the row nearest the Active Spot first, growing toward
  the hand), whichever gives the bigger cards, never bigger than the board's (owner,
  2026-12-19). The rest of the board keeps its size. Your hand is a
  little smaller (85%), to read as apart from the board; the opponent's hand is a strip of
  small backs.
- **Labels inside card slots are centred both ways** ("No Stadium"), so an empty slot reads
  as one tidy box. Centre on `.slot` itself, not per label, so new slot labels get it too.
- **An empty zone's slot sits exactly where its first card would.** Render the slot in the
  card's own place (same wrapper and position rule), never placed by a separate rule, so the
  two can't drift apart (the top player's empty prize slot once sat at the wrong end).
- **The board never changes size or shifts while scrubbing.** Each player's area keeps one
  size all game: rows have fixed heights in card sizes, with room reserved for the hand,
  highlight outlines and scroll bars, and labels that come and go (conditions) overlay a
  card instead of adding a line. The grey gap around the areas is even on all four sides.
  Moving between actions should change only what the action changed, or the eye chases the
  layout instead of the cards.
- **One highlight style for every card, following the card's corners.** Same
  colour, width and offset on hand, piles, prizes, Stadium, Active and Bench, with the
  card's own corner radius on the outlined box, and groups (a hand strip, the prize stack)
  highlighted per card. Rows that can light up several cards keep enough gap and padding
  that outlines neither merge nor get clipped. Mixed styles read as different meanings.
- **A vertical wheel over a row that scrolls sideways scrolls the row** (the hand). A mouse
  has no sideways wheel, so otherwise the row can only be dragged by its scroll bar.
- **Scrolling inside a scroll view never scrolls anything else** (owner, 2026-11-30): at
  its end the wheel or swipe stops there instead of moving the page. Every box that scrolls
  on its own (hand, log, question panel, dialogs, card strips, note boxes) has `overscroll-behavior:
contain` (`-x` for rows that only scroll sideways, so a vertical wheel over a wide table
  still scrolls the page), and the hand's wheel handler swallows the wheel at either end.
  A box whose content fits isn't a scroll view: the page scrolls as usual over it.
- **No label rows on the board; cards get the height.** The hands have no "Hand 7" label
  (the cards show it; the top strip lists them on tap). Each player's name sits in their
  area's outer corner (top left, bottom left), over the board so it takes no height. A label
  that needs a row of its own costs every card on the board some size.
- **Questions about the board are answered on the board.** One banner style at the very
  top (under the menu bar) for every question; when the answer is a card instance, its
  options are highlighted on the board, and anything else (a print, a prize) goes in a
  **panel that folds out of the banner** like the note bar (owner, 2026-12-19): one box
  with the banner's width and corners, cyan only behind the banner's part (the options sit on a faint cyan, your side of the board's tint), down over the opponent's side only, so it's
  clear there's a board to look at. A tap on the banner unfolds it, a tap elsewhere folds it,
  hover outlines the folded banner, and a ▾ / ▴ says which; no button for it. Never a modal
  dialog, so the banner's Back / Next, the scrub buttons and the log column stay in reach. The board outlines the card in question when it can (aria "in question"). A question about a card's print shows the board just
  after the action, with that card as a big question mark (its name only in its label): the question is about
  the card you see, never the board before it. Each question opens unfolded. Picking never happens on a bare tap:
  tap opens the close-up as everywhere, and the close-up has **Confirm** for options. The
  banner's **Next** stays disabled until a pick is confirmed, then is strongly highlighted,
  so it's obvious when you can move on (`docs/live-import.md`).
- **The cards in question stay highlighted once answered** (owner, 2026-12-18), on the board
  or in a panel: every option on the board keeps its outline, and the prize panel's unknown
  and filled-in prizes all glow (the taken ones aren't in question and don't).
- **Multi-select questions toggle in the close-up, too.** "Pick one or more" (the
  opponent's prints) still never picks on a bare tap: the close-up's button reads **Add**
  or **Remove**, picked options show "Picked" in the grid, and Next enables once at least
  one is picked. Say what to pick in the player's terms, whose cards included ("Pick every
  one you saw your opponent play"), not how the importer uses the picks.
- **Reporting a problem is always one tap away while the site asks you something:** the
  menu bar's **Report** is on every import step, since a missing option is the moment you
  notice a bug. The site never lets you override its options instead; a wrong option list is
  a bug to report.
- **Adding to a record never covers the board** (owner, 2026-12-23): its tools sit in a panel under the
  board, one height whatever it shows. Only picking from a pile, searching for a card and Look open
  over it. The layout is in `docs/adding-plays.md`.
- **A play is solid, a change by hand is dashed** (owner, 2026-12-23), in buttons, in the outline of
  where a card can go, and in the caption's "Play" / "By hand" tag; the board has a dashed frame while
  By hand is on, a solid one while Play is. Always with the words, never the line style alone. Only a play changes what the turn
  has used.
- **A tool that sets a state shows that state** (owner, 2026-12-23): the Special Conditions are toggles,
  pressed when the Active Pokémon has them, never buttons that only add.
- **What only one card can do shows once it's tapped**, beside the general tools (Cards on
  it, Look), so the tools stay few enough for a phone's width.
- **A turned card keeps its size** (owner, 2026-12-23): Asleep and Paralyzed turn the Active sideways at
  full size; its row has room either side.
- **The centre shows a card only when the board can't.** A card the action moved is
  highlighted where it went (Ultra Ball's find in the hand, Poffin's on the Bench); only
  cards that can't be highlighted (put into a deck, looked at and put back) go in the
  caption's strip. Never the whole deck a search looked through.
- **The caption sits on an opaque pill** over the meeting of the two areas. The middle line
  gets just enough height (`--mid-h`) that the pill only grazes the Active cards' edges, not
  their tops: the rest of the height goes to the cards.
- **Question panels keep their actions at the top** (Back to your
  prizes), sticky, so they're in reach without scrolling past the options. The panel
  doesn't repeat the banner's question as a heading (it costs lines on a phone), only a
  step within it ("What was this prize?").
- **A close-up's option goes at the top, centred, in line with the ✕** (Confirm, Add, Make
  unknown; `Dialog`'s `head` row, which stays put while the dialog scrolls). What's under
  the card (Evolved from, Attached) sits below a line per group, centred.
- **Large tinted areas use opaque colours** (the tint mixed with the colour beneath), not
  transparency: Chrome can draw low-alpha backgrounds as faint uneven tiles.
- **A pile whose contents are partly known shows them in groups** (owner, 2026-11-30). The
  deck and the prizes list "Known in your deck" / "Known in your prizes" (cards the player
  knows are there) and "Not seen yet" (the unseen cards: in the deck or prizes). When only
  one group has cards, its heading is the only title. After the first deck search nothing
  is "Not seen yet": prizes a Live log never names show face down in "Known in your
  prizes", and the deck doesn't split around them: they count in "Known in your deck",
  with one line ("Includes 2 prizes the log doesn't name"), as the solver counts them
  available (owner, 2026-11-30). Before that search, the prize list also has "Face down", the prizes themselves, where
  one can be named. Known top and bottom cards come first ("Top", "Bottom"), a
  known top card shows face up on the pile. Show what the player could know, labelled as
  such; never more.
  The opponent's deck lists "In their deck or hand" and "Seen this game" instead
  (`docs/replay-viewer.md`, Knowledge). Every number is what's certain, as a plain number
  ("2", never "at least 2" or a likely guess): players read it as known for sure.
- **A pile looks as thick as it is** (owner, 2026-12-16): the deck, discard pile and Lost
  Zone show a side under the top card, one solid band as thick as the pile is full (a full
  deck at most; separate card edges looked uneven). The bottom of the pile stays put and the
  top card sinks as it empties, as a real pile does. Only a look: the count says how many.
  Each pile, side included, sits as far from the middle line for both players, and the
  discard pile sits a little further out than the row, clear of a full deck's side.
- **Only piles whose order matters say "Order not known"** (owner, 2026-11-30). A deck's
  order matters, so its groups say it, but only beside a known Top or Bottom: otherwise
  it goes without saying. A deck with nothing known says "Cards not known". Prizes never do, face up
  or down, yours or the opponent's, nor a group shown in the prize list: their order never
  matters, so the line is noise.
- **The page behind a dialog doesn't scroll** (owner, 2026-11-30): while any dialog is
  open (close-ups, pile lists, the log sheet, reports), only the dialog scrolls, and its
  scrolling doesn't chain to the page (`index.css`, `html:has(dialog[open])`). Every
  dialog uses `replay/Dialog.tsx`, the native `<dialog>`, so the rule covers new ones too.
- **A pile's card list is one size** (owner, 2026-11-30): wide on a desktop (many columns)
  and a minimum height, so it doesn't jump between a 1-card and a 40-card pile.
- **Import questions offer Skip** (owner, 2026-11-30): the first options that make a valid
  game, explained on hover, for players who don't need the game recreated exactly.
- **Support marks show with analysis, never on the plain board** (owner, 2026-11-30).
  Analysis results list "Unsupported cards" and mark them inside the line tree, and the
  board's marks show while the Calculate tab or sheet is open; a replay without analysis
  stays clean.
- **A log entry jumps to its node from anywhere in it** (owner, 2026-12-17): its text,
  changes and icons let the click through; only their own buttons (card names, the Note
  button, the chevron) take it. Anything new added inside an entry follows suit.
- **Something that folds on a click outside highlights only while the pointer is over it**
  (owner, 2026-12-17; the note bar): open means focused, so no focus edge; a plain edge when
  the pointer leaves says a click there would fold it.

## Analysis and Replays

Settled with the owner on 2026-11-30; the design is `docs/replay-viewer.md`, "Analysis,
Replays and notes".

- **Nothing closes work away** (owner, 2026-12-17): every Replay is saved, so opening or
  making another never asks first; only Delete, and Remove for a branch or a set-up board, lose work, and they ask, inside the page.
- **A Replay address that opens no Replay is the home page exactly** (owner, 2026-12-20):
  an unknown `/replay/<id>` and a share link that can't be loaded show Your Replays with the
  site header and the home page's width (no menu bar, not full width), the error line over
  it. One view for both (`NotOpened` in `pages/Replay.tsx`, the layout's plain page).
- **The Delete that confirms a delete is pink** (owner, 2026-12-19): `button.danger`, filled in
  the tertiary pink, wherever the site asks before deleting (a Replay, from the list or the
  File menu; a goal with a note), and on the Remove of a branch or a set-up board. Cancel stays a plain button.
- **A Replay's actions live in its menu bar** (owner, 2026-12-17), Google Docs style: logo,
  name, File, View, Report, with the site nav under a ☰. Buttons over the board are for the
  board; the bar gives the board its height back. Its menus work by keyboard like any
  popup: they open from the keyboard on their first item, the arrows move, Escape closes
  back to the button that opened them, and a click elsewhere closes them. A menu's button
  (File, View, the ☰) looks like a button at rest (owner, 2026-12-18): an edge and a fill
  barely off the page's, with a down caret on File and View; not bare text that only shows
  its edge on hover.
- **Reporting is one place** (owner, 2026-12-17): the menu bar's Report opens the Report
  dialog, and it says what gets sent. No question panel, prize panel or goal card has its own
  report button; the report attaches every goal in the Replay with its run, and its error when
  it failed, and says which one is open. The one exception is the import's stop note, which says what stopped the import.
  Away from an open Replay, the site header has the same Report button (and About has it in
  its text), opening the same dialog with only what you write and the site's version
  (owner, 2026-12-19). It looks the same everywhere (`replay/report.css`): just the flag icon,
  named Report, its tip saying what it's for (owner, 2026-12-19).
- **The Discord button** (owner, 2026-12-22): in the site header beside Report, at its size:
  just the logo, in Discord's own colour so newcomers notice it, its tip saying "Join our
  Discord". An open Replay has it under the ☰, since that bar is for the Replay. Only the
  welcome dialog's has the text beside the logo; the footer and About link it in text.
  The invite is written once (`components/discord.ts`).
- **A node's note is read and written on the board** (owner, 2026-12-17): the note bar at its
  top, like a slide's speaker notes; the log only marks and jumps (a glimpse on hover, as on
  the timeline).
- **Answers are about where you are.** The Calculate tab shows the current node's goals;
  the rest of the Replay is a short list of jump links, and markers on the timeline and in
  the log. Never a wall of every result.
- **A form that's empty opens ready to fill.** Where there's nothing yet (no goals at
  this node), show one line saying what it's for and the form itself, not a button that
  opens it.
- **Pick cards by name when the goal is about the future.** Goals name Pokémon
  ("Dragapult ex"), never a card instance on the board: the next copy counts as much as the
  one in play.
- **Words that go without saying are left out.** The horizon is "This turn" / "Next turn",
  not "By the end of this turn"; a passive opponent gets a small line ("If your opponent
  does nothing on their turn"), not a longer label.
- **Numbers never claim more than they are.** Whole percents, with "<1%" and ">99%"; 0% and
  100% only when exact. No partial number while a search runs: show the seconds so far, the
  estimated time left and Cancel instead (M6b 43: "Finding odds… 12s · about 20 s left").
  The estimate is rounded and appears only once it means something; never a progress bar or
  a percent done, since the share behind it is rough. The dev-only forward search is the exception: its
  odds so far show as "at least", since they never fall (`docs/replay-viewer.md`).
- **The answer is the best line found, said once** (owner, 2026-12-03, M6a; 2026-12-04: the
  label above the number, and "With your choices: n%" under it, the odds of playing the
  options picked in the line tree, every draw weighted by its chance; looking at another draw
  group never changes it). A plain percentage labelled "Best line porylabs found", never "At least" or "About"; then
  a muted "1 line couldn't be checked: the odds may be low" when lines were skipped (M6a 18:
  no details on the page, they go in the report), the outs and "Not considered" (cards no
  rule plays). "Too big for now" is that
  alone: the widest draw is in the report only (owner, 2026-12-10). Reporting an
  answer is the menu bar's Report (it attaches every goal; "Reporting is one place"). Words:
  goal, line, odds; never solver, rule, sample(d) or called.
- **A number from fewer lines says so** (#103): the thinning option ("All thinning", "No
  thinning searches", "No thinning") is a dropdown in the goal builder, above Find odds and
  starting at "No thinning" (an edited goal at its own level), and on each goal card, under its
  horizon, where changing it reruns the goal, also while it runs. Below "All thinning" a muted line under the odds names the level
  ("No thinning searches", "No thinning"), so a lower number is never silent; "All thinning" shows no line.
- **A 0% the analysis can explain says why, in one line** (M6b 12): when a piece of the goal
  has no way left this turn, a plain line under the number names it in the player's terms
  ("No way to get 2 more Energy onto Mega Lucario ex this turn"). Only for that reason: a 0%
  with no such fact gets no line, never a guessed one.
- **What this version can't answer is "Not available yet", never an error** (M6b 12): the
  builder offers every part, and a goal the analysis doesn't cover yet says so in muted text,
  with no report entry, rather than a red "Couldn't find the odds".
- **Long running work never blocks the page.** It runs in workers, queues ("Waiting"),
  survives moving to another node, and can be cancelled. Saved work (a Replay) reruns only
  what you look at.
- **A line tree shows one line at a time; choices and draws are pickers, never nesting**
  (owner, 2026-12-03, M6a; nesting doesn't fit a phone). Rows run top to bottom, one action
  each in its log sentence, never an engine command. A decision with options is a picker
  showing the option and its odds; a chance step is a picker over its draw groups, named by
  their outs, each with its chance and odds after; the groups with no way are one entry, "No
  way to the goal", which ends the line. Pickers are native selects, full width, so they fit
  a phone. Picking another rewrites the rows below.
- **A picker comes after the play it belongs to** (owner, 2026-12-04): the row of the card
  played is above the picker over what it drew (Lillie's Determination), and above the
  options that answer its choice (what Meowth ex's Last-Ditch Catch takes), never below.
- **Your plays and what chance gave look different** (owner, 2026-12-04): a picker of options
  is a choice of how to play ("Your play": solid, accent border); a picker of draw groups is
  for looking at what could happen ("If you draw": dashed, muted). Each has its words over
  it, never only an accessible name.
- **Options at one step never read alike** (owner, 2026-12-08, #69): options that would
  read the same ("Retreat into Mega Lucario ex" for either of two on the Bench) collapse
  into the one with the best odds. When their odds differ, the kept one names its target
  ("Retreat into Mega Lucario ex (Bench 2)", "Attach Basic Fighting Energy to Riolu
  (Active)") so the player knows which copy is best; equal, it keeps the plain label. A lone
  option is no option: the step is just the line's next play.
- **A choice is grouped with what only it does** (owner, 2026-12-04): the rows made only
  because an option is picked sit with its picker, marked as one group, and a gap follows
  before the rows every option leads to, so it is plain which plays are part of the choice.
- **An example marks the cards that matter** (owner, 2026-12-04): an example hand or list
  shows the cards its group is named for in a muted orange; the rest stay plain.
- **A list's bullet sits by the first line of its item** (owner, 2026-12-04): a button or
  inline-block in a list item is aligned to the top, so a label that wraps keeps its bullet
  at the top.
- **A timeline marker sits on its node** (owner, 2026-12-04): never offset to dodge another
  marker (that reads as the next node); two at one node stack vertically.
- **Secondary lists start collapsed, one line each** (owner, 2026-12-04): under a number,
  lists that support it (the outs, Not considered, card support) are each a `<details>` line
  with a count in its summary ("Outs (5, 1 unsupported)"; opened, the outs are one list
  whether in the deck, the hand or play, each named once, owner 2026-12-04), so the number and the line tree
  stay near the top. It opens on the best option and, at each chance step, the
  likeliest group that can still reach the goal.
- **Looking at a line never changes the Replay.** Lines open as temporary branches with
  **Back to the main line** (**Back to the branch** for a goal on one) and take no goals or notes.
  Those go on the Replay's own actions, its branches included.
- **The replay view never sends you to another page's tool.**

## Look

The site's own look (M6.1, owner grill 2026-12-15). Values are picked by eye on the style tile
at `/dev/style`, which stays the reference; rules land here as they're picked.

- **Pink and cyan, by seat: cyan is you, pink the opponent** (blue good, red bad). Porygon's
  pastel pair (owner, 2026-12-16): a sky cyan (OKLCH hue 215) and a salmon-leaning pink (hue
  5), bright and light. Each hue comes in three shades: the pastel fill, a darker line for
  outlines and borders (a pastel outline vanishes on the light background) and a darker text
  shade. Pastel fills are light in both themes, so text on them is dark in both.
- **The accent is grey, pink the tertiary; blue is only ever you** (owner, 2026-12-17). The
  seat hues are the site's only colours (a gold accent was tried and read as busy beside
  them). Selection is neutral: button edges darken on hover and focus, the primary button is
  filled in the text colour, the selected tab and the current page are a grey cut shape with
  bold text, the current log entry a grey row (`--selected`). The one gold is `--mark`, for
  the log's note and goal icons (owner, 2026-12-17). Cyan is kept for your seat
  in the replay, so it never means "selected". The one exception is the Replays page's New
  button, in the question banner's cyan tint (`button.blue`; owner, 2026-12-19). Status colours use the seat hues: good is
  cyan, bad is pink. Neutrals are a pure grey, untinted, written with hue `none` so that
  `color-mix()` in OKLCH keeps the other colour's hue (a grey at hue 0 turned cyan mixes
  purple).
- **Light and dark follow the device unless the player picks one.** The header's theme
  toggle (`ThemeToggle.tsx`, a switch: sun and moon, a thumb sliding over the scheme in use)
  shows the device's scheme until the player flips it; a flip pins
  it with `data-theme` on `<html>`, kept in localStorage and applied in `index.html` before
  the first paint, and there is no way back to following the device. Every colour is a
  `light-dark()` token, so a pinned scheme needs no other CSS.
- **Colours are derived, never picked as hex.** `src/dev/styleTokens.ts` derives them and
  `:root` holds them as `light-dark()` pairs (a test keeps the two in step), OKLCH from the two hues, with the chroma
  lowered as far as sRGB needs so the hue never shifts (cyan can't be strong at mid
  lightness). A difference that gamut fitting erases isn't a choice: accent muting was tried
  and dropped because it barely showed.
- **Colour and shape only, never Porygon itself.** No silhouette, face, sprite or polygon
  mascot: the name already leans on a trademark, so the look stays clearly our own.
- **A cut pair of corners on our own chrome; real card images keep theirs.** The top-left and
  bottom-right corners are cut at 45° (owner, 2026-12-16): buttons, fields, panels, tabs,
  dialogs, goal cards, Replay tiles, the caption pill and floating tips (class `cut`; buttons, fields and
  the header's tabs have it by default). A picture of a card is never clipped, and our card
  backs keep the cards' shape. The shape is two background gradients, not a clip, so nothing
  inside is cut off and `background: none; border: none` takes it away (bare buttons over
  cards). The edge gradient lies under the fill, so a see-through `--fill` shows the edge
  colour across the whole box: a box with a visible edge needs an opaque fill
  (`var(--surface)`, or a `color-mix` into it). Focus shows as a stronger edge, since a square outline wouldn't follow the cut; a
  floating box's shadow is a `drop-shadow` filter for the same reason. A dashed edge can't
  follow the cut, so a dashed field (the line tree's "If you draw") stays square.
- **A highlighted card glows** (owner, 2026-12-16): a 2px ring in its seat's line shade
  hugging the card's own rounded corners, with a soft glow of the same colour around it
  (`--glow`). A highlight takes the colour of the side of the board it's on: your cyan,
  the same shape in the opponent's pink on their side. The Stadium is on both sides, so it takes
  the colour of whoever's turn it is. The glow is never cut off: a row that clips or
  scrolls pads `--glow-room` and takes it back with a negative margin, so the glow spills
  over its neighbours rather than stopping at a box edge.
- **Our own card back: the porylabs p on a dark field, coloured by seat** (owner,
  2026-12-16). Your backs are slate blue, the opponent's rose slate (the same darkness and
  strength on the pink hue). The p is `web/src/assets/monogram.svg`, the owner's design:
  pink stem and top, cyan bowl, a white counter, recoloured by the site through its classes
  (`mono-pink`, `mono-cyan`, `mono-light`; keep them when exporting again). Its colours are
  mixed a tenth toward the field (in OKLab, which keeps each hue) so it sits in the back;
  every shape has a thin outline, darker than the field, round the p and where its colours
  meet, scaling with the card. The back has the real cards' shape and rounded corners (no
  cut corners) and one border of its field's hue, lighter than the field so the card's edge
  shows on the mat (owner, 2026-12-16; a darker one blended in and made backs look narrower
  than faces, and a much lighter one stood out too much). The field inside it has rounded
  corners, half the card's rounding. Seat colour is never the only cue:
  the area's name says whose cards they are.
- **Counters on cards are our chrome, never round pills** (owner, 2026-12-18). Damage is a
  diamond (a square turned 45°, the cut angle) in the text colour, ringed in the surface
  colour, over a Pokémon's top-right corner. A pile's or a seen card's count is a tag flush
  in the card's corner: its outer corner follows the card's rounding, the corner pointing
  into the card is cut, and nothing hangs past the card's edge. The prizes' count has no card
  corner to sit in (the fanned stack), so it floats: a cut chip (`.cut`) hanging a little past
  the zone's edge. Both numbers are Chakra Petch. Markers floating over a card (Special
  Conditions, Ability used, the Pick tag) are the same kind of cut chip in Chakra Petch; Ability
  used is fainter (muted text, no edge) since it only lasts the turn.
- **Chakra Petch for headings, the wordmark and tabs; the system font for body text.**
  Self-hosted under the OFL (Fontsource, bundled by Vite), never loaded from a font service.
  `--display` in `:root`; `h1` to `h3` take it.
- **Pastel fills, darker lines.** `--you` and `--opp` are fills; a border, outline or small
  mark on the background uses the `-line` shade and text the `-text` shade, or it vanishes in
  light mode. Text on a pastel fill is dark in both themes. The grey `--accent` fill is the
  text colour, so text on it is `--on-accent`, the page colour.

## General

- **A fold's line shows the pointer cursor** (owner, 2026-12-20): every `<summary>` gets
  `cursor: pointer` from one rule in `index.css`, so hovering its text says a click opens it.
  Don't set it again per fold.

- **Buttons are the same height as dropdowns and text boxes** (same vertical padding and
  border, and `line-height: normal`, which Firefox forces on dropdowns and text boxes), so a
  row of controls lines up instead of looking ragged.
- **A button named in text looks like the button** (owner, 2026-12-18): `<span
className="button-name cut">Skip</span>`, not bold, so the reader knows what to look for.
- **Grids of options keep rows as equal as possible, with a short last row centred**
  (`useBalancedGrid`): 7 options go 4 + 3, never 5 + 2, even when the cards shrink to fit
  the height and more would fit across. A ragged last row hanging off the left looks
  unfinished. In the prize question's fold-out the grid takes any even shape (one row of 6
  on a wide, short fold-out), whichever shows all the cards biggest (owner, 2026-12-20).
- **A layout sized from the space never changes that space, and its size follows the space
  smoothly** (owner, 2026-12-20; the import fold-out's grid flickered on resize twice). A
  grid sized to fit its box must not flip a scrollbar on and off (that narrows the box and
  re-sizes the grid: keep the scrollbar's room with `scrollbar-gutter: stable`, or measure
  the room without it), and its card size must not jump at a threshold (a fallback that
  switches to a different rule, like "as many as fit at the minimum, then grown to the
  width"); shrink to the minimum first, then scroll. And the new size lands before the
  page is painted: a resize callback that sets React state renders a frame late, so a
  narrowing window paints the old, too-wide row wrapped into extra rows; wrap the
  callback's measure in `flushSync`. Test it by resizing the window slowly, narrower as
  well as wider.
- **A name edits the same way wherever it is edited** (owner, 2026-12-17): the name becomes
  a field in place, focused and selected; Enter or clicking away saves, Escape cancels,
  spaces at either end are trimmed, and an empty name keeps the old one. No Save or Cancel
  buttons. Every place uses the one field (`replay/NameField.tsx`: the menu bar's Replay
  name, a Your Replays row's Rename), so the places can't drift apart.
- **A bar or a list row stays on one row; long text in it is cut with "…"** (owner,
  2026-12-18): the menu bar and a Your Replays row (name, when it was opened, Rename,
  Delete) never wrap at any width. Their free text (the Replay's name) is the one part that
  shrinks, cut short with "…"; the full text shows on hover and when it's edited, and isn't
  shortened anywhere it's stored. A name is never capped in length.
- **A copy to the clipboard that fails says so, and leaves the text selected to copy by
  hand** (owner, 2026-12-20). Never fail silently: browsers usually refuse a copy without
  telling the user, and the page can't tell whether they did, so the message always shows
  ("Your browser didn't let porylabs copy the link. It's selected, so you can copy it
  yourself."). Every Copy button goes through `components/clipboard.ts` (the Share link
  dialog's Copy, the Deck page's Copy share link).
- **Labels start with a capital letter**, including short status labels under a card
  ("Taken", "Filled in", "Unknown"). Running text after a "·" is still a label.
- **Dropdowns have room round their arrow:** our own arrow, inset from the right edge as far
  as the text is from the left (Chrome's native one sits nearly on the edge).
- **Text boxes show an example of what goes in them** as placeholder text (a decklist's
  first lines, the start of a log or record), so an empty box says what it wants.
  Not in a quiz, where an example looks like the answer: say what goes in ("Deck archetype"), or 0 (owner, 2026-12-24).
- **A search list that is cut short says how many more match** ("7 more: keep typing"), after the last one and not
  looking like a choice, so nothing seems to be missing (owner, 2026-12-24).
- **A box to type the answer in is focused from the start with a mouse** (owner, 2026-12-24), not on a touch screen, where
  the keyboard would cover the rest.
- **One filled accent button per task, for the action it's waiting on** (`button.primary`:
  Import, Open, Confirm, Next once it can be pressed). Everything else stays a plain button,
  so the next step stands out.
- Every new colour must work in both light and dark mode: use or derive from the `:root`
  tokens, never hardcode a one-theme colour.
- Accessibility basics are enforced by the `jsx-a11y` lint rules (labels, alt text,
  keyboard access). Fix them; don't disable them.
- **Icons are inline SVG, never emoji or symbol characters** (`replay/Icons.tsx`). Characters
  like ⏭ or ▶ draw from each device's fonts, and iOS turns some into colour emoji, so the
  same button looks different per device. SVG in `currentColor` looks the same everywhere.
- **Icon-only buttons show their name on hover and keyboard focus, plus the keyboard
  shortcut (muted) if there is one**, in our own tip (`.hover-tip`; `replay/ScrubButton.tsx`,
  the Report button), never the browser's `title`. Icons alone don't say
  what they do, and the tip teaches the shortcuts. Hover only on mouse screens, since a
  tap would leave it stuck open; screen readers get `aria-label` and `aria-keyshortcuts`.
- **A page loads only what it shows** (owner, 2026-11-29). The replay viewer doesn't load
  card support (`card-support.json`) until analysis needs it, and the image
  prefetch fetches the pokemontcg.io backup only after the TCGdex image fails. Users don't
  download what they won't see, and a missing extra file never breaks a page that doesn't
  need it.
- **What a click or key needs is ready when the page shows: a layout effect, never a
  passive one.** Listeners, refs a listener reads (`useLatest`), and any `replace` of the
  address go in `useLayoutEffect`. A passive `useEffect` runs a moment after the page
  shows, so a fast click or key (and every test) can land first: the key does nothing, or
  the late `replace` undoes a navigation. Fix the effect; don't add waits or retries to
  tests to hide it.
