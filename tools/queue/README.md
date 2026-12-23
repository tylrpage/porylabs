# The work queue

Batch the owner's time: in a work block the owner grills, writes tickets as GitHub issues,
queues them and answers what's waiting; then steps away while the queue builds the queued
issues, several at once when they edit different areas, each in a fresh headless Claude session. A session that hits a call
only the owner can make parks the issue with a question and the queue moves on.

Generic: nothing here is porylabs-specific. A repo uses it with a `queue.config.json` at its
root and a project instructions file (porylabs: `docs/queue-instructions.md`).

## States (labels)

| Label | Meaning | Set by |
|---|---|---|
| `queued` | Ready: build it when its blockers are met | owner |
| `in-progress` | A session is on it | queue |
| `built` | Built and committed on the branch; `Fixes #N` closes it when the owner pushes | queue |
| `confirm-default` | Built, but with small calls taken by default: the owner confirms | queue |
| `needs-owner` | Parked with a question, or failed | queue |
| `idea` | An idea, not a ticket yet: never run, even if queued | owner (`/queue idea`, or the GitHub app) |
| `sonnet` (model labels) | Run this issue on that model instead of the one the queue picks | owner |

**Model:** before each issue the runner asks a cheap model (`modelChoice.classifier`, Sonnet)
to pick one of `modelChoice.models` from the ticket and `modelChoice.rules`: one `claude -p`
call from the temp folder, a few seconds. A model label overrides it; if the call fails or
answers off-list, the config's `model`. The run prints the pick and why.

**Blockers:** a line `**Blocked by:** #12, #14` in the issue body. A blocker is met when its
issue is closed or `built`. Issues start in number order among those whose blockers are met and whose
areas are free (Lanes, below).

**Trust:** the repo is public. The queue only runs issues opened by an owner or the posting
account, and passes only their comments to the session. Sessions start without the bot's token in
their environment. On a personal repo the bot is a write collaborator, so its token could
push: protect the branch with a ruleset (restrict updates and force pushes, bypass for the
Repository admin role) so only the owner can push.

## Commands

**Identity** (`identity` in `queue.config.json`):
- `"owner"` (porylabs today, while its bot account is under GitHub review): GitHub calls use
  the owner's own `gh` login.
- `"bot"`: calls use a separate account's token from the env var `botTokenEnv` names
  (`QUEUE_GH_TOKEN`), never the owner's own login.

Either way **every comment the queue posts starts with the `marker` line** ("🤖 Claude (work
queue): automated post, not written by the owner."), and every issue it creates ends with a
footer saying so; sessions see marked comments labeled as automated. Label changes can't carry
a marker: under the owner identity they show as the owner's in the issue's timeline.

```sh
node tools/queue/queue.mjs setup          # create the labels and a worktree per lane (safe to run again)
node tools/queue/queue.mjs status         # what needs you, queued, built, unpushed
node tools/queue/queue.mjs run            # work the queue until nothing is runnable
node tools/queue/queue.mjs run --max 1    # just the next issue
node tools/queue/queue.mjs run --lanes 1  # one at a time
node tools/queue/queue.mjs run --dry-run  # each ticket's areas, what each lane would take, the first prompt
node tools/queue/queue.mjs requeue 42     # needs-owner -> queued (after answering)
node tools/queue/queue.mjs create --title "M7 01: ..." --milestone M7 --file body.md
node tools/queue/queue.mjs edit 42 --file body.md [--title T] [--milestone M]   # rewrite the body (idea -> ticket)
node tools/queue/queue.mjs close 42 [--not-planned]   # an idea only: tickets cover it, or it's dropped
node tools/queue/queue.mjs view 42            # the issue and its trusted comments
node tools/queue/queue.mjs tick 42 [--except text]   # tick acceptance boxes (all, or all but some)
node tools/queue/queue.mjs comment 42 note.md
node tools/queue/queue.mjs label 42 --add queued --remove needs-owner
```

To stop after the current issues: create `.queue/STOP`. Each session's output is logged in
`.queue/logs/`, and every run is appended to `.queue/history.jsonl` (both git-ignored).

## A run

1. Refuses to start if another run is going (`.queue/run.lock` holds its process id; a lock
   left by a killed run is ignored), off the configured branch, or with uncommitted changes.
2. Gives each free lane the first runnable issue it can take (Lanes, below), labels it `in-progress`, and starts
   `claude -p --permission-mode auto` with `ticket-rules.md`, `queue-session-rules.md`, the project instructions, the
   issue and its trusted comments.
