# porylabs roadmap

High-level planning: the milestones, what each delivers, and where it stands. No deadlines;
ordered by dependency. Each milestone ends with something shippable on porylabs.com.
Status: ☐ todo · ◐ in progress · ☑ done.

Tickets are GitHub issues, grouped by milestone (`<milestone> <NN>: <title>`); ideas carry
the `idea` label. This file changes when a milestone's status or plan does, not per ticket.
Finished tickets' notes are in git history (the roadmap and `docs/tickets/` before 2026-12-07).

Issues: [all open](https://github.com/tylrpage/porylabs/issues) ·
[ideas](https://github.com/tylrpage/porylabs/issues?q=is%3Aopen+label%3Aidea)

---

## M0 — Foundations ☑
Repo, toolchain, CI, and the site live on Cloudflare Pages (every push to `main` deploys),
with the shell: header, nav, footer disclaimer, About, 404.

## M1 — Card data & decklist import ☑
`npm run cards` builds the compact Standard-only `cards.json` (pokemon-tcg-data, TCGdex for
missing sets, `data/overrides.json`), print IDs as PTCG Live writes them, reprints
collapsed, one image URL per card (never hosted). The decklist parser (Live and Limitless),
the deck view (`/deck`), decklists in the URL and in localStorage, and the real-decklist
test set (`data/test-decklists.json`, internal only).

## M2 — Probability calculators (first public release) ☑
Exact odds in pure TS (`web/src/odds/`): mulligans, opening hand given no mulligan, prizes,
seen by your turn N, card groups. One engine deals hand, prizes and draws together, tested
against brute force, closed forms and Monte Carlo. UX rules in `docs/ux-guidelines.md`.

## M3 — Game state & event-log format ☑
The game record (`docs/game-format.md`): initial state plus an event log, folded; viewpoints;
a tree of nodes for branches; the state and query registry. Rust types with generated TS,
the Rust crate built native and WASM, and the visual replay viewer (`docs/replay-viewer.md`).

## M3.5 — PTCG Live log import ☑
Paste a Live log and your decklist, settle what the log doesn't prove, watch the game.
Spec: `docs/live-import.md`; no guesses in records: `docs/adr/0001-no-guesses-in-records.md`.
The Rust importer (inference, questions, clues, the prize question) and the `/replay`
import flow, over the owner's Live logs (`solver/tests/fixtures/live/`).

## Engine & solver plan
Designed with the owner (grill, 2026-11-25/26): `docs/engine.md` (engine, card files,
support/review, cheats, passive opponent), `docs/solver.md` (goals, odds range, expectimax,
search), card effects as Rust: `docs/adr/0002-card-effects-as-rust.md`, Live vs official
rules: `docs/live-differences.md`. Replaces the old M4 (goldfish simulator), M5 (meta deck
coverage) and M6 (proper solver).
Re-aimed with the owner (grill, 2026-11-30): analysis in the replay view, not Explore
(`docs/adr/0003-analysis-not-explore.md`). The engine exists so the solver can enumerate
every legal line of a turn and price its chance steps.
Re-aimed again (grill, 2026-12-03): the solver follows line rules and values chance steps by
draw groups (`docs/adr/0004-line-rules-not-exhaustive-search.md`); the engine plays and checks
every step of the lines they propose.

## M4 — Engine core ☑
The one rules engine (`docs/engine.md`): commands, the step queue with choices and chance,
the check ladder, the passive opponent; setup through attacks, evolving, retreating,
Abilities, triggers, Weakness and Resistance, Special Conditions and Checkup; the `card!` DSL
(ADR 0002), generated vanilla and template cards, support and review status on the site,
and the `card-file` skill. Cross-checked against PTCG Live and the rulebook.

## M5 — Replay knowledge ☑
Direction (owner, 2026-11-30, `docs/adr/0003-analysis-not-explore.md`): the replay view
shows everything the player could have known at a node, inferred without the solver
(`docs/replay-viewer.md`, "Knowledge"): prizes face down until your first deck search, your
deck and prize lists, the opponent's deck list, the "Both players" viewpoint, known deck
tops and bottoms. Reviewed with M6a (owner, 2026-12-07).

## M6 — Solver: Odds from here ☑
Spec: `docs/solver.md`. Odds toward a goal from any node, shown in the replay view's
Analysis tab. Closed (owner grill, 2026-12-03): the exhaustive expectimax never finished
real turns, so the solver moved to line rules and draw groups in M6a (ADR 0004). What's
built stays as the tests' reference.

## M6a — Solver: line rules and draw groups ☑
Spec: `docs/solver.md`, "Line rules and draw groups" and "The line tree";
[ADR 0004](docs/adr/0004-line-rules-not-exhaustive-search.md),
[ADR 0005](docs/adr/0005-outs-are-ways-with-requirements.md),
[ADR 0007](docs/adr/0007-refused-line-skipped.md). Line rules propose the lines, the engine
checks every step, draw groups value each chance step by the closed form. A line's odds are
exact and never over-claimed; a line no rule proposes is a missed line, found by feedback
and the tests. In hand goals, this turn. Reviewed and accepted by the owner (M6a 10, with M5,
2026-12-07); its code review and the wide run's reruns wait for M6b's. [Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM6a)

## M6b — Can attack goal ☐
Spec: `docs/solver.md`, "Can attack goal (M6b)"; `docs/engine.md`, "Continuous effects,
Provides, restrictions, lockouts (M6b)"; [ADR 0005](docs/adr/0005-outs-are-ways-with-requirements.md)
(extended), [ADR 0006](docs/adr/0006-support-relative-to-offered-analyses.md). Tickets
01–07 (engine and DSL) go before the M6a review; 08–12 build on M6a's line rules and wait for
it (owner, 2026-12-05). Takes from M8 the cost and provision halves of continuous effects and
Special Energy; damage, HP, Weakness, prevention and prize kinds are declared from here and
applied in M8. [Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM6b)

Before its review, the two sets of line rules (In hand's and the pieces') become one model
([ADR 0008](docs/adr/0008-goal-parts-declare-pieces.md); `docs/solver.md`, "One model"; owner,
2026-12-08): In hand moves onto it, then the pieces' board rules, then the goals the pieces
still miss (before the first deck search, `and` with In hand, Energy attached; then several
board parts in one `and` as a list of wanted Pokémon, with In play counts above 1 and a
Stadium in play: `docs/solver.md`, "Several board parts in one `and`", owner, 2026-12-09),
then the speed-up work, then the review. The speed-up session was held on 2026-12-09
(`docs/solver.md`, "The speed-up session"): draws count the cards no line rule plays or reads
as one number, a thinning option on the analysis, harmless-play limits that err high, an
estimated time left and a Too big that says why, and profiling; a second round on what is
kept apart before the first deck search follows those.

## M6.1 — Style ☑
Settled in the UX grill (owner, 2026-12-15). The site looks generic: it gets its own look.
Rules go in `docs/ux-guidelines.md`, "Look", as they're decided. Accepted by the owner
(2026-12-17).
- ☑ A style tile at `/dev/style` (outside the nav, like `/dev/map`), light and dark side by
  side: palette, type, buttons, dropdowns, a panel, a goal card, a slice of the board. Tried
  and picked by eye with the owner before any page changes; it stays as the tokens' reference
- ☑ Colour: pink and cyan hues; cyan is you, pink the opponent (blue good, red bad). Accents
  are muted versions of them; the hierarchy (accent, tertiary, neutrals, status) is tried on
  the tile. Colour and shape only, never anything that looks like Porygon
- ☑ Hard or slanted corners on our own chrome: one cut pair of corners, or slants on a few
  elements, both tried on the tile. Real card images keep their own corners; highlight styles
  are tried there too
- ☑ One self-hosted display font (OFL) for headings, the wordmark and tabs; the system font
  for body text
  Picked on the tile (owner, 2026-12-16): Porygon's pastel cyan and pink, cyan accent, untinted
  grey neutrals (were cool; too blue on the site), seat hues for status, a cut pair of corners, a glow highlight, Chakra Petch, our own card
  back (the p on slate blue for you, rose slate for the opponent);
  the rules are in `docs/ux-guidelines.md`, "Look"
- ☑ Tokens in `:root`, then the header, footer, Replay and About moved onto them. The
  Analysis tab gets the look only, no layout change (M6c changes its results). Deck and Odds
  get the tokens through shared CSS, no page work (M6.4 removes them)

## M6.2 — Import & replay ☐
Grilled with the owner (2026-12-17); the spec is `docs/live-import.md` (Question screen, "The
intro"; Implementation, "No question whose answer changes nothing" and "Repeated triggers").
- ☑ The import says why it asks: an intro step before the first question (what the log leaves
  out, how many questions, that every option fits the game, that the count may go down, that
  Skip picks one of those options)
- ☐ No question whose answer changes nothing (#82, #218, #219): an effect's conditions and
  targets from its card file (card files for Risky Ruins and the fixtures' other triggers),
  and no question on the opponent's turn about a difference gone by the end of that turn
- ☑ Repeated triggers: one cause, Live logs a protecting trigger once per Benched Pokémon
  it protects; a run of one card's activations that change nothing becomes one Trigger
  action

## M6.3 — Notes & Replays ☐
Grilled with the owner (2026-12-17); the spec is `docs/replay-viewer.md`, "Getting in and
out", "The menu bar", "Report", "Hidden for now" and "Goals and notes".
- ☐ The note bar: a node's note read and written at the top of the board, unfolding over the
  opponent's area, saved as you type; any node of the record takes one; the log shows a Note
  button that jumps and unfolds; a goal's note set apart on its card
- ☐ Your Replays: every Replay saved in this browser (IndexedDB), listed on a crude home page
  with New, Open a file and Delete; an open Replay at `/replay/<id>`; names made from the
  decks; decks reused from your Replays; Replay files replace codes; Start over goes
- ☐ The menu bar over an open Replay: logo, name, File, View, Report, the nav under a ☰
- ☐ Report: one dialog for every report, sent to a free database (Pages Function + D1), with a
  download as the fallback
- ☐ Deck and Odds hidden: the nav is Replays and About (reachable by typed address until M6.4)
[Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM6.3)

## M6.5 — Share links ☐ (before M6.4)
Settled with the owner (2026-12-20); the spec is `docs/replay-viewer.md`, "Share links",
[ADR 0015](docs/adr/0015-share-links-on-the-server.md). Moved up from M12.
- ☐ Replay files of any older version open, through one migration step per version
- ☐ The server: a Pages Function and D1 database storing shared Replay files, with stop
  tokens, last-opened dates, rate limit and size caps; a script clears out links unopened
  for a long time
- ☐ File ▸ Share link…: the dialog (create, copy, open at this position, stop sharing,
  earlier links); Delete offers to stop a Replay's links
- ☐ Opening `/s/<id>`: an unedited Replay already here opens, otherwise a new copy is saved
- ☐ Link previews (the Replay's name) for Discord and others; About's privacy note
[Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM6.5)

## M6.4 — Replays home ☐
- ☐ Your Replays, the home page since M6.3, gets its real design; the Deck and Odds pages go
  away, and what they keep moves into a Replay (perhaps a page within it, since a Replay has your deck).
  Decided when the milestone starts, with an ADR and CLAUDE.md's mission and odds-page lines
  rewritten then. Old `/deck` and `/odds` links are removed, not redirected (no outside users
  yet)

## M6d — The forward search ☐
Spec: [`docs/forward-search.md`](docs/forward-search.md); [ADR 0017](docs/adr/0017-the-forward-search.md);
[ADR 0009](docs/adr/0009-solver-pillars.md) (the solver's pillars). Replaces the line rules and the map of
ways: a graph walked back from the goal says what can still matter, and a search plays it on the engine.

**Paused 2026-12-24** (owner): M9 goes first. The site runs the line rules until the switch.

In order: one description per card word, with its list and checks; long draw chains; the cards the test
lines and test decks need (a goal for total Energy with them); plays that only thin the deck; the
page names every part of a card that isn't supported and could matter this turn (owner, 2026-12-22). Then the
owner approves the switch, and the line rules and the map are removed. After it, Knock Outs during the turn
(#285); until then the solver counts on no Prize card taken during the turn (ADR 0017).
[Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM6d)

## M6c — The map of ways (stopped, replaced by M6d)
**Stopped 2026-12-21** ([ADR 0017](docs/adr/0017-the-forward-search.md)): its open tickets are closed at the
switch. The plan as it was:

Spec: `docs/solver.md`, "The map of ways"; [ADR 0009](docs/adr/0009-solver-pillars.md) (the
solver's pillars), [ADR 0010](docs/adr/0010-the-map-of-ways.md),
[ADR 0011](docs/adr/0011-the-odds-are-a-range.md) (owner grill, 2026-12-11),
[ADR 0012](docs/adr/0012-draw-groups-split-on-demand.md) (draw groups split on demand). Goes before the
rest of M6b and before M7: M6b's open tickets are mostly missed lines of the kind the map
removes. M8's engine work can go on beside it. Built beside the old solver, nothing pushed
until it has taken over.

In order: the by-kind count; the core with no draws, for the goal "X is Active"; draws and the
range, with a dev-only page; the owner's go-ahead on the trial's numbers; the other goals as
roots; free, costly and never for every play, with the thinning levels as a filter; the site
runs the map; the takeover check; the old line rules removed; the review.
[Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM6c)

## Work queue (tooling) ◐
The owner's batch workflow: tickets are GitHub issues, queued issues are built, several at once when their areas differ, by
`tools/queue/queue.mjs`, and owner calls are parked and answered in `/queue unblock`
(`tools/queue/README.md`). Dev tooling, not part of the site. [Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AQueue)

## M7 — Your play vs. best play ☐
- ☐ For each decision the player made in a turn: the odds after their play beside the best
  line found from before it ("You played Nest Ball first: 58%. Best line found: Ultra Ball
  first, 66%"), on request; the solver starts from any node, so a play no line rule proposes
  is valued from the node after it
- ☐ **[owner]** Review

## M8 — Full rules ☐
Prioritised by what analysis of real turns needs (the M6 unsupported lists show which).

**The engine parts card text needs come before the big card-writing run** (owner,
2026-12-10): a card file is written once, fully, so we never go back to cards skipped for a
missing rules layer when damage analysis comes. That means Knock Outs, prizes and promote
(with Knock Out history, "Knocked Out by damage from an attack", a re-attack after a promote),
non-flat damage, damage counters placed by effects and self-damage, the declared kinds
applied, and an attack's own damage rules (a second attack in one turn, "this attack does
nothing", ignoring Weakness and Resistance). Engine only: this-turn and setup analyses don't
read Knock Outs, so the solver doesn't change. Win and lose and the log-text audit can follow
later; no card file needs them. Design settled in the M8 grill (2026-12-10): `docs/engine.md`,
"Knock Outs, prizes and attacks (M8)".

Before the card run: the check ladder after every action, the damage order complete, Knock
Out queries and Prize-card modifiers, non-flat damage, an attack's own rules, damage counters
by effects, a second attack, damaged-by-an-attack triggers.
[Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM8)

Then the words the most played unsupported cards need (owner, 2026-12-23): a value or field on a word
there is before a new word, since each new word costs the solver. Batch 1 is the 43 most played in the
test lists; each word's ticket names the cards it completes. The next batches follow the same way.

Later:
- ☐ Win and lose beyond prizes and no Pokémon (deck-out, Sudden Death)
- ☐ **[owner + me]** Log-text audit of PTCG Live: per effect kind (and per card
  where Live has a one-off), the log lines it writes, in our own words in
  `docs/live-import.md`. Then the importer reads card effects by kind instead of learning
  each card from a real log; real logs stay as the tests that check it. Unblocked
  (2026-11-28): Live writes its log from generic match actions, one line template per
  kind, not per card (moved from M4, owner, 2026-11-29)
- ☐ Goal parts 5–6: Knock Out a chosen opponent's Pokémon (Can attack's pieces plus damage
  pieces, `docs/solver.md` "Can attack goal"); opponent's hand at most N cards
  at the end of your turn ("disrupt their hand": Iono, Unfair Stamp, Judge…)

## M9 — Adding plays, set-up boards and the recorder ☐
Grilled with the owner (2026-12-22/23); the spec is `docs/adding-plays.md`,
[ADR 0018](docs/adr/0018-adding-plays-to-a-record.md). Replaces the old M9 (cheats toolbox) and M12
(game recorder). Goes on beside M6d: it is mostly the site and the engine, not the solver.

### M9.1 — By hand and set-up boards ☐
By-hand tools at any position, goals on branches, and set-up boards from a decklist, from none, or from a
position in a game. A change by hand never counts as a play.
[Tickets](https://github.com/tylrpage/porylabs/issues?q=milestone%3AM9.1)

### M9.2 — Playing with the engine ☐
- ☐ Tap a card for its legal plays, from any node; choices, searches, named draws, flips, attacks (attacks and the end of
  the turn are built, with every question but a search's)
- ☑ A set-up board that starts on the opponent's turn, to play their attack before yours
- ☐ The set-up board's two dropdowns go once playing covers them (the opponent's attack, a Supporter)
- ☐ Edit, Add before and Delete in the log
- ☐ "Works in play" beside support, for every part of a card

### M9.3 — The recorder ☐
- ☐ Recording on a phone, from one perspective or both, with or without a decklist
- ☐ Unknown cards, the three answers to a search, the Not filled in list, naming a card later
- ☐ The card picker (its deck-based order waits for Limitless's answer, M10)
- ☐ Works with no signal, if that stays a small job
- ☐ **[owner]** Record a finals video, then a game in person

Beside M9.1 and M9.2: the cards the test decklists miss (108 on 2026-12-22), done before M9.3 ends.

## M10 — Opponent analysis ☐
- ☐ Assumed opponent list: built from the cards they showed plus the player's fills; an
  input to the analysis, never stored in the record (`docs/adr/0001-no-guesses-in-records.md`)
- ☐ Opponent combo odds ("Boss's Orders + 2 Energy next turn"), marked "based on an assumed
  list"
- ☐ Decklist drilling ([ADR 0016](docs/adr/0016-decklist-drilling-from-real-lists.md); owner,
  2026-12-21): a public page that shows some of a deck's cards and asks its archetype, or how
  many copies of a card it plays. A daily job writes the questions; the site serves them in
  batches. Designed in `docs/decklist-drilling.md`; the accuracy test behind it is done
  (`tools/deck-reading/`), and archetype, mulligan, count and tech questions, and deck facts with theirs, are
  written to a local drill sheet, and a full day's set to a file. The page's daily and endless are served from
  D1, linked from nowhere until Limitless answers; the daily job is next
- ☐ The same model in the replay view, for finished games: archetype labels on Replays, and
  copies left. Never a public lookup
- ☐ Ask Limitless about using results derived from their API, before that page is linked anywhere

## Card coverage (continuous, from M4) ☐
- ☐ Meta ranking: a build step ranks card names by play in `data/test-decklists.json`, ships
  only the order (no counts or shares); runs once a day (scheduled, with a fresh fetch of
  the test decklists). Also orders card options in the UI (guess options, card pickers).
  Planned for M11 (with the real-deck suite, which reads the same test decklists). When it
  lands, fold the existing orders into it (owner, 2026-11-29): the card-file skill's local
  ranking script (`.claude/skills/card-file/SKILL.md`, step 1), and the card orders the UI
  works out on its own today (check the import's guess and print options, card pickers,
  and ties in the prize question's order, `web/src/replay/prizeOrder.ts`)
- ☐ Cards in ranking order: vanilla and templates generated, the rest written as drafts with
  tests; owner reviews in batches
- ☐ Every card supported (2,176 in `cards.json` today; the 50 test lists use 176 names)
- ☐ Test board for card review (internal page, not in the site's nav): card text, effect and
  its tests on a board; draft cards' "Not yet reviewed". **[owner]** reviews drafts in
  batches there. Moved from the old Explore milestone (owner, 2026-11-30)
- ☐ Live differences recorded in `docs/live-differences.md` as they turn up
- ☐ The M3.5 importer's per-card table moves into the card files

## M11 — Real-deck regression suite (internal) ☐
The site never shows decklists: users import their own. Here, real tournament lists are only a
test set (their other use is M10, ADR 0016).
- ☐ CI runs the native solver over the test decklists: no crashes, results stable across
  changes, a performance budget per deck
- ☐ Report which cards in the test decklists are unsupported, to steer card coverage
- ☐ Refresh `cards.json` and the test set automatically when sets release (a scheduled
  GitHub Action opening a PR; moved from M1)
- ☐ Meta ranking build step (from "Card coverage"; owner, 2026-11-29), folding in the
  existing card orders listed there

## M12 — Game recorder & replays (moved)
The recorder is M9.3. Live log import was M3.5, "Odds from here" M6, share links M6.5.

## Later
- ☐ A "before / after rotation" toggle on the site (the data already supports it; from M1)
- ☐ Share links that carry custom groups and questions (the decklist link already works;
  from M2)
- ☐ A line on each import question saying why it's asked: what the log left out and what
  the answer changes, one sentence per kind of guess (from M6.2)

---

## Open questions
- Basic Energy spellings seen: PTCG Live `Basic {G} Energy SVE 1`, Limitless
  `Psychic Energy MEE`.
- Does pokemon-tcg-data add the next set (likely January)? If not, switch new sets to
  TCGdex.
