// The Analysis tab (docs/replay-viewer.md, "The Analysis tab" to "A result"): this node's
// goals, each a card with its run's state or result, and the goal builder.
import { useLayoutEffect, useRef, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import CardName from '../components/CardName.tsx'
import type { CardOption } from '../components/cardOptions.ts'
import type { NoWay } from '../game/types/NoWay'
import type { Out } from '../game/types/Out'
import type { Outs } from '../game/types/Outs'
import type { Thinning } from '../game/types/Thinning'
import { BOARD_FACTS } from '../game/replay.ts'
import type { Unstated } from '../game/types/Unstated'
import type { UnstatedFact } from '../game/types/UnstatedFact'
import { isUnsupported } from '../cards/support.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { wholePercent } from '../odds/format.ts'
import Dialog from './Dialog.tsx'
import { UnsupportedIcon } from './UnsupportedMark.tsx'
import GroupEditor from '../components/GroupEditor.tsx'
import { newGroup, type NamedGroup } from '../odds/groups.ts'
import {
  freshPart,
  namedGroups,
  partChoices,
  resolvePart,
  replayGroups,
  type ResolvedPart,
  horizonWords,
} from './goals.ts'
import { ForwardEnded, ForwardRunning, SolverSelect } from './ForwardGoal.tsx'
import { forwardCap, type SolverChoice } from './solverChoice.ts'
import GoalRows from './GoalRows.tsx'
import { NoteText } from './NoteBox.tsx'
import {
  BUILDER_THINNING,
  thinningOf,
  type GoalGoing,
  type GoalHorizon,
  type GoalPart,
  type InPlayWhere,
  type ReplayGoal,
  type ReplayGroup,
} from './replay.ts'
import { elapsed, timeLeft } from './timeLeft.ts'
import { useNow } from './useNow.ts'
import type { GoalRun, RunStatus } from './useGoalRuns.ts'
import type { Solver } from '../game/solver.ts'
import type { LineShown } from './lineTree.ts'
import type { Pointed, ObstacleView } from './obstacles.ts'
import LineTreeView, { type TreePicks } from './LineTreeView.tsx'
import { picksOdds } from './lineTree.ts'

/** What the goal cards' line trees need: their picks (kept by the page, so a phone's sheet
 *  reopens where it was), and the line on the board. */
export interface TreeLines {
  solver: Solver
  picks(goal: number): TreePicks
  pick(goal: number, key: string, value: number): void
  shown: LineShown | null
  onShow(line: LineShown): void
}

/** Dev only: which solver each goal is asked of (ForwardGoal.tsx). */
export interface SolverChoices {
  of(goal: number): SolverChoice
  onChange(goal: number, choice: SolverChoice): void
}

/** A goal's horizon and, for a setup goal at node 0, going first or second; from the
 *  builder, also its thinning level. */
export interface GoalWhen {
  horizon: GoalHorizon
  going?: GoalGoing
  thinning?: Thinning
}

/** At a setup node: whether the player went first or second, as the record says (null: it
 *  doesn't, and the builder asks per goal). */
export interface SetupPlace {
  going: GoalGoing | null
}

/** Where analysis stands at the node shown. */
export type AnalysisPlace =
  | {
      kind: 'turn'
      entries: DeckEntry[]
      /** At node 0 or an import's setup node; null in a turn. */
      setup: SetupPlace | null
      /** What the cards' texts ask that the record doesn't say. */
      unstated: Unstated[]
      /** What is in the way but doesn't stop it. */
      obstacles: ObstacleView[]
      /** On a set-up board with no decklist: your deck there. */
      typedDeck: { named: number; size: number } | null
      onFind(parts: ResolvedPart[][], groups: ReplayGroup[], when: GoalWhen): void
    }
  /** Not in a turn of yours, or it has ended. `theirBoard`: a set-up board on the opponent's turn, with no
   *  turn of yours after it yet. */
  | {
      kind: 'notYourTurn'
      jump: { label: string; go(): void } | null
      theirBoard: boolean
    }
  /** A set-up board with no Active Pokémon of yours yet. */
  | { kind: 'noActive' }
  /** The position can't be analysed: why, each with its place on the board. */
  | { kind: 'stopped'; obstacles: ObstacleView[] }
  /** An import still at its questions. */
  | { kind: 'importing' }

/** A goal at the node shown, with its words and its run (none until the node is reached
 *  with the goal runnable). */
export interface GoalView {
  goal: ReplayGoal
  words: string
  /** Whether this version can answer it (`isAvailable`); if not, it has no run. */
  available: boolean
  run: GoalRun | undefined
}

/** A goal elsewhere in the Replay, as a jump link. */
export interface OtherGoal {
  goal: ReplayGoal
  label: string
}

export default function Analysis({
  place,
  goals,
  others,
  supportDb,
  onCancel,
  onRerun,
  onEdit,
  onThinning,
  onDelete,
  onNote,
  onJump,
  onShowPlace,
  lines,
  solvers,
  scroll,
}: {
  place: AnalysisPlace
  /** This node's goals. */
  goals: GoalView[]
  /** The Replay's goals at other nodes. */
  others: OtherGoal[]
  /** The card data with support and review, once loaded. */
  supportDb: CardDb | null
  onCancel(id: number): void
  onRerun(id: number): void
  /** Find odds on an edited goal: replaces it in place and reruns. */
  onEdit(id: number, parts: ResolvedPart[][], groups: ReplayGroup[], when: GoalWhen): void
  /** Sets a goal's thinning level and reruns it. */
  onThinning(id: number, thinning: Thinning): void
  onDelete(id: number): void
  onNote(id: number, text: string | null): void
  onJump(node: ReplayGoal['node']): void
  /** Points at a place on the board. */
  onShowPlace(place: Pointed): void
  lines: TreeLines
  /** None on the live site: no choice shows. */
  solvers?: SolverChoices
  /** Where the tab was scrolled to, kept by the page (a phone's sheet reopens there). */
  scroll?: { top(): number; onScroll(top: number): void }
}) {
  const box = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (box.current && scroll) box.current.scrollTop = scroll.top()
    // Only when the tab opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
  const [adding, setAdding] = useState(false)
  const [editing, setEditing] = useState<number | null>(null)
  const [deleting, setDeleting] = useState<GoalView | null>(null)
  const moreGoals = others.length > 0 && (
    <section className="more-goals" aria-label="More goals in this Replay">
      <p className="muted small">
        {others.length} more {plural(others.length, 'goal', 'goals')} in this Replay
      </p>
      <ul>
        {others.map(({ goal, label }) => (
          <li key={goal.id}>
            <button type="button" className="link" onClick={() => onJump(goal.node)}>
              {label}
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
  const deleteGoal = (view: GoalView) =>
    view.goal.note ? setDeleting(view) : onDelete(view.goal.id)
  const confirmDelete = deleting && (
    <Dialog label="Delete goal" className="confirm" onClose={() => setDeleting(null)}>
      <h2>Delete this goal?</h2>
      <p>Its note goes with it.</p>
      <div className="paste-actions">
        <button type="button" onClick={() => setDeleting(null)}>
          Cancel
        </button>
        <button
          type="button"
          className="danger"
          onClick={() => {
            onDelete(deleting.goal.id)
            setDeleting(null)
          }}
        >
          Delete
        </button>
      </div>
    </Dialog>
  )
  if (place.kind === 'importing')
    return (
      <div className="analysis">
        <p>Calculate opens once the import is finished.</p>
      </div>
    )
  if (place.kind === 'noActive')
    return (
      <div className="analysis">
        <p>Place your Active Pokémon first: Calculate works from there.</p>
        {moreGoals}
      </div>
    )
  if (place.kind === 'stopped')
    return (
      <div className="analysis">
        <Obstacles label="Why Calculate is off" obstacles={place.obstacles} onShow={onShowPlace}>
          Calculate is off at this position:
        </Obstacles>
        {moreGoals}
      </div>
    )
  if (place.kind === 'notYourTurn')
    return (
      <div className="analysis">
        <p>
          Calculate works on your turns.
          {place.theirBoard &&
            ' Use Play for the opponent’s attack, or to end their turn, and ask on your turn after it.'}
        </p>
        {place.jump && (
          <button type="button" onClick={place.jump.go}>
            {place.jump.label}
          </button>
        )}
        {goals.map((view) => (
          <OffGoalCard
            key={view.goal.id}
            view={view}
            onDelete={() => deleteGoal(view)}
            onNote={(text) => onNote(view.goal.id, text)}
          />
        ))}
        {moreGoals}
        {confirmDelete}
      </div>
    )
  // A line of a goal's tree on the board takes no goal: one made now would be asked elsewhere.
  const onLine = lines.shown !== null
  const building = adding || goals.length === 0
  return (
    <div
      className="analysis"
      ref={box}
      onScroll={scroll && ((e) => scroll.onScroll(e.currentTarget.scrollTop))}
    >
      <p className="analysis-disclaimer muted small">
        Calculate is in beta: it doesn't find every line, and many cards aren't supported yet.
        Unsupported cards are marked <UnsupportedIcon />.
      </p>
      {place.typedDeck && (
        <p>
          Your deck has {place.typedDeck.size} {plural(place.typedDeck.size, 'card', 'cards')}:{' '}
          {place.typedDeck.named} named, the rest blank. The odds count none of the cards you put in
          your deck as prized.
        </p>
      )}
      {place.obstacles.length > 0 && (
        <Obstacles
          label="Check this position"
          obstacles={place.obstacles}
          onShow={onShowPlace}
          small
        >
          The odds may be off here:
        </Obstacles>
      )}
      <UnstatedNote unstated={place.unstated} supportDb={supportDb} />
      {goals.length === 0 && <p>Ask how likely you were to reach a goal from here, and how.</p>}
      {goals.map((view) => {
        const id = view.goal.id
        return (
          <GoalCard
            key={id}
            view={view}
            supportDb={supportDb}
            entries={place.entries}
            setup={place.setup}
            editing={editing === id}
            lines={lines}
            solvers={solvers}
            onCancel={() => onCancel(id)}
            onRerun={() => onRerun(id)}
            onEdit={() => setEditing(id)}
            onEdited={(parts, groups, when) => {
              setEditing(null)
              onEdit(id, parts, groups, when)
            }}
            onEditCancel={() => setEditing(null)}
            onThinning={(thinning) => onThinning(id, thinning)}
            onDelete={() => deleteGoal(view)}
            onNote={(text) => onNote(id, text)}
          />
        )
      })}
      {onLine ? null : building ? (
        <GoalBuilder
          entries={place.entries}
          setup={place.setup}
          onFind={(parts, groups, when) => {
            setAdding(false)
            place.onFind(parts, groups, when)
          }}
          onCancel={goals.length > 0 ? () => setAdding(false) : undefined}
        />
      ) : (
        <button type="button" onClick={() => setAdding(true)}>
          Add a goal
        </button>
      )}
      {moreGoals}
      {confirmDelete}
    </div>
  )
}

/** What is in the way of analysing the position, each with jumps to the cards or the place behind it. */
function Obstacles({
  label,
  obstacles,
  onShow,
  small = false,
  children,
}: {
  label: string
  obstacles: ObstacleView[]
  onShow(place: Pointed): void
  small?: boolean
  children: string
}) {
  return (
    <section className={small ? 'said-list small' : 'said-list'} aria-label={label}>
      <p>{children}</p>
      <ul>
        {obstacles.map(({ text, places }) => (
          <li key={text}>
            {text}{' '}
            {places.map(({ label, place }, i) => (
              <span key={place.cards[0] ?? 'place'}>
                {i > 0 && ' · '}
                <button type="button" className="link" onClick={() => onShow(place)}>
                  {label}
                </button>
              </span>
            ))}
          </li>
        ))}
      </ul>
    </section>
  )
}

const UNSTATED: Record<UnstatedFact, string> = {
  knockedOutLastTurn: ': asks if a Pokémon was Knocked Out last turn. The odds don’t use it.',
  whichKnockedOut: `: asks which Pokémon was Knocked Out last turn. The odds don’t use it. Pick the card under “${BOARD_FACTS.knockedOut}”.`,
  whichSupporterPlayed: `: asks which Supporter was played this turn. The odds don’t use it. Pick the card under “${BOARD_FACTS.supporterPlayed}”.`,
  attackUsedLastTurn:
    ': would still have an effect if used last turn. The odds take it as not used.',
}

/** What the cards' texts ask of this turn and earlier ones that the record doesn't say, and what the odds
 *  do about it: never a silent "no". */
function UnstatedNote({ unstated, supportDb }: { unstated: Unstated[]; supportDb: CardDb | null }) {
  if (unstated.length === 0 || !supportDb) return null
  return (
    <section className="said-list small" aria-label="Not known on this board">
      <p>This board doesn&apos;t say:</p>
      <ul>
        {unstated.map(({ card, part, fact }) => {
          const name = supportDb.cardOfPrint(card)?.name ?? supportDb.printLabel(card)
          return (
            <li key={`${card} ${part ?? ''} ${fact}`}>
              <strong>{part ? `${name}'s ${part}` : name}</strong>
              {UNSTATED[fact]}
            </li>
          )
        })}
      </ul>
    </section>
  )
}

/** The goal builder: the odds page's form of rows, each row a goal part, and the horizon. */
function GoalBuilder({
  entries,
  setup,
  initial,
  onFind,
  onCancel,
}: {
  entries: DeckEntry[]
  setup: SetupPlace | null
  /** The rows to reopen (Edit); a new goal starts with one row. */
  initial?: ReplayGoal
  onFind(parts: ResolvedPart[][], groups: ReplayGroup[], when: GoalWhen): void
  onCancel?: () => void
}) {
  // Next turn is shelved (owner, 2026-12-01): in a turn the builder offers no horizon, but a
  // stored Next turn goal keeps its horizon when edited. The setup's horizons stay.
  const [horizon, setHorizon] = useState<GoalHorizon>(
    initial?.horizon ?? (setup ? 'yourTurn1' : 'thisTurn'),
  )
  const [going, setGoing] = useState<GoalGoing>(initial?.going ?? 'first')
  // Going first or second is asked only where the record doesn't say.
  const asksGoing = setup !== null && setup.going === null
  // A new goal starts at No thinning; an edited one at its own level.
  const [thinning, setThinning] = useState<Thinning>(
    initial ? thinningOf(initial) : BUILDER_THINNING,
  )
  const when: GoalWhen = asksGoing ? { horizon, going, thinning } : { horizon, thinning }
  const [groups, setGroups] = useState<NamedGroup[]>(() =>
    namedGroups(entries, initial?.groups ?? []),
  )
  const choices = partChoices(entries, groups)
  const [rows, setRows] = useState<GoalPart[][]>(
    () => initial?.rows ?? [[freshPart('inHand', choices)]],
  )
  return (
    <form
      className="question goal-builder"
      aria-label={initial ? 'Edit goal' : 'New goal'}
      onSubmit={(e) => {
        e.preventDefault()
        onFind(
          rows.map((row) => row.map((p) => resolvePart(p, choices))),
          replayGroups(groups),
          when,
        )
      }}
    >
      <GoalRows entries={entries} choices={choices} rows={rows} onChange={setRows} />
      {groups.map((g, i) => (
        <GroupEditor
          key={g.key}
          entries={entries}
          group={g}
          onChange={(group) => setGroups(groups.map((old, j) => (j === i ? group : old)))}
          onRemove={() => setGroups(groups.filter((_, j) => j !== i))}
        />
      ))}
      <button type="button" onClick={() => setGroups([...groups, newGroup(groups)])}>
        New group
      </button>
      {setup && (
        <div className="condition">
          <select
            aria-label="By when"
            value={horizon}
            onChange={(e) => setHorizon(e.target.value as GoalHorizon)}
          >
            <option value="yourTurn1">By your turn 1</option>
            <option value="yourTurn2">By your turn 2</option>
          </select>
          {asksGoing && (
            <select
              aria-label="Going"
              value={going}
              onChange={(e) => setGoing(e.target.value as GoalGoing)}
            >
              <option value="first">Going first</option>
              <option value="second">Going second</option>
            </select>
          )}
        </div>
      )}
      <HorizonLine when={{ horizon, going: asksGoing ? going : (setup?.going ?? undefined) }} />
      <div className="condition">
        <ThinningSelect value={thinning} onChange={setThinning} />
      </div>
      <div className="goal-actions">
        {onCancel && (
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
        )}
        <button type="submit" className="primary">
          Find odds
        </button>
      </div>
    </form>
  )
}

/** The thinning option's dropdown (docs/solver.md, "The thinning option"), in the builder and
 *  on each goal card. */
function ThinningSelect({
  value,
  onChange,
}: {
  value: Thinning
  onChange(thinning: Thinning): void
}) {
  return (
    <select
      aria-label="Thinning"
      value={value}
      onChange={(e) => onChange(e.target.value as Thinning)}
    >
      <option value="all">All thinning</option>
      <option value="noSearches">No thinning searches</option>
      <option value="none">No thinning</option>
    </select>
  )
}

/** The small line under a horizon with an opponent's turn before its end: the passive
 *  opponent plays it. */
function HorizonLine({ when }: { when: GoalWhen }) {
  const { horizon, going } = when
  const theirTurnFirst =
    horizon === 'nextTurn' ||
    horizon === 'yourTurn2' ||
    (horizon === 'yourTurn1' && going === 'second')
  if (!theirTurnFirst) return null
  return <p className="muted small">If your opponent does nothing on their turn</p>
}

/** A goal running: the seconds so far, the estimated time left once it means something
 *  (`timeLeft.ts`), and Cancel. */
function Running({
  status,
  onCancel,
}: {
  status: Extract<RunStatus, { kind: 'running' }>
  onCancel(): void
}) {
  const now = useNow()
  const left = timeLeft(status.since, status.share, now)
  return (
    <p className="goal-status">
      Finding odds… <span className="muted">{elapsed(now - status.since)}</span>{' '}
      {left && <span className="muted time-left">· {left}</span>}{' '}
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
    </p>
  )
}

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many)

const PLACE_WORDS: Record<InPlayWhere, string> = {
  inPlay: 'into play',
  active: 'into the Active Spot',
  bench: 'onto the Bench',
}

/** A piece of the goal, as a 0% answer's line names it ("2 more Energy onto Mega Lucario ex",
 *  "Solrock into your hand", "2 more Dreepy into play", "3 Basic Pokémon onto the Bench").
 *  An In play or In hand piece is worded as the goal words its part (`parts`, flattened in the
 *  goal's order): a group by its name, the place where the part wants it. */
function pieceWords({ name, part, piece }: NoWay, parts: ResolvedPart[]): string {
  const goalPart = parts[part]
  const count = (n: number) => (n === 1 ? '' : `${n} `)
  switch (piece.piece) {
    case 'inPlay': {
      const of = goalPart?.part === 'inPlay' ? goalPart : undefined
      const where = PLACE_WORDS[of?.where ?? 'inPlay']
      const number = piece.more ? `${piece.count} more ` : count(piece.count)
      return `${number}${of ? optionName(of.option, name) : name} ${where}`
    }
    case 'active':
      return `${name} into the Active Spot`
    case 'energy':
      return `${piece.units} more Energy onto ${name}`
    case 'inHand': {
      const of = goalPart?.part === 'inHand' ? goalPart : undefined
      return `${count(piece.count)}${of ? optionName(of.option, name) : name} into your hand`
    }
  }
}

/** A goal part's card or group: a group by its name, one card as the solver names it. */
const optionName = (option: CardOption, name: string) =>
  option.key.startsWith('card:') ? name : option.label

/** Why a 0% answer has no way left: the piece with no way ("No way to get 2 more Energy onto
 *  Mega Lucario ex this turn"), or the pieces that compete, each with a way alone ("No way to
 *  get all of these this turn: 1 more Energy onto Mega Lucario ex, 1 more Energy onto Riolu.").
 *  None for a 0% with a way left. `parts` are the goal's, as the run's goal was made. */
function NoWayLine({ noWay, parts }: { noWay?: NoWay[]; parts: ResolvedPart[][] }) {
  if (!noWay?.length) return null
  const flat = parts.flat()
  const words = (p: NoWay) => pieceWords(p, flat)
  if (noWay.length === 1)
    return <p className="goal-no-way">{`No way to get ${words(noWay[0])} this turn`}</p>
  return (
    <p className="goal-no-way">
      {`No way to get all of these this turn: ${noWay.map(words).join(', ')}.`}
    </p>
  )
}

function GoalCard({
  view,
  supportDb,
  entries,
  setup,
  editing,
  lines,
  solvers,
  onCancel,
  onRerun,
  onEdit,
  onEdited,
  onEditCancel,
  onThinning,
  onDelete,
  onNote,
}: {
  view: GoalView
  supportDb: CardDb | null
  entries: DeckEntry[]
  setup: SetupPlace | null
  editing: boolean
  lines: TreeLines
  solvers?: SolverChoices
  onCancel(): void
  onRerun(): void
  onEdit(): void
  onEdited(parts: ResolvedPart[][], groups: ReplayGroup[], when: GoalWhen): void
  onEditCancel(): void
  onThinning(thinning: Thinning): void
  onDelete(): void
  onNote(text: string | null): void
}) {
  const { goal, words, run, available } = view
  const when: GoalWhen = { horizon: goal.horizon, going: goal.going ?? setup?.going ?? undefined }
  const status = run?.status ?? { kind: 'waiting' as const }
  const choice = solvers?.of(goal.id)
  const forward = choice && forwardCap(choice, goal.horizon)
  if (editing)
    return (
      <article className="goal-card cut" aria-label={words}>
        <GoalBuilder
          entries={entries}
          setup={setup}
          initial={goal}
          onFind={onEdited}
          onCancel={onEditCancel}
        />
      </article>
    )
  return (
    <article className="goal-card cut" aria-label={words}>
      <p className="goal-words">{words}</p>
      <p className="muted small">{horizonWords(when)}</p>
      <HorizonLine when={when} />
      {import.meta.env.DEV && choice && (
        <SolverSelect
          choice={choice}
          horizon={goal.horizon}
          onChange={(c) => solvers?.onChange(goal.id, c)}
        />
      )}
      {available && !forward && (
        <div className="condition">
          <ThinningSelect value={thinningOf(goal)} onChange={onThinning} />
        </div>
      )}
      {(!available || status.kind === 'notAnsweredYet') && (
        <p className="goal-status muted">Not available yet</p>
      )}
      {available && status.kind === 'waiting' && <p className="goal-status muted">Waiting</p>}
      {status.kind === 'tooBig' && (
        <p className="goal-status">
          <span className="muted">Too big for now</span>
        </p>
      )}
      {status.kind === 'running' &&
        (import.meta.env.DEV && forward ? (
          <ForwardRunning status={status} cap={forward} onCancel={onCancel} />
        ) : (
          <Running status={status} onCancel={onCancel} />
        ))}
      {import.meta.env.DEV && status.kind === 'forward' && (
        <ForwardEnded status={status} onRerun={onRerun} />
      )}
      {status.kind === 'cancelled' && (
        <p className="goal-status">
          <span className="muted">Cancelled</span>{' '}
          <button type="button" onClick={onRerun}>
            Find odds
          </button>
        </p>
      )}
      {status.kind === 'failed' && (
        <>
          <p className="goal-status problem error">Couldn&apos;t find the odds: {status.message}</p>
        </>
      )}
      {status.kind === 'done' && status.answer.kind === 'alreadyTrue' && (
        <p className="goal-status">Already true here</p>
      )}
      {status.kind === 'done' && status.answer.kind === 'odds' && run && (
        <>
          <p className="goal-odds-label muted small">Best line porylabs found</p>
          <p className="goal-odds">{wholePercent(status.answer.odds)}</p>
          {'tree' in status.answer && (
            <p className="goal-picked small">
              {`With your choices: ${wholePercent(picksOdds(status.answer.tree.root, lines.picks(goal.id)))}`}
            </p>
          )}
          <ThinningLine thinning={thinningOf(goal)} />
          {status.answer.odds === 0 && <NoWayLine noWay={status.answer.noWay} parts={run.parts} />}
          <SkippedLine count={status.answer.skipped?.length ?? 0} />
          <OutsLine outs={status.answer.outs} cards={run.cards} />
          <NotConsideredLine prints={status.answer.notConsidered} cards={run.cards} />
          <SupportLines cards={run.cards} supportDb={supportDb} />
          {run.unnamedPrizes > 0 && (
            <p className="muted small">
              Includes {run.unnamedPrizes} {plural(run.unnamedPrizes, 'prize', 'prizes')} the log
              doesn&apos;t name: the odds count them as in your deck.
            </p>
          )}
          {/* A run answered with the number alone (a test's stand-in) has no tree. */}
          {'tree' in status.answer && (
            <LineTreeView
              goal={goal.id}
              tree={status.answer.tree}
              solver={lines.solver}
              picks={lines.picks(goal.id)}
              onPick={(key, value) => lines.pick(goal.id, key, value)}
              shownRow={lines.shown?.goal === goal.id ? lines.shown.row : null}
              onShow={lines.onShow}
            />
          )}
        </>
      )}
      <div className="goal-actions">
        <button type="button" onClick={onEdit}>
          Edit
        </button>
        <button type="button" onClick={onDelete}>
          Delete
        </button>
      </div>
      <GoalNote goal={goal} onNote={onNote} />
    </article>
  )
}

/** A goal's note: its own section, set apart from the result and the line tree. */
function GoalNote({ goal, onNote }: { goal: ReplayGoal; onNote(text: string | null): void }) {
  return (
    <fieldset className="goal-note">
      <legend className="goal-note-label muted small">Note</legend>
      <NoteText initial={goal.note ?? ''} onChange={onNote} rows={4} />
    </fieldset>
  )
}

/** A goal saved where none is asked any more, such as after your turn ended: kept, with why it has
 *  no odds. */
function OffGoalCard({
  view: { goal, words },
  onDelete,
  onNote,
}: {
  view: GoalView
  onDelete(): void
  onNote(text: string | null): void
}) {
  return (
    <article className="goal-card cut" aria-label={words}>
      <p className="goal-words">{words}</p>
      <p className="muted small">{horizonWords({ horizon: goal.horizon, going: goal.going })}</p>
      <p className="goal-status muted">No odds: Calculate works on your turns, until they end.</p>
      <div className="goal-actions">
        <button type="button" onClick={onDelete}>
          Delete
        </button>
      </div>
      <GoalNote goal={goal} onNote={onNote} />
    </article>
  )
}

/**
 * "Outs (4, 1 unsupported)", opened: "Riolu (unsupported), Ultra Ball, Basic Fighting Energy,
 * Lunar Cycle (Lunatone)". The goal's outs, worked out by the solver from the card files
 * (docs/solver.md, "Outs"), in the deck, in the hand and in play, in one list (owner,
 * 2026-12-04), each card named once, so the player can spot a missing or unsupported one. An
 * Ability in play is named with its Pokémon.
 */
function OutsLine({ outs, cards }: { outs: Outs | undefined; cards: Card[] }) {
  // An answer from a test's stand-in may come without outs.
  if (!outs) return null
  const shown: { card: Card; out: Out }[] = []
  for (const out of outs.outs) {
    const card = cards.find((c) => c.prints.includes(out.print))
    const same = (s: { card: Card; out: Out }) =>
      s.card.id === card?.id && (s.out.ability ?? null) === (out.ability ?? null)
    if (card && !shown.some(same)) shown.push({ card, out })
  }
  if (shown.length === 0) return <p className="muted small">Outs: none</p>
  const unsupported = shown.filter((s) => !s.out.supported).length
  return (
    <details className="goal-more small">
      <summary>
        Outs ({shown.length}
        {unsupported > 0 && `, ${unsupported} unsupported`})
      </summary>
      <p>
        {shown.map(({ card, out }, i) => (
          <span key={`${card.id}-${out.ability ?? ''}`}>
            {i > 0 && ', '}
            {out.ability ? (
              <>
                {out.ability} (<CardName card={card} />)
              </>
            ) : (
              <CardName card={card} />
            )}
            {!out.supported && ' (unsupported)'}
          </span>
        ))}
      </p>
    </details>
  )
}

/** The quiet note under the odds when lines were skipped (ADR 0007): no details on the page,
 *  they go in a report. */
function SkippedLine({ count }: { count: number }) {
  if (count === 0) return null
  return (
    <p className="muted small">
      {count} {plural(count, "line couldn't", "lines couldn't")} be checked: the odds may be low
    </p>
  )
}

/** The quiet note under the odds when thinning wasn't fully checked (docs/solver.md, "The
 *  thinning option"), so a lower number is never silent; none at "All thinning". */
function ThinningLine({ thinning }: { thinning: Thinning }) {
  if (thinning === 'all') return null
  return (
    <p className="muted small thinning-note">
      {thinning === 'noSearches' ? 'No thinning searches' : 'No thinning'}
    </p>
  )
}

/** "Not considered: …": cards with a card file whose effect no line rule classifies, which the
 *  solver never plays (docs/solver.md, "Outs"). */
function NotConsideredLine({ prints, cards }: { prints: string[] | undefined; cards: Card[] }) {
  const shown = (prints ?? []).flatMap((print) => {
    const card = cards.find((c) => c.prints.includes(print))
    return card ? [card] : []
  })
  if (shown.length === 0) return null
  return (
    <details className="goal-more small">
      <summary>Not considered ({shown.length})</summary>
      <p>
        Cards porylabs never plays here:{' '}
        {shown.map((card, i) => (
          <span key={card.id}>
            {i > 0 && ', '}
            <CardName card={card} />
          </span>
        ))}
      </p>
    </details>
  )
}

/** "Unsupported cards (treated as blank): …" and "3 cards aren't reviewed yet". */
function SupportLines({ cards, supportDb }: { cards: Card[]; supportDb: CardDb | null }) {
  if (!supportDb) return null
  const unsupported = cards.filter((c) => isUnsupported(supportDb, c.id))
  const drafts = cards.filter((c) => {
    const support = supportDb.support(c)
    return support !== undefined && 'review' in support && support.review === 'draft'
  }).length
  if (unsupported.length === 0 && drafts === 0) return null
  const summary = [
    unsupported.length > 0 &&
      `${unsupported.length} unsupported ${plural(unsupported.length, 'card', 'cards')}`,
    drafts > 0 && `${drafts} not reviewed yet`,
  ]
    .filter(Boolean)
    .join(' · ')
  return (
    <details className="goal-more small">
      <summary>Card support: {summary}</summary>
      {unsupported.length > 0 && (
        <p>Unsupported cards (treated as blank): {unsupported.map((c) => c.name).join(', ')}</p>
      )}
      {drafts > 0 && (
        <p>
          {drafts} {plural(drafts, "card isn't", "cards aren't")} reviewed yet
        </p>
      )}
    </details>
  )
}