3. The session builds and commits (`Fixes #N`), never pushes, never touches GitHub, and
   writes a result file: `built`, `parked` with a question, or `failed`.
4. The queue posts the result as a marked comment, ticks the issue's checkboxes when built, and
   sets the labels. If the session left uncommitted changes its lane stops, so the next
   issue never starts on a dirty tree; the other lanes go on.

Sessions never touch the main folder: they build in the queue worktree (below), so the owner
keeps working on `main` meanwhile. Avoiding the same area as a running ticket (the solver
above all) is a norm, not something enforced. `queue.mjs running` tells status and stop
whether a run is going.

## Lanes

A run builds up to `lanes` tickets at once (`queue.config.json`), each in its own worktree on
its own branch: `../porytools-queue` on `queue`, `../porytools-queue-2` on `queue-2`, and so on.

- **Which run together:** a cheap model (the model classifier) reads each ticket and names the
  `areas` it will change. Two tickets run together only when they share none. When the areas
  can't be told the ticket runs alone. The run prints them, and `run --dry-run` shows them all.
- **A ticket can say its areas itself:** a line `**Areas:** words` in the body (names from the
  config, separated by commas). Then no model is asked. `create` and `edit` refuse a name that isn't there.
- **Shared areas** (`sharedAreas` in the config: the area, and how many tickets at once): for work
  that mostly adds new files and list entries. Only tickets that change nothing else share it: one
  that changes another area too has it to itself, since it may rework what the others build on.
- **Order:** a ticket that has to wait holds its areas, so a later one never overtakes it there.
- **Unlanded work** (built but not landed, or parked with commits) stays on its lane's branch.
  Its areas are closed to the other lanes, and that ticket, or one it blocks, runs only in that
  lane. `.queue/held.json` keeps this between runs.
- **Checks when landing:** landings go one at a time. When `main` moved while the ticket was
  being built, `landCheck` runs on the rebased branch first. If it fails, the ticket is "built,
  not landed", and nothing on that branch lands until the checks pass. They are type checks and
  lint, not the tests: CI before the push is still the net for those.
- **Conflicts when landing** (owner, 2026-12-23: the ones that are safe don't wait for the owner). When
  the rebase onto `main` conflicts:
  1. A script resolves it when nothing needs judgement: where both sides only added lines, all are
     kept (`main`'s first); generated files (`conflict.generated`) take `main`'s version.
  2. A session resolves the files left, or all of them when the script's result fails the checks
     (`conflict-rules.md`, and the project's `conflict.instructions`; at most `conflict.minutes`).
  3. After either, `conflict.regenerate` makes the generated files again, then `landCheck` and
     `conflict.check` (porylabs: the solver's library tests, about 5 minutes) must pass.

  If the session gives up or the checks fail, the branch goes back as it was and the ticket is
  "built, not landed", for the owner. The ticket's comment says how a conflict was resolved. Other
  lanes wait to land meanwhile.
- **Cargo:** the first lane shares the main folder's `solver/target`; every other lane has its
  own (about 6 GB fresh, more over time), because two folders building into one overwrite each
  other's outputs.

## The queue worktree

The first lane's session builds in `../porytools-queue` on branch `queue` (`worktree` in
`queue.config.json`), so the main folder can be dirty or on another branch. `queue.mjs setup` creates it (and does nothing if it's there): the git
worktree, `npm install`, `npm run wasm`, with cargo pointed at the main folder's
`solver/target` (`CARGO_TARGET_DIR`) so dependency builds are shared and two cargo runs wait
on the build lock. Cold setup took **1.2 min** on the owner's PC (cargo deps already cached
by the main folder's target); a lane with its own target about **2 min** (two took 4.2). The session's result file lives in the worktree's `.queue/`;
the run lock, logs and history stay in the main folder's.

**Landing.** Before each ticket the runner rebases `queue` onto `main`, so tickets build on
the owner's manual commits. After each built ticket it rebases again and fast-forwards `main`
(no merge commit) when the main folder is on `main`. When it can't, the ticket's comment says
"built, not landed" and why: a rebase conflict nothing could resolve (Lanes, above; worktree clean at its previous tip),
the main folder on another branch, its uncommitted edits overlapping the incoming files
(git refuses; nothing is lost), or failed checks. That lane then keeps going **stacked**: its next
ticket builds on top, and landing is tried again after it. `status` lists "Built, not landed" commits
(by their `Fixes #N` line); `queue.mjs land` retries, rebasing the stack onto `main` and
fast-forwarding, and stops at a conflict for the owner to fix in the worktree
(`git rebase --continue`, then `land`). `land` runs no checks: run them yourself if it was the
checks that failed. Nothing is pushed.

Tests (throwaway repos): `node --test tools/queue/worktree.test.mjs tools/queue/land.test.mjs tools/queue/run.test.mjs`
(the last one runs the whole runner with stand-ins for `gh` and `claude`);
unit: `node --test tools/queue/lanes.test.mjs tools/queue/tick.test.mjs tools/queue/model.test.mjs tools/queue/ticket-check.test.mjs`.

Solver tickets: `create` (and `edit` on a ticket that has the line) run `ticket-check.mjs` (a `**General rule:**` line, no card
named outside the seams; `--special-case` with the owner's OK). A solver ticket is one with a
`- solver: ...` seam or that line; one with neither isn't checked. Drafts get the fresh pillar
review in `pillar-review.md` before the owner sees them, and a queued session runs the same
review on what it built before it reports (`docs/queue-instructions.md`; owner, 2026-12-21).

## Rules files

- `ticket-rules.md`: how any session, interactive or queued, works a ticket (tickets only
  through `queue.mjs`, the `Fixes #N` condition, ticking boxes). The `ticket` skill
  (`.claude/skills/ticket/`) points interactive sessions at it.
- `queue-session-rules.md`: only for the headless sessions the runner starts (unattended,
  parking, the result file). Both are put in a queued session's prompt.

The `queue` and `ticket` skills live in `.claude/skills/` only so Claude Code finds them; they
belong to this system and should be bundled if it is ever packaged as a plugin.

## From a Claude session

`/queue status`, `/queue run [N]` (opens the runner in its own PowerShell window, so it keeps
going after Claude closes), `/queue stop`, `/queue queue <issues>`, `/queue log`
(`.claude/skills/queue/`). Or any command directly with `!`: `! node tools/queue/queue.mjs status`.

## Unblocking

In a work block, `/queue unblock` walks through `needs-owner` and `confirm-default` issues: the
owner answers in chat; the session posts a short, marked decision note and requeues. The
owner can also just comment on the issue and run `requeue`: the next session reads the
comment.

How the unblock session works with the owner:
- Every issue in one shape (the template is in the `queue` skill's Unblock step 2): its
  link, its title, two or three lines on what the ticket does and why it exists, then the
  defaults as a numbered list, each with its recommendation and why right under it, using
  real cards where they apply.
- Before recommending "confirm", check the default against the pillars (ADR 0009): does it
  narrow a rule by a card's zone, route, name or kind, leave a case dead, or call a gap a
  "known limit"? Then recommend changing it, name the pillar, and propose the general rule.
- That check is not a filter run on the default as the session framed it (owner,
  2026-12-12: "confirm" was recommended too often and withdrawn at the owner's first
  question). For every default about a solver rule, before writing a recommendation:
  1. Write the most general rule that would make the default unnecessary: no list of zones,
     kinds or cases, no fixed pick, no "for now". Don't take the comment's "alternative" as
     the only other option; it is usually a second narrow one.
  2. Read the code the default changed, far enough to say what the default does today and
     what the general rule would cost.
  3. Recommend the general rule, as a change with its follow-up ticket. Recommend "confirm"
     only when the default is that general rule already, or isn't a solver rule (a test
     seam, a name, a layout). When the general rule is too big for a follow-up, say so and
     recommend an idea to grill, and say plainly that the default is a stopgap.
  A longer list is not the general rule: "also check cards in play" still names zones.
- An example states the goal with its parts, then the board and hand, then what the line
  does ("Goal: Riolu in play and Mega Lucario ex in play. One Riolu in play, ..."). Without
  the goal the owner can't judge whether a play helps.
- A follow-up (an overturned default, a fix, a new rule) becomes a new issue for the queue,
  written with the owner's OK, and the session goes on to the next waiting issue. Build it in
  the unblock session only when the owner says so: they would rather keep unblocking while
  the queue gets to it.
- When the owner asks for a change to how the queue or the unblock session works, write it
  here (and in the `queue` skill when its steps change), not to memory.
- Show every default the built comment lists, word for word; don't filter or paraphrase
  them. (Leaving out settled points is the queue session's job: `queue-session-rules.md`.)
- Confirm only what the owner explicitly confirmed. When they answer some defaults (overturn
  3 and 6, say), ask about the rest before posting "other defaults confirmed" or removing
  `confirm-default`.
