// The replay viewer: load a game record and step through it on a picture of the table, with
// the log beside or behind it and a timeline. Design: docs/replay-viewer.md. Loaded lazily
// (App.tsx), so only this page downloads the WASM solver.
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react'
import { useNavigate, useParams, useSearchParams } from 'react-router'
import { usePlainPage } from '../components/plainPage.ts'
import { loadCardDbWithSupport, SUPPORT_DATA_VERSION, type CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'
import { analysisCards, analysisRunner } from '../game/analysis.ts'
import {
  bothPlayers,
  findPokemon,
  focusOf,
  isNewGameFromYourDecklist,
  isSetUpBoard,
  lastAdded,
  lineThrough,
  parentOf,
  passiveOpponent,
  playerName,
  turnLabel,
  type BoardFact,
  type Focus,
} from '../game/replay.ts'
import { parseDecklist } from '../deck/parse.ts'
import {
  importRunner,
  type GameRecord,
  type Knowledge,
  type RecordError,
  type Solver,
  type State,
} from '../game/solver.ts'
import type { Answer } from '../game/types/Answer'
import type { ConditionKind } from '../game/types/ConditionKind'
import type { Change } from '../game/types/Change'
import type { ChoiceKey } from '../game/types/ChoiceKey'
import type { Pick } from '../game/types/Pick'
import type { Pokemon } from '../game/types/Pokemon'
import type { Thinning } from '../game/types/Thinning'
import type { BoardFacts } from '../game/types/BoardFacts'
import type { Placed } from '../game/types/Placed'
import type { PlayedPrints } from '../game/types/PlayedPrints'
import type { Viewer as Seen } from '../game/types/Viewer'
import { analysisEntries, analysisFrom, goalRunSpec } from '../replay/goalJob.ts'
import { forwardCap, SITE_SOLVER, type SolverChoice } from '../replay/solverChoice.ts'
import Analysis, {
  type AnalysisPlace,
  type GoalView,
  type GoalWhen,
  type OtherGoal,
  type SetupPlace,
  type TreeLines,
} from '../replay/Analysis.tsx'
import { obstacleView, type Pointed } from '../replay/obstacles.ts'
import type { LineShown } from '../replay/lineTree.ts'
import type { TreePicks } from '../replay/LineTreeView.tsx'
import { useGoalRuns, type RunSpec } from '../replay/useGoalRuns.ts'
import Board from '../replay/Board.tsx'
import { amountText, type ByHandTool } from '../replay/byHand.ts'
import {
  cardsOn,
  heldIds,
  pickList,
  tapped,
  tapText,
  type Held,
  type Place,
} from '../replay/moving.ts'
import type { Loc } from '../game/types/Loc'
import type { Taken } from '../game/types/Taken'
import { isTyped, spotAt, spotName, typedDeck, type Spot } from '../replay/setUp.ts'
import { BoardFactsRow, WhichCardDialog } from '../replay/BoardFacts.tsx'
import SetUpDialog from '../replay/SetUpDialog.tsx'
import TypedDeckDialog from '../replay/TypedDeckDialog.tsx'
import PlayPanel, { PlayBar, PlayTag } from '../replay/PlayPanel.tsx'
import { usePlaying } from '../replay/usePlaying.ts'
import ByHandPanel, { ByHandBar, ByHandTag } from '../replay/ByHandPanel.tsx'
import CardFace from '../replay/CardFace.tsx'
import {
  useViewer,
  ViewerContext,
  type BoardPick,
  type Naming,
  type Shown,
  type Side,
  type Viewer as ViewerValue,
} from '../replay/context.ts'
import Dialog from '../replay/Dialog.tsx'
import Icon from '../replay/Icons.tsx'
import ImportStart from '../replay/ImportStart.tsx'
import MenuBar, { type ReplayMenus } from '../replay/MenuBar.tsx'
import type { ReportImport } from '../replay/report.ts'
import ReportDialog from '../replay/ReportDialog.tsx'
import SaveProblem from '../replay/SaveProblem.tsx'
import { useOpenNew } from '../replay/useOpenNew.ts'
import { mainsPictures, sessionMains, sessionName } from '../replay/replayName.ts'
import { fetchShare, linkNode, sessionFingerprint, unedited } from '../replay/openShare.ts'
import { deleteFailed, stopMadeLinks } from '../replay/share.ts'
import Log from '../replay/Log.tsx'
import { NoteBar } from '../replay/NoteBox.tsx'
import PrizePanel from '../replay/PrizePanel.tsx'
import {
  ImportIntro,
  OptionsPanel,
  PrintsPanel,
  QuestionBanner,
  type Asking,
  type BannerStep,
} from '../replay/Question.tsx'
import { sortPrizeOptions } from '../replay/prizeOrder.ts'
import ScrubButton from '../replay/ScrubButton.tsx'
import { anonymizer, withoutLiveIds, type Session } from '../replay/session.ts'
import {
  deleteReplay,
  getReplay,
  listReplays,
  newSavedReplay,
  saveNewReplay,
  saveReplay,
  unsavedReplay,
  type ImportProgress,
  type SaveResult,
  type SavedReplay,
} from '../replay/replays.ts'
import YourReplays from '../replay/YourReplays.tsx'
import RemoveButton from '../replay/RemoveButton.tsx'
import GoesQuestion from '../replay/GoesQuestion.tsx'
import { alikeGroups, nameChoices } from '../replay/naming.ts'
import { branchOf, goesAfter, withoutAfter, withoutBranch } from '../replay/removing.ts'
import { anchorItems, moveAdded, moveToRebuilt, namesIn } from '../replay/reanchor.ts'
import {
  isAvailable,
  type NoteAt,
  type Replay,
  type ReplayGoal,
  type ReplayGroup,
  type ReplayNote,
} from '../replay/replay.ts'
import ShownDialog from '../replay/ShownDialog.tsx'
import { maskNode, maskState, questionPrint } from '../replay/questionPrint.ts'
import { buildSteps, cardName, turnSpans, type LogStep, type TurnSpan } from '../replay/steps.ts'
import { Player, Text } from '../replay/Text.tsx'
import Timeline from '../replay/Timeline.tsx'
import { useLatest, useWide } from '../replay/hooks.ts'
import { useImport, type Imported } from '../replay/useImport.ts'
import {
  goalWords,
  resolveStored,
  storedRows,
  storedWords,
  type ResolvedPart,
} from '../replay/goals.ts'
import { useSolver } from '../replay/useSolver.ts'
import '../replay/replay.css'

export default function ReplayPage() {
  // Support and review matter only with analysis: the Analysis tab loads them the first time
  // it opens.
  const cards = useCardDb()
  const solver = useSolver()
  const failed = cards.status === 'error' ? cards : solver.status === 'error' ? solver : null
  return (
    <div className="replay-page">
      <h1 className="visually-hidden">Replay</h1>
      {failed && <p className="problem error">{failed.message}</p>}
      {!failed && (cards.status === 'loading' || solver.status === 'loading') && (
        <p className="muted">Loading…</p>
      )}
      {cards.status === 'ready' && solver.status === 'ready' && (
        <Loader db={cards.db} solver={solver.solver} />
      )}
    </div>
  )
}

type Parsed = { record: GameRecord; errors: RecordError[] } | { error: string }

function checkRecord(record: GameRecord, solver: Solver): Parsed {
  try {
    return { record, errors: solver.check(record) }
  } catch (e) {
    return { error: (e as Error).message }
  }
}

/** What `/replay` shows: the start options (`/replay/new`, or no id), or the Saved Replay
 *  with this id. */
function Loader({ db, solver }: { db: CardDb; solver: Solver }) {
  const { id, link } = useParams()
  if (link) return <OpenShareLink key={link} link={link} db={db} solver={solver} />
  return id ? (
    <SavedReplayPage key={id} id={id} db={db} solver={solver} />
  ) : (
    <NewReplay db={db} solver={solver} />
  )
}

/** A share link (`/s/<id>`, docs/replay-viewer.md, "Opening a link"): the Saved Replay that
 *  holds it unedited opens, else the link's copy is saved as a new one under the sharer's
 *  name. Either opens at `/replay/<id>` in this page's place (so Back doesn't open the link
 *  again), at `?at`'s node when given (the start when the record has no such node); with no
 *  `?at`, a Replay that already existed opens where it was left. */
function OpenShareLink({ link, db, solver }: { link: string; db: CardDb; solver: Solver }) {
  const navigate = useNavigate()
  const at = useSearchParams()[0].get('at')
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    const open = (id: string) => live && navigate(`/replay/${id}`, { replace: true })
    void (async () => {
      const found = unedited(solver, db, await listReplays(), link)
      if (!live) return
      if (found) {
        if (at !== null) await saveReplay({ ...found.saved, at: linkNode(at, found.record) })
        return open(found.saved.id)
      }
      const fetched = await fetchShare(link)
      if (!live) return
      if ('error' in fetched) return setError(fetched.error)
      const { session } = fetched
      const now = new Date()
      const name = fetched.name ?? sessionName(solver, db, session, now)
      const { fingerprint, record } = sessionFingerprint(solver, db, name, session)
      const saved: SavedReplay = {
        ...newSavedReplay(session, name, now),
        at: linkNode(at, record),
        shares: [{ id: link, fingerprint, when: now.getTime() }],
      }
      await saveNewReplay(saved)
      open(saved.id)
    })()
    return () => {
      live = false
    }
  }, [link, at, db, solver, navigate])
  if (error) return <NotOpened why={error} />
  return (
    <>
      <MenuBar />
      <p className="muted">Opening a shared Replay…</p>
    </>
  )
}

/** The start options: anything made or opened becomes a new Saved Replay, opened at its own
 *  address in this one's place, so Back returns to the list. */
function NewReplay({ db, solver }: { db: CardDb; solver: Solver }) {
  const open = useOpenNew(db, solver, true)
  return <ImportStart db={db} solver={solver} onOpen={open} />
}

/** How long the board stays on a node before it is written as the one to reopen at (ms). */
const AT_SAVE_DELAY = 1000
/** Nothing picked up by the Move tool. */
const NONE_HELD: Set<number> = new Set()

type Opened =
  { status: 'loading' } | { status: 'missing' } | { status: 'ready'; saved: SavedReplay }

/** The Saved Replay at `/replay/<id>`, saved after every change; an id this browser doesn't
 *  have says so and shows the list. A new Replay the storage refused opens unsaved, saying
 *  so until a save works. */
function SavedReplayPage({ id, db, solver }: { id: string; db: CardDb; solver: Solver }) {
  const navigate = useNavigate()
  const [opened, setOpened] = useState<Opened>({ status: 'loading' })
  const [failed, setFailed] = useState<Exclude<SaveResult, 'saved'> | null>(null)
  const latest = useRef<SavedReplay | null>(null)
  const save = useCallback((saved: SavedReplay) => {
    latest.current = saved
    setOpened({ status: 'ready', saved })
    void saveReplay(saved).then((result) => setFailed(result === 'saved' ? null : result))
  }, [])
  // Its tile's pictures, made again on each open (a record that won't fold keeps the old).
  const pictures = useCallback(
    (saved: SavedReplay) => {
      try {
        return mainsPictures(sessionMains(solver, db, saved.session))
      } catch {
        return undefined
      }
    },
    [solver, db],
  )
  useEffect(() => {
    let live = true
    void (async () => {
      const saved = unsavedReplay(id)?.saved ?? (await getReplay(id))
      if (!live) return
      if (!saved) return setOpened({ status: 'missing' })
      save({ ...saved, opened: Date.now(), pictures: pictures(saved) ?? saved.pictures })
    })()
    return () => {
      live = false
    }
  }, [id, save, pictures])
  const setSession = useCallback(
    (session: Session) => {
      const saved = latest.current
      if (!saved) return
      save({
        ...saved,
        session,
        progress:
          session.kind === 'import' && session.stage !== 'done' ? saved.progress : undefined,
      })
    },
    [save],
  )
  // The node on the board is written only once it stops moving (or the page is left), not
  // on every step; meanwhile it rides along with any other save.
  const atTimer = useRef<number | undefined>(undefined)
  const writeAt = useCallback(() => {
    if (atTimer.current === undefined) return
    window.clearTimeout(atTimer.current)
    atTimer.current = undefined
    const saved = latest.current
    if (saved)
      void saveReplay(saved).then((result) => setFailed(result === 'saved' ? null : result))
  }, [])
  // The node on the board and its turn, for Share link's Open at this position.
  const shown = useRef<{ node: NoteAt; turn: string } | null>(null)
  const setAt = useCallback(
    (at: NoteAt, turn: string) => {
      shown.current = { node: at, turn }
      const saved = latest.current
      if (!saved || (saved.at ?? null) === at) return
      latest.current = { ...saved, at }
      window.clearTimeout(atTimer.current)
      atTimer.current = window.setTimeout(writeAt, AT_SAVE_DELAY)
    },
    [writeAt],
  )
  useEffect(() => {
    window.addEventListener('pagehide', writeAt)
    return () => {
      window.removeEventListener('pagehide', writeAt)
      writeAt()
    }
  }, [writeAt])
  const setProgress = useCallback(
    (progress: ImportProgress) => {
      const saved = latest.current
      if (!saved || JSON.stringify(saved.progress) === JSON.stringify(progress)) return
      save({ ...saved, progress })
    },
    [save],
  )

  if (opened.status === 'loading')
    return (
      <>
        <MenuBar />
        <p className="muted">Loading…</p>
      </>
    )
  if (opened.status === 'missing')
    return <NotOpened why="This Replay isn't saved in this browser." />
  const { session, name, favorite, at, shares } = opened.saved
  // Where the board opens and what it shows as it moves: kept, to open there again.
  const place: BoardPlace = { openAt: at ?? null, onMove: setAt }
  // The bar over this Replay, with what the session adds to its menus.
  const bar: Bar = (more) => (
    <>
      <MenuBar
        replay={{
          name,
          onRename: (renamed) => latest.current && save({ ...latest.current, name: renamed }),
          favorite: !!favorite,
          onFavorite: (on) => latest.current && save({ ...latest.current, favorite: on }),
          onDelete: async (stopLinks) => {
            if (stopLinks && latest.current) {
              const { left, error } = await stopMadeLinks(latest.current.shares)
              if (error) {
                save({ ...latest.current, shares: left })
                return deleteFailed(error)
              }
            }
            await deleteReplay(id)
            void navigate('/')
            return null
          },
          share: {
            shares: shares ?? [],
            onShared: (link) =>
              latest.current &&
              save({ ...latest.current, shares: [...(latest.current.shares ?? []), link] }),
            onStopped: (stopped) =>
              latest.current &&
              save({
                ...latest.current,
                shares: (latest.current.shares ?? []).filter((s) => s.id !== stopped),
              }),
            // A position only on a board of the record the file holds: a Replay, or a finished
            // import (an import at its questions has none yet).
            position: () => {
              const s = latest.current?.session
              const node = shown.current?.node ?? null
              return s && (s.kind === 'replay' || s.stage === 'done') && node !== null
                ? { node, turn: shown.current!.turn }
                : null
            },
          },
          ...more,
        }}
      />
      {failed && <SaveProblem result={failed} unsaved={unsavedReplay(id) !== null} />}
    </>
  )
  if (session.kind === 'replay')
    return (
      <ReplaySession
        db={db}
        solver={solver}
        replay={session.replay}
        bar={bar}
        place={place}
        onChange={(replay) => setSession({ kind: 'replay', replay })}
      />
    )
  return (
    <>
      <ImportSession
        key={`${session.log}\n${session.deck}`}
        db={db}
        solver={solver}
        session={session}
        bar={bar}
        place={place}
        onChange={setSession}
        onProgress={setProgress}
      />
    </>
  )
}

/** The menu bar, given what the open session adds to it. */
type Bar = (
  more: Omit<ReplayMenus, 'name' | 'onRename' | 'favorite' | 'onFavorite' | 'onDelete' | 'share'>,
) => ReactNode

/** Where a Replay's board opens (the node it was left on), and each node it shows after. */
interface BoardPlace {
  openAt: NoteAt
  /** The node the board shows, with its turn ("Your turn 3"). */
  onMove(node: NoteAt, turn: string): void
}

/** The Report dialog over a board: whether it's open, and an import's part. */
interface ViewerReport {
  open: boolean
  onClose(): void
  import?: ReportImport
}

function ReplaySession({
  db,
  solver,
  replay,
  bar,
  place,
  onChange,
}: {
  db: CardDb
  solver: Solver
  replay: Replay
  bar: Bar
  place: BoardPlace
  onChange(replay: Replay): void
}) {
  const parsed = useMemo(() => checkRecord(replay.record, solver), [replay, solver])
  // All-seeing records can be shown as either player saw them (View).
  const [view, setView] = useState<Seen>(replay.record.viewpoint)
  const [reporting, setReporting] = useState(false)
  const exportSession = (): { session: Session } => ({ session: { kind: 'replay', replay } })
  if ('error' in parsed)
    return (
      <>
        {bar({ exportSession })}
        <p className="problem error">Not a game record: {parsed.error}</p>
      </>
    )
  const tools = bar({
    exportSession,
    report: () => setReporting(true),
    view: replay.record.viewpoint === 'all' ? { value: view, onChange: setView } : undefined,
    extra: parsed.errors.length > 0 && <Problems errors={parsed.errors} />,
  })
  return (
    <Viewer
      db={db}
      solver={solver}
      record={replay.record}
      view={view}
      tools={tools}
      kept={place}
      onEdit={(edited) => onChange({ ...replay, ...edited })}
      replayNotes={{ notes: replay.notes, onChange: (notes) => onChange({ ...replay, notes }) }}
      replayGoals={{ goals: replay.goals, onChange: (goals) => onChange({ ...replay, goals }) }}
      report={{ open: reporting, onClose: () => setReporting(false) }}
    />
  )
}

type ImportState = Extract<Session, { kind: 'import' }>

type Loss = NonNullable<ImportState['held']>

/** The session's notes, goals and changes by hand moved to the same actions of `record` (Change
 *  answers): `record` with those changes, and what moved and what didn't. */
function moveReplayItems(solver: Solver, session: ImportState, record: GameRecord) {
  const anchors = session.anchors ?? { notes: [], goals: [] }
  const { added } = session
  const moved = moveAdded(added, record, solver)
  const own = added && { imported: added.imported, nodes: moved.nodes }
  return {
    notes: moveToRebuilt(session.notes ?? [], anchors.notes, record, own),
    goals: moveToRebuilt(session.goals ?? [], anchors.goals, record, own),
    record: moved.record,
    lostByHand: moved.lost,
    lostPlays: moved.lostPlays,
    lostNames: moved.lostNames,
  }
}

/** What finishing would delete, in words (notes quoted, goals as stored), or null. */
function lossSummary(db: CardDb, moved: ReturnType<typeof moveReplayItems>): Loss | null {
  const quote = (text: string) =>
    `\u201c${text.length > 40 ? `${text.slice(0, 40)}\u2026` : text}\u201d`
  const notes = moved.notes.lost.map((n) => quote(n.text))
  const goals = moved.goals.lost.map((g) => storedWords(db, g.rows, g.groups))
  const byHand = moved.lostByHand
  const plays = moved.lostPlays
  const names = moved.lostNames
  if (notes.length === 0 && goals.length === 0 && byHand === 0 && plays === 0 && names === 0)
    return null
  return {
    notes,
    goals,
    ...(byHand > 0 && { byHand }),
    ...(plays > 0 && { plays }),
    ...(names > 0 && { names }),
  }
}

/** "Finishing will delete 2 notes: ..." for what couldn't move. */
function LossWarning({ loss }: { loss: Loss }) {
  const count = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`
  const parts = [
    loss.notes.length > 0 && `${count(loss.notes.length, 'note')}: ${loss.notes.join(', ')}`,
    loss.goals.length > 0 && `${count(loss.goals.length, 'goal')}: ${loss.goals.join('; ')}`,
    loss.byHand && `${count(loss.byHand, 'change')} by hand`,
    loss.plays && count(loss.plays, 'play'),
    loss.names && `${count(loss.names, 'name')} given to unknown cards`,
  ].filter(Boolean)
  return (
    <div className="import-note problem warning">
      <p>
        Finishing will delete {parts.join(', and ')}. Their actions aren&apos;t in the game with
        these answers. Go back to change them.
      </p>
    </div>
  )
}

const sameKey = (a: ChoiceKey, b: ChoiceKey) => a.line === b.line && a.slot === b.slot

/** A Live log import (docs/live-import.md, The flow): the opponent's prints questions, the
 *  card questions one at a time, the prize question last, then the finished record. */
function ImportSession({
  db,
  solver,
  session,
  bar,
  place,
  onChange,
  onProgress,
}: {
  db: CardDb
  solver: Solver
  session: ImportState
  bar: Bar
  place: BoardPlace
  onChange(session: ImportState): void
  /** Where the questions are, for Your Replays. */
  onProgress(progress: ImportProgress): void
}) {
  const { log, deck, prizes, played, answers, stage } = session
  const decklist = useMemo(
    () => parseDecklist(deck, db).lines.map((l) => [l.printId, l.count] as [string, number]),
    [deck, db],
  )
  // Answers before the question shown are fixed; the importer asks the rest.
  const input = useMemo(
    () => ({
      decklist,
      prizes,
      // The intro is the import before the first prints question.
      played: stage === 'prints' || stage === 'intro' ? played.slice(0, session.at) : played,
      answers:
        stage === 'prints' || stage === 'intro'
          ? []
          : stage === 'questions'
            ? answers.slice(0, session.at)
            : answers,
    }),
    [decklist, prizes, played, answers, stage, session.at],
  )
  const runner = useMemo(() => importRunner(solver), [solver])
  // The prize question is asked last, so every other answer narrows it.
  const job = useImport(runner, log, db, input, stage === 'prizes')
  // While an import runs, the step before it stays on screen (inert), with the session it
  // was for, so a screen always matches its import.
  const fresh = !job.busy && job.done ? { session, done: job.done } : null
  const [last, setLast] = useState(fresh)
  if (fresh && (last?.session !== fresh.session || last.done !== fresh.done)) setLast(fresh)
  const shown = fresh ?? last
  const slow = useDelayed(job.busy, shown ? 300 : 0)
  return (
    <>
      {!shown && bar({ exportSession: () => ({ session }) })}
      <output className="import-status cut floating">{slow ? 'Importing the game…' : ''}</output>
      {job.error && <p className="problem error">The import failed: {job.error}</p>}
      {shown && (
        <div className="import-steps" inert={job.busy}>
          <ImportSteps
            db={db}
            solver={solver}
            session={shown.session}
            imported={shown.done}
            decklist={decklist}
            busy={job.busy}
            bar={bar}
            place={place}
            onChange={onChange}
            onProgress={onProgress}
          />
        </div>
      )}
    </>
  )
}

/** `value`, but turning true only once it has been true for `ms`. */
function useDelayed(value: boolean, ms: number): boolean {
  const [late, setLate] = useState(false)
  useEffect(() => {
    if (!value) return
    const timer = setTimeout(() => setLate(true), ms)
    return () => {
      clearTimeout(timer)
      setLate(false)
    }
  }, [value, ms])
  return value && late
}

/** One step of the import flow, for a finished import of `session`. */
function ImportSteps({
  db,
  solver,
  session,
  imported,
  decklist,
  busy,
  bar,
  place,
  onChange,
  onProgress,
}: {
  db: CardDb
  solver: Solver
  session: ImportState
  imported: Imported
  decklist: [string, number][]
  /** A newer import is running: this step is on screen only until it's done. */
  busy: boolean
  bar: Bar
  /** The finished record's board: where it opens, kept as it moves. */
  place: BoardPlace
  onChange(session: ImportState): void
  onProgress(progress: ImportProgress): void
}) {
  const { prizes, played, answers, stage, at } = session
  const { result, prizeQuestion } = imported
  const [reporting, setReporting] = useState(false)
  // Text from the log on screen says You / Opponent, never a username, and names cards
  // without their Live IDs.
  const named = useMemo(() => {
    const anonymous = anonymizer(session.log, 'You', 'Opponent')
    return (text: string) => withoutLiveIds(anonymous(text))
  }, [session.log])
  const prizeOptions = useMemo(() => {
    if (!prizeQuestion) return []
    let end: State | null = null
    try {
      end = solver.fold(result.record)
    } catch {
      // Sorted by the odds order alone.
    }
    return sortPrizeOptions(prizeQuestion.options, decklist, end, db)
  }, [prizeQuestion, solver, result.record, decklist, db])

  const printsQuestion = stage === 'prints' ? result.prints[0] : undefined
  // Your picks are checked as you make them: the import with them (which is the next step's)
  // must still fit the whole game, or Next stays off and the panel says so.
  const current = played[at] as PlayedPrints | undefined
  const checkInput = useMemo(
    () =>
      // Only when the game fits without them, so a stop for any other reason (a line the
      // importer can't read) isn't blamed on the picks.
      !result.stop &&
      printsQuestion &&
      current?.name === printsQuestion.name &&
      current.prints.length > 0
        ? { decklist, prizes, played: [...played.slice(0, at), current], answers: [] }
        : null,
    [result.stop, printsQuestion, current, decklist, prizes, played, at],
  )
  const runner = useMemo(() => importRunner(solver), [solver])
  const check = useImport(runner, session.log, db, checkInput, false)
  const picksFit = !check.busy && !check.error && !check.done?.result.stop
  const question = stage === 'questions' ? result.questions[0] : undefined
  // The prize question is asked unless the log shows you taking all six.
  const taken = result.record.nodes.reduce(
    (n, { action: a }) => (a.type === 'takePrizes' && a.player === 0 ? n + a.count : n),
    0,
  )
  const asksPrizes = taken < 6

  // The steps, as the banner counts them. Card questions a pending prints question covers
  // aren't counted: one print settles them.
  const covered = (key: ChoiceKey) =>
    result.prints.some((p) => p.covers.some((k) => sameKey(k, key)))
  const fromPrints = stage === 'prints' || stage === 'intro'
  const printSteps = fromPrints ? at + result.prints.length : played.length
  const cardSteps = fromPrints
    ? result.questions.filter((q) => !covered(q.key)).length
    : stage === 'questions'
      ? at + result.questions.length
      : answers.length
  const count = printSteps + cardSteps + (asksPrizes ? 1 : 0)

  // A stage with nothing (left) to ask moves on; answers past it no longer apply. The intro
  // with no question at all goes straight on to the record.
  const moveOn: ImportState | null =
    stage === 'intro' && count === 0
      ? { ...session, stage: 'prints', at: 0 }
      : stage === 'prints' && !printsQuestion
        ? { ...session, played: played.slice(0, at), stage: 'questions', at: 0 }
        : stage === 'questions' && !question
          ? { ...session, answers: answers.slice(0, at), stage: asksPrizes ? 'prizes' : 'done' }
          : stage === 'prizes' && !asksPrizes
            ? { ...session, stage: 'done' }
            : null
  useEffect(() => {
    if (moveOn && !busy) onChange(moveOn)
  })

  // Where the questions are, as the banner counts them (the intro is question 0).
  const questionAt =
    stage === 'intro'
      ? 0
      : stage === 'prints'
        ? at + 1
        : stage === 'questions'
          ? printSteps + at + 1
          : count
  useEffect(() => {
    if (!moveOn && !busy && stage !== 'done') onProgress({ question: questionAt, of: count })
  })

  // Back from the first card question, or from the prize question; null on the first step.
  const lastBefore = (from: 'questions' | 'prizes'): ImportState | null =>
    from === 'prizes' && answers.length > 0
      ? { ...session, stage: 'questions', at: answers.length - 1 }
      : played.length > 0
        ? { ...session, stage: 'prints', at: played.length - 1 }
        : null
  // Back on the first question: the intro.
  const intro: ImportState = { ...session, stage: 'intro', at: 0 }
  const go = (next: ImportState | null) => {
    setSkipping(null)
    if (next) onChange(next)
  }

  const where =
    stage === 'intro'
      ? 'At the intro'
      : stage === 'prizes'
        ? 'At the prize question'
        : printsQuestion
          ? `At question ${at + 1}: ${printsQuestion.prompt}`
          : question
            ? `At question ${printSteps + at + 1}: ${question.prompt} (line ${question.key.line}: "${question.text}")`
            : 'After the import finished'
  const onQuestion =
    stage === 'prizes'
      ? 'the prize question'
      : printsQuestion
        ? `question ${at + 1}`
        : question
          ? `question ${printSteps + at + 1}`
          : null
  const importPart: ReportImport = {
    where,
    question: onQuestion,
    stop: result.stop
      ? { line: result.stop.line, text: result.stop.text, message: result.stop.message }
      : null,
    skipped: result.skipped,
    log: session.log,
    deck: session.deck,
    prizes: session.prizes,
    played: session.played,
    answers: session.answers,
  }
  const openReport = () => setReporting(true)
  const report: ViewerReport = {
    open: reporting,
    onClose: () => setReporting(false),
    import: importPart,
  }
  const importStop = result.stop && (
    <div className="import-note problem error">
      <p>
        The import stopped at line {result.stop.line} (&ldquo;{named(result.stop.text)}&rdquo;):{' '}
        {named(result.stop.message)} The replay shows the game up to there.
      </p>
      <button type="button" onClick={() => openReport()}>
        Report a problem
      </button>
    </div>
  )
  // Change answers: the notes and goals follow their actions into the rebuilt record. On the
  // last step, say which ones can't and will be deleted by finishing.
  const lastStep =
    stage === 'prizes' || (stage === 'questions' && !asksPrizes && result.questions.length === 1)
  const rebuilt =
    session.anchors && (stage === 'done' || lastStep)
      ? moveReplayItems(solver, session, result.record)
      : null
  const loss = rebuilt && lossSummary(db, rebuilt)
  // The finished record: the import's, or once the player added to it, theirs.
  const finishedRecord = rebuilt?.record ?? session.added?.record ?? result.record
  // What the user was last warned about (set when finishing sent them back) is what shows.
  const warned = lastStep && session.held ? session.held : loss
  const finishWarning = stage !== 'done' && warned && <LossWarning loss={warned} />
  // Lines left out that the game fits without: a warning, not a stop. Reported with the
  // rest from the menu bar's Report.
  const skips = result.skipped
  const skippedNote = skips.length > 0 && (
    <div className="import-note problem warning">
      <p>
        {skips.length === 1
          ? `The import skipped line ${skips[0].line} (\u201c${named(skips[0].text)}\u201d)`
          : `The import skipped ${skips.length} lines: ${skips
              .map((s) => `line ${s.line} (\u201c${named(s.text)}\u201d)`)
              .join(', ')}`}
        . The importer can&apos;t read {skips.length === 1 ? 'it' : 'them'} yet, and the rest of the
        game fits without {skips.length === 1 ? 'it' : 'them'}, so the replay may miss what{' '}
        {skips.length === 1 ? 'it' : 'they'} did.
      </p>
    </div>
  )
  const stopNote = (
    <>
      {importStop}
      {skippedNote}
      {finishWarning}
    </>
  )
  // Done after Change answers: the notes and goals settle on the rebuilt record's nodes.
  useEffect(() => {
    if (!rebuilt || stage !== 'done' || busy) return
    // The last pick changed the record: if that loses something the user wasn't warned
    // about, back to the last step with the warning instead of finishing.
    if (loss && JSON.stringify(loss) !== JSON.stringify(session.held))
      return onChange({
        ...session,
        ...(asksPrizes
          ? { stage: 'prizes' as const }
          : { stage: 'questions' as const, at: answers.length - 1 }),
        held: loss,
      })
    onChange({
      ...session,
      notes: rebuilt.notes.moved,
      goals: rebuilt.goals.moved,
      added:
        rebuilt.record === result.record
          ? undefined
          : { record: rebuilt.record, imported: result.record.nodes.length },
      anchors: undefined,
      held: undefined,
    })
  })
  // Skip on a prints question: the first print shown, then the next ones until the game fits.
  // `skipping` is the step it was pressed on; any other change of step or picks clears it.
  const [skipping, setSkipping] = useState<number | null>(null)
  const savedPrints = played[at] as PlayedPrints | undefined
  const skipPicks =
    printsQuestion && savedPrints?.name === printsQuestion.name ? savedPrints.prints : []
  const skipActive =
    skipping === at &&
    !!printsQuestion &&
    !(skipPicks.length === printsQuestion.options.length && !check.busy && !picksFit)
  const setPrints = (name: string, prints: string[]) =>
    onChange({
      ...session,
      played: [...played.slice(0, at), { name, prints }, ...played.slice(at + 1)],
    })
  useEffect(() => {
    if (!skipActive || busy || !printsQuestion || skipPicks.length === 0 || check.busy) return
    if (picksFit) return onChange({ ...session, at: at + 1 })
    const more = db.newestFirst(printsQuestion.options).find((p) => !skipPicks.includes(p))
    if (more)
      setPrints(
        printsQuestion.name,
        printsQuestion.options.filter((o) => o === more || skipPicks.includes(o)),
      )
  })

  // The bar: Report on every step; on the finished record, Change answers (from the first
  // question; a stage with nothing to ask moves on). Export on every step: at the questions
  // the import as it stands, finished the Replay it made and the import (so the file's Replay
  // still offers Change answers).
  const change: ImportState | null =
    asksPrizes || answers.length > 0 || played.length > 0
      ? { ...session, stage: 'prints', at: 0 }
      : null
  const menu =
    stage === 'done'
      ? bar({
          report: openReport,
          exportSession: () => ({ session, made: finishedRecord }),
          changeAnswers: change
            ? () =>
                go({
                  ...change,
                  anchors: {
                    notes: anchorItems(session.notes ?? [], finishedRecord),
                    goals: anchorItems(session.goals ?? [], finishedRecord),
                  },
                })
            : undefined,
        })
      : bar({ report: openReport, exportSession: () => ({ session }) })

  if (moveOn) return menu

  if (stage === 'intro')
    return (
      <>
        {menu}
        <ImportIntro
          count={count}
          notes={stopNote}
          onStart={() => go({ ...session, stage: 'prints', at: 0 })}
        />
        {reporting && (
          <ReportDialog
            from={{
              import: importPart,
              goals: [],
              open: null,
              going: null,
              db: null,
              solver,
              cardSupport: String(SUPPORT_DATA_VERSION),
            }}
            onClose={() => setReporting(false)}
          />
        )}
      </>
    )

  if (printsQuestion) {
    const saved = played[at] as PlayedPrints | undefined
    const picked =
      saved?.name === printsQuestion.name
        ? saved.prints.filter((p) => printsQuestion.options.includes(p))
        : []
    const step: BannerStep = {
      prompt: printsQuestion.prompt,
      line: (
        <>
          Pick every one you saw your opponent play. Turning off{' '}
          <strong>Hide Card IDs From Export</strong> in PTCG Live avoids this question next time.
        </>
      ),
      index: at,
      count,
      ready: picked.length > 0 && picksFit,
      back: () => go(at === 0 ? intro : { ...session, at: at - 1 }),
      next: () => go({ ...session, at: at + 1 }),
      skip: () => {
        setSkipping(at)
        setPrints(printsQuestion.name, [db.newestFirst(printsQuestion.options)[0]])
      },
      skipping: skipActive,
    }
    // The board stops just after the first copy in question, which shows as a question mark.
    const nodes = result.questions.filter((q) => covered(q.key)).map((q) => q.node)
    return (
      <>
        <Viewer
          key={`p${at}`}
          db={db}
          solver={solver}
          record={result.record}
          tools={menu}
          report={report}
          step={step}
          stopAt={nodes.length > 0 ? Math.min(...nodes) : undefined}
          asksPrint={printsQuestion.options}
          notes={stopNote}
          panel={{
            highlight: { prints: printsQuestion.options },
            content: (
              <PrintsPanel
                question={printsQuestion}
                picked={picked}
                problem={
                  picked.length > 0 && !check.busy && !picksFit
                    ? `The game doesn't fit with only these: pick more of the ${printsQuestion.name} prints you saw.`
                    : null
                }
                onChange={(prints) => {
                  setSkipping(null)
                  setPrints(printsQuestion.name, prints)
                }}
              />
            ),
          }}
        />
      </>
    )
  }

  if (question) {
    const saved = answers[at] as Answer | undefined
    const picked =
      saved && sameKey(saved.key, question.key) && question.options.includes(saved.pick)
        ? saved.pick
        : null
    const asking: Asking = {
      question,
      picked,
      confirm: (pick) =>
        onChange({
          ...session,
          answers: [...answers.slice(0, at), { key: question.key, pick }, ...answers.slice(at + 1)],
        }),
    }
    const step: BannerStep = {
      prompt: question.prompt,
      line: named(question.text),
      index: printSteps + at,
      count,
      ready: picked !== null,
      back: () => go(at === 0 ? (lastBefore('questions') ?? intro) : { ...session, at: at - 1 }),
      // After the last one, the prize question (moveOn).
      next: () => go({ ...session, at: at + 1 }),
      // The first option as the panel shows it: every option fits the game.
      skip: () => {
        const [first] = question.options.every((o) => typeof o === 'string')
          ? db.newestFirst(question.options)
          : question.options
        onChange({
          ...session,
          answers: [
            ...answers.slice(0, at),
            { key: question.key, pick: first },
            ...answers.slice(at + 1),
          ],
          at: at + 1,
        })
      },
    }
    return (
      <>
        <Viewer
          key={`q${at}`}
          db={db}
          solver={solver}
          record={result.record}
          tools={menu}
          report={report}
          step={step}
          asking={asking}
          stopAt={question.node}
          asksPrint={
            question.options.every((o) => typeof o === 'string') ? question.options : undefined
          }
          notes={stopNote}
        />
      </>
    )
  }

  if (stage === 'prizes' && prizeQuestion) {
    const step: BannerStep = {
      prompt: 'What were your prize cards?',
      line: (
        <>
          <strong>Optional.</strong> Not all of your prize cards were revealed this game, you may
          fill them in if you know them.
        </>
      ),
      index: count - 1,
      count,
      ready: true,
      back: () => go(lastBefore('prizes') ?? intro),
      // Finishing from here was warned about (the whole game is shown).
      next: () => go({ ...session, stage: 'done', held: loss ?? undefined }),
    }
    // The whole game: you fill in prizes knowing what happened.
    return (
      <>
        <Viewer
          key="prizes"
          db={db}
          solver={solver}
          record={result.record}
          tools={menu}
          report={report}
          step={step}
          openAtEnd
          notes={stopNote}
          panel={{
            highlight: 'prizes',
            content: (
              <PrizePanel
                question={{ ...prizeQuestion, options: prizeOptions }}
                filled={prizes}
                onChange={(p) => onChange({ ...session, prizes: p })}
              />
            ),
          }}
        />
      </>
    )
  }

  return (
    <>
      <Viewer
        key="done"
        db={db}
        solver={solver}
        record={finishedRecord}
        tools={menu}
        report={report}
        notes={stopNote}
        kept={place}
        onEdit={({ record, notes, goals }) => {
          const imported = session.added?.imported ?? result.record.nodes.length
          // Everything taken back: the import's own record again.
          const own = record.nodes.length > imported || namesIn(record).length > 0
          const added = own ? { record, imported } : undefined
          onChange({ ...session, notes, goals, added })
        }}
        replayNotes={{
          notes: rebuilt ? rebuilt.notes.moved : (session.notes ?? []),
          onChange: (n) => onChange({ ...session, notes: n }),
        }}
        replayGoals={{
          goals: rebuilt ? rebuilt.goals.moved : (session.goals ?? []),
          onChange: (g) => onChange({ ...session, goals: g }),
        }}
      />
    </>
  )
}

/** `check` problems as a warning count that opens into the list. */
function Problems({ errors }: { errors: RecordError[] }) {
  return (
    <details className="replay-problems">
      <summary className="problem warning">
        ⚠ {errors.length} problem{errors.length === 1 ? '' : 's'}
      </summary>
      <ul className="problems cut floating">
        {errors.map((e, i) => (
          <li key={i} className="problem warning">
            {e.node !== null && `Action ${e.node + 1}: `}
            {e.message}
          </li>
        ))}
      </ul>
    </details>
  )
}

const noGoals = { goals: [] as ReplayGoal[], onChange: () => {} }

function Viewer({
  db,
  solver,
  record,
  view = record.viewpoint,
  tools,
  step,
  asking,
  stopAt,
  asksPrint,
  openAtEnd,
  notes,
  replayNotes,
  replayGoals,
  panel,
  report,
  kept,
  onEdit,
}: {
  db: CardDb
  solver: Solver
  record: GameRecord
  /** Whose view the board shows: the record's, or for an all-seeing record either player's. */
  view?: Seen
  /** The menu bar. */
  tools: ReactNode
  /** An import step: its banner, under the menu bar. */
  step?: BannerStep
  /** A card question, answered on the board or in the options panel. */
  asking?: Asking
  /** The game stops just before this node (later picks may still change) and opens there. */
  stopAt?: number
  /** A print question: the game stops just after `stopAt` instead, with the copies of these
   *  prints its action moves shown as a question mark (the record's print is only for now). */
  asksPrint?: string[]
  /** Opens at the end of the main line (the prize question shows the whole game). */
  openAtEnd?: boolean
  /** Shown above the board. */
  notes?: ReactNode
  /** The Replay's notes (Replay.notes), written in the note bar; none without this. */
  replayNotes?: { notes: ReplayNote[]; onChange(notes: ReplayNote[]): void }
  /** The Replay's goals (Replay.goals); without this they last only while the page is open. */
  replayGoals?: { goals: ReplayGoal[]; onChange(goals: ReplayGoal[]): void }
  /** A question answered off the board (the prints and prize questions): its options fold
   *  down from the banner over the board, like the note bar. `highlight` is what the board
   *  outlines at the question: the copies of these prints the action in question moves, or
   *  your prizes. */
  panel?: QuestionPanelSpec
  /** Report: whether the dialog is open, and what an import adds to it. */
  report: ViewerReport
  /** A Replay's board: opens at the node it was left on, and says each node it shows. */
  kept?: BoardPlace
  /** Adding to the record (docs/adding-plays.md); none without this. The notes and goals
   *  come along: a node taken back takes its own with it. */
  onEdit?(edited: Replay): void
}) {
  const wide = useWide()
  // The line shown runs through `tip` (undefined: the main line); `pos` is how many of its
  // actions have happened.
  // A Replay opens at the node it was left on (the start when the record no longer has it).
  const left = kept?.openAt
  const leftAt = left != null && left < record.nodes.length ? left : undefined
  const [tip, setTip] = useState<number | undefined>(leftAt)
  // A question opens on the board just before its action (`at` is clamped to that).
  const [pos, setPos] = useState(() =>
    leftAt !== undefined
      ? lineThrough(record, leftAt).indexOf(leftAt) + 1
      : stopAt === undefined && !openAtEnd
        ? // A set-up board opens on what was placed, not on the empty table before it.
          Number(isSetUpBoard(record))
        : Number.MAX_SAFE_INTEGER,
  )
  const [shownStack, setShownStack] = useState<Shown[]>([])
  const [logOpen, setLogOpen] = useState(false)
  // Analysis: a tab beside the log in the wide view, a sheet like the log's on a phone.
  // The goals: the Replay's. An import still at its questions takes none (its record can
  // still change).
  const goalBook = replayGoals ?? noGoals
  // Which tab first: Analysis for a new game or a Replay with goals at its first node, else
  // Log; after that the user's pick.
  const [tab, setTabState] = useState<Tab>(
    () =>
      savedTab() ??
      (isNewGameFromYourDecklist(record) ||
      isSetUpBoard(record) ||
      goalBook.goals.some((g) => g.node === null)
        ? 'analysis'
        : 'log'),
  )
  const setTab = (t: Tab) => {
    setTabState(t)
    saveTab(t)
  }
  const [analysisSheet, setAnalysisSheet] = useState(false)
  const analysisOpen = wide ? tab === 'analysis' : analysisSheet
  const supportDb = useSupportDb(analysisOpen || report.open)
  const [runner] = useState(analysisRunner)
  useEffect(() => () => runner.dispose(), [runner])
  const goals = useGoalRuns(runner)
  // Dev only: the solver each goal is asked of, by goal id. Kept by the page, never in the Replay.
  const [solverChoices, setSolverChoices] = useState<ReadonlyMap<number, SolverChoice>>(new Map())
  const solverOf = (id: number) => solverChoices.get(id) ?? SITE_SOLVER
  /** A goal is gone: its run and its solver go too, since a new goal may take its number, and so
   *  does its line on the board. */
  const dropGoal = (id: number) => {
    goals.forget(id)
    setLineShown((l) => (l?.goal === id ? null : l))
    setSolverChoices((m) => new Map([...m].filter(([goal]) => goal !== id)))
  }
  const runCards = useMemo(() => analysisCards(db, record), [db, record])
  // A question answered off the board opens with its options unfolded over the board.
  const [questionOpen, setQuestionOpen] = useState(true)

  const shown = useMemo(
    () => (view === record.viewpoint || view === 'all' ? record : solver.project(record, view)),
    [record, view, solver],
  )
  // Both players (view 'all'): each player's projection, to show each side as its owner
  // knew it. The record's full truth never shows here.
  const owners = useMemo(
    () =>
      view === 'all' ? ([solver.project(record, 0), solver.project(record, 1)] as const) : null,
    [record, view, solver],
  )
  const mLine = useMemo(() => {
    const full = lineThrough(shown, tip)
    const end = stopAt === undefined ? -1 : full.indexOf(stopAt)
    return end < 0 ? full : full.slice(0, asksPrint ? end + 1 : end)
  }, [shown, tip, stopAt, asksPrint])
  // A line of a goal's tree on the board (docs/replay-viewer.md, "The line tree"): its own
  // record, never the Replay's. `linePos` is how many of its actions have happened.
  const [lineShown, setLineShown] = useState<LineShown | null>(null)
  const [linePos, setLinePos] = useState(0)
  // The trees' folding, by goal, and where the Analysis tab was scrolled to: kept here so a
  // phone's sheet reopens where it was.
  const [treePicks, setTreePicks] = useState<ReadonlyMap<number, TreePicks>>(new Map())
  const analysisScroll = useRef(0)
  const lineView = useMemo(() => {
    if (!lineShown) return null
    const { record: r, count } = lineShown
    const path = lineThrough(r, r.nodes.length - 1)
    return { record: r, path, from: path.length - count }
  }, [lineShown])
  const line = lineView ? lineView.path : mLine

  // As a string, so a new list each render doesn't redo the fold.
  const askedKey = asksPrint?.join('\n') ?? null
  // The state before any action, then after each one; stops at the first action that fails.
  // At a print question, the cards in question show as a question mark, in the log too.
  const { mainFolds, asked, mRecord } = useMemo(() => {
    const folded = foldLine(solver, shown, mLine, owners)
    const none = { mainFolds: folded, asked: [] as number[], mRecord: shown }
    const n = folded.states.length
    if (askedKey === null || stopAt === undefined || mLine.at(-1) !== stopAt || n < 2) return none
    const prints = askedKey.split('\n')
    const after = folded.states[n - 1]
    const ids = [...focusOf(shown.nodes[stopAt].action, folded.states[n - 2], after).touched]
      .filter((id) => prints.includes(after.cards[id]?.card ?? ''))
      .sort((a, b) => a - b)
    if (ids.length === 0) return none
    const print = questionPrint(cardName(db, prints[0]))
    return {
      mainFolds: {
        ...folded,
        states: [...folded.states.slice(0, -1), maskState(after, ids, print)],
      },
      asked: ids,
      mRecord: maskNode(shown, stopAt, ids, print),
    }
  }, [shown, owners, mLine, solver, askedKey, stopAt, db])
  const lineFolds = useMemo(
    () => lineView && foldLine(solver, lineView.record, lineView.path, null),
    [lineView, solver],
  )
  const { states, foldError } = lineFolds ?? mainFolds
  const mStates = mainFolds.states

  const mainLine = useMemo(() => new Set(lineThrough(record)), [record])
  // Any node of the record takes a note, branches included; a line's never do.
  const noteMarks = useMemo(
    () => new Map<NoteAt, string>((replayNotes?.notes ?? []).map((n) => [n.node, n.text])),
    [replayNotes?.notes],
  )
  // The note bar: unfolded while its box has the focus.
  const [noteOpen, setNoteOpen] = useState(false)
  // Node 0 of a new game from your decklist (docs/replay-viewer.md, The node 0 board).
  const newGame = isNewGameFromYourDecklist(record)
  // The set-up board the line shown starts with: the whole record, or one set up from a position of it.
  const boardNode = mLine.length > 0 && isSetUpBoard(record, mLine[0]) ? mLine[0] : null
  const board = boardNode !== null
  const start = newGame
    ? 'New game from your decklist'
    : board
      ? 'Nothing placed yet'
      : 'Start of the game'
  // What the board, log and timeline show: the line's record while a line is open.
  const dShown = lineView?.record ?? shown
  const steps = useMemo(
    () => buildSteps(db, lineView?.record ?? mRecord, line, states),
    [db, lineView, mRecord, line, states],
  )
  const spans = useMemo(() => turnSpans(steps), [steps])
  // The Replay's own line, for the analysis at the goal's node.
  const mSteps = useMemo(
    () => (lineView ? buildSteps(db, mRecord, mLine, mStates) : steps),
    [lineView, db, mRecord, mLine, mStates, steps],
  )
  const mSpans = useMemo(() => (lineView ? turnSpans(mSteps) : spans), [lineView, mSteps, spans])

  const last = states.length - 1
  const mAt = Math.max(0, Math.min(pos, mStates.length - 1))
  const at = lineView ? Math.max(0, Math.min(linePos, last)) : mAt
  const seek = (p: number) => (lineView ? setLinePos(p) : setPos(p))
  // The Replay's node on the board (a line of a goal's tree is never one), kept as it moves.
  const mNode: NoteAt = mAt > 0 ? (mLine[mAt - 1] ?? null) : null
  const onMove = kept?.onMove
  const mTurn = mSteps.find((s) => s.node === mNode)?.turnText ?? 'Setup'
  useEffect(() => onMove?.(mNode, mTurn), [onMove, mNode, mTurn])
  const showLine = (l: LineShown) => {
    setLineShown(l)
    const path = lineThrough(l.record, l.record.nodes.length - 1)
    setLinePos(path.length - l.count + l.at)
    // On a phone the sheet closes to show the board.
    setAnalysisSheet(false)
  }
  const state = states[at] as State | undefined
  const abilityUsed = useMemo(
    () => new Set(state ? solver.abilitiesUsed(state) : []),
    [state, solver],
  )
  const current = at > 0 ? steps[at - 1] : null
  // What the viewpoint's player knew here, from the record as recorded (an all-seeing one
  // knows the prizes a player saw at their first deck search). Both players: each side as
  // its owner knew it.
  const knowledge = useMemo(() => {
    if (!state) return null
    try {
      if (lineView)
        return solver.knowledge(
          lineView.record,
          at > 0 ? line[at - 1] : undefined,
          lineView.record.viewpoint === 'all' ? 'both' : lineView.record.viewpoint,
        )
      // At a print question, as just before its action: after it, the opponent's deck list
      // could name the print the record uses for now.
      const known = asked.length > 0 && at === last ? at - 1 : at
      return solver.knowledge(
        record,
        known > 0 ? line[known - 1] : undefined,
        view === 'all' ? 'both' : view,
      )
    } catch (e) {
      console.error('Replay knowledge failed; showing every prize face down', e)
      // Never more than they knew: every prize face down, no opponent's deck list.
      const side = (p: number) => ({ prizes: state.players[p].prizes.map((id) => ({ id })) })
      return { players: [side(0), side(1)] } satisfies Knowledge
    }
  }, [record, lineView, line, at, last, asked, view, state, solver])
  // The bottom player: the record's viewpoint, or Player 1 for an all-seeing one.
  const bottom = dShown.viewpoint === 'all' ? 0 : dShown.viewpoint
  // In a new game from your decklist the passive opponent's cards are unknown: before any
  // are dealt, their area is only their name.
  const passive = newGame ? passiveOpponent(record) : null
  const onlyNamed = passive !== null && state && nothingDealt(state, passive) ? passive : null

  // By hand sets up the board the line shown starts with (docs/adding-plays.md, "By hand"): open and placing
  // when one opens. Never on a line of a goal's tree, which is its own record.
  const [byHandOpen, setByHandOpen] = useState(board)
  const [toolPicked, setToolPicked] = useState<{ tool: ByHandTool; at: NoteAt } | null>(
    board ? { tool: { tool: 'place' }, at: boardNode } : null,
  )
  // Why a tap changed nothing, or what it did that the board doesn't show, until the next tap, tool or
  // move.
  const [tapSaid, setTapSaid] = useState<{ at: NoteAt; text: string } | null>(null)
  const setTool = (t: ByHandTool | null) => {
    setTapSaid(null)
    setToolPicked(t && { tool: t, at: mNode })
  }
  /** The same from any position of the board's line: By hand works on the board itself. */
  const setBoardTool = (t: ByHandTool | null) => {
    setTapSaid(null)
    setToolPicked(t && { tool: t, at: boardNode })
    // The board is the first action of its line.
    if (mNode !== boardNode) setPos(1)
  }
  // A card picked up is one of the position's: it's held only there.
  const replayNow = useMemo<Replay>(
    () => ({ record, notes: replayNotes?.notes ?? [], goals: goalBook.goals }),
    [record, replayNotes?.notes, goalBook.goals],
  )
  // The Replay with nothing played on the board yet: what a change of the board is made to.
  const unplayed = useMemo(
    () => (boardNode === null ? replayNow : withoutAfter(replayNow, boardNode)),
    [replayNow, boardNode],
  )
  const bare = unplayed.record
  const playedOnBoard = bare !== record
  // The cards placed on it, while its own position is shown.
  const placed = useMemo(
    () => (boardNode === null ? null : solver.placedCards(bare, boardNode)),
    [boardNode, bare, solver],
  )
  const placing = placed !== null && mNode === boardNode ? placed : null
  const tool: ByHandTool | null =
    !toolPicked || !placing
      ? null
      : toolPicked.tool.tool === 'move' && toolPicked.at !== mNode
        ? { tool: 'move', held: null }
        : toolPicked.tool
  const [spot, setSpot] = useState<Spot | null>(null)
  const openSpot = (s: Spot | null) => {
    setTapSaid(null)
    setSpot(s)
  }
  /** Which card a fact of the board is about, while it is asked. */
  const [whichCard, setWhichCard] = useState<BoardFact | null>(null)
  /** The Replay has other nodes: a goal that went is dropped, and one whose node has another number now is
   *  asked again there, since a result's lines hold the record as it was. */
  const goalsMoved = (edited: Replay) => {
    const now = new Map(edited.goals.map((g) => [g.id, g.node]))
    for (const g of goalBook.goals) {
      if (!now.has(g.id)) dropGoal(g.id)
      else if (now.get(g.id) !== g.node) goals.forget(g.id)
    }
  }
  /** A change of the board that waits for the question: what was played on it goes. */
  const [boardAsked, setBoardAsked] = useState<GameRecord | null>(null)
  /** `edited` in place of the board. Every goal on it is asked again. */
  const putBoard = (edited: GameRecord) => {
    if (!onEdit || boardNode === null) return
    if (held) setTool({ tool: 'move', held: null })
    if (playedOnBoard) {
      goalsMoved(unplayed)
      setTip(boardNode)
    }
    for (const g of unplayed.goals) if (g.node === boardNode) goals.forget(g.id)
    onEdit({ ...unplayed, record: edited })
  }
  /** Changes the board: at once, or after the question when something was played on it. */
  const changeBoard = (edit: (board: number) => GameRecord) => {
    if (!onEdit || boardNode === null) return
    try {
      const edited = edit(boardNode)
      setTapSaid(null)
      if (playedOnBoard) setBoardAsked(edited)
      else putBoard(edited)
    } catch (e) {
      setTapSaid({ at: mNode, text: (e as Error).message })
    }
  }
  const placeCards = (cards: Placed[]) =>
    changeBoard((node) => solver.placeCards(bare, node, cards))
  const typeDeck = (cards: [string, number][], size: number) =>
    changeBoard((node) => solver.typeDeck(bare, node, cards, size))
  const stateFacts = (facts: BoardFacts) =>
    changeBoard((node) => solver.stateFacts(bare, node, facts))
  const setUpAction = boardNode === null ? null : record.nodes[boardNode].action
  const facts = setUpAction?.type === 'setUp' ? (setUpAction.facts ?? {}) : null
  const held = tool?.tool === 'move' ? tool.held : null
  // Whose Special Conditions the Conditions tool shows and changes.
  const conditionsOn =
    tool?.tool === 'conditions' ? (state?.players[tool.player].active ?? null) : null
  const byHandOn = byHandOpen && board && onEdit !== undefined && !lineView
  const changeDamage = (pokemon: number, amount: number) => {
    const mon = state && findPokemon(state, pokemon)
    if (!mon || !onEdit) return
    // Never more off than is on it, so the log says what came off.
    const change: Change =
      amount > 0
        ? { type: 'counters', pokemon, count: amount / 10 }
        : { type: 'heal', pokemon, amount: Math.min(-amount, mon.counters * 10) }
    const print = state.cards[mon.stack[mon.stack.length - 1]]?.card ?? null
    if (change.type === 'heal' && change.amount === 0)
      return setTapSaid({ at: mNode, text: `${cardName(db, print)} has no damage to take off` })
    changePokemon(change)
  }
  /** Damage or a Special Condition. */
  const changePokemon = (change: Change) =>
    changeBoard((node) => solver.changePlaced(bare, node, [change]))
  /** The Replay with this record, which has new nodes at its end: shown at the last one. */
  const showAdded = (edited: GameRecord): number => {
    setTapSaid(null)
    onEdit?.({ ...replayNow, record: edited })
    const added = edited.nodes.length - 1
    setTip(added)
    setPos(lineThrough(edited, added).indexOf(added) + 1)
    return added
  }
  /** "Set up from here": a board with the table shown, for the bottom player's turn, ready to rearrange. */
  const setUpFromHere = () => {
    if (!onEdit || mNode === null || !state) return
    let edited: GameRecord
    try {
      edited = solver.setUpFrom(record, mNode, bottom)
    } catch (e) {
      const note = `A board can’t be set up from this position: ${(e as Error).message}.`
      return show({ kind: 'list', title: 'Set up from here', sections: [{ items: [], note }] })
    }
    const added = showAdded(edited)
    setPlayOpen(false)
    setByHandOpen(true)
    setToolPicked({ tool: { tool: 'place' }, at: added })
    const placeKnown = state.players.some(({ deck }) =>
      [...deck.top, ...deck.bottom].some((id) => state.cards[id]?.card),
    )
    if (placeKnown)
      setTapSaid({
        at: added,
        text: 'Cards known on the top or bottom of a deck are only somewhere in it here',
      })
  }
  /** Puts the picked-up card down, else the tool. */
  const cancelTool = () => (held ? hold(null) : setTool(null))
  const hold = (h: Held | null) => {
    closeShown()
    setTool({ tool: 'move', held: h })
  }
  const moveCard = (taken: Taken, to: Loc) =>
    changeBoard((node) => solver.movePlaced(bare, node, taken, to))
  const pokemonName = (mon: Pokemon) =>
    cardName(db, state?.cards[mon.stack[mon.stack.length - 1]]?.card ?? null)
  const setCondition = (kind: ConditionKind, on: boolean) => {
    if (!conditionsOn) return
    const change: Change = {
      type: 'condition',
      pokemon: conditionsOn.stack[0],
      ...(on ? { add: kind } : { remove: kind }),
    }
    changePokemon(change)
  }
  /** The record with a name given or taken back at the node shown: no node is added, so the board
   *  stays there. The goals from there on are asked again: they may read the name. */
  const editNames = (edited: GameRecord) => {
    if (!onEdit || mNode === null) return
    for (const g of goalBook.goals)
      if (g.node !== null && comesAfter(record, g.node, mNode)) goals.forget(g.id)
    onEdit({ record: edited, notes: replayNotes?.notes ?? [], goals: goalBook.goals })
  }
  /** One of `ids`, which nobody can tell apart, is `print` from the position shown on. */
  const nameCard = (ids: number[], print: string) => {
    if (!state) return
    let edited: GameRecord
    try {
      edited = solver.nameCard(record, mNode ?? undefined, ids, print)
    } catch (e) {
      const problem = `Not ${cardName(db, print)}: ${(e as Error).message}`
      return setShownStack((st) =>
        st.map((s, i) => (i === st.length - 1 && s.kind !== 'closeUp' ? { ...s, problem } : s)),
      )
    }
    closeShown()
    editNames(edited)
    // The board shows only what its viewer knows.
    const seen = solver.knowledge(edited, mNode ?? undefined, view === 'all' ? 'both' : view)
    const { owner } = state.cards[ids[0]]
    const hidden = state.players[owner].prizes.includes(ids[0])
      ? !seen.players[owner].prizes.some((c) => ids.includes(c.id) && c.card)
      : view !== record.viewpoint && view !== 'all' && owner !== view
    if (hidden)
      show({
        kind: 'closeUp',
        print,
        note: 'Named. It stays face down, and out of the odds, until it’s seen.',
      })
  }
  const tapToMove = (place: Place) => {
    if (!state) return
    const does = tapped(db, state, held, place)
    if (does.do === 'hold') hold(does.held)
    else if (does.do === 'askDeck')
      setTool({ tool: 'move', held: held && { ...held, askDeck: true } })
    else if (does.do === 'move') moveCard(does.taken, does.to)
    else if (does.do === 'nothing') setTapSaid({ at: mNode, text: does.why })
    else
      show({
        kind: 'list',
        ...pickList(db, state, knowledge, does.pile, does.player, hold),
      })
  }
  // Playing on with the engine (docs/adding-plays.md, "Playing"), or setting up a board: one at a time.
  const [playOpen, setPlayOpen] = useState(false)
  const playOn = playOpen && onEdit !== undefined && !lineView
  // Seen as one player, an all-seeing record would ask for cards the board hides.
  const playBlocked =
    view === record.viewpoint ? null : 'View › Both players first: a play may ask about either'
  const playing = usePlaying({
    on: playOn && playBlocked === null,
    solver,
    record,
    node: mNode,
    state,
    cards: runCards,
    name: (p) => playerName(record.viewpoint, p),
    show: (s) => setShownStack((st) => [...st, s]),
    closeShown: () => setShownStack([]),
    onPlay: (nodes) => showAdded({ ...record, nodes: [...record.nodes, ...nodes] }),
  })
  // Naming an unknown card (docs/adding-plays.md): in a game, on a branch and playing on from a board. While a
  // board is being set up a card is placed, not named, and a play begun would be lost.
  const naming: Naming | null =
    onEdit && !lineView && mNode !== null && state && !(byHandOn && placing) && !playing.begun
      ? {
          groups: (ids) => alikeGroups(record, state, ids),
          button: (ids) => ({
            confirmed: false,
            label: 'Name it',
            onConfirm: () =>
              show(
                nameChoices(record, state, state.cards[ids[0]].owner, (print) =>
                  nameCard(ids, print),
                ),
              ),
          }),
        }
      : null
  // Undo takes back the last name given at the node shown, else the newest change or play, only while the line
  // shown holds it: never one out of sight.
  const newest = record.nodes.length - 1
  const namedHere =
    mNode !== null && record.nodes[mNode].action.changes.some((c) => c.type === 'nameCard')
  // A board set up from a position goes whole, so only while nothing on it was rearranged.
  const setUpAsItWas = useMemo(() => {
    const from = record.nodes[newest]?.setUpFrom
    if (from === undefined || !placing || boardNode !== newest) return false
    try {
      const before = { ...record, nodes: record.nodes.slice(0, newest) }
      const again = solver.setUpFrom(before, from, bottom).nodes[newest]
      return placingText(again) === placingText(record.nodes[newest])
    } catch {
      return false
    }
  }, [record, newest, placing, boardNode, bottom, solver])
  // The first node Undo deletes: a play goes whole.
  const undoFrom = setUpAsItWas ? newest : mLine.includes(newest) ? lastAdded(record) : null
  const canUndo = onEdit !== undefined && (namedHere || undoFrom !== null)
  const undo = () => {
    if (!onEdit) return
    if (namedHere) {
      try {
        const edited = solver.unnameCard(record, mNode)
        setTapSaid(null)
        editNames(edited)
      } catch (e) {
        setTapSaid({ at: mNode, text: (e as Error).message })
      }
      return
    }
    if (undoFrom === null) return
    const edited = { ...record, nodes: record.nodes.slice(0, undoFrom) }
    const kept = <T extends { node: NoteAt }>(items: T[]) =>
      items.filter((i) => i.node === null || i.node < undoFrom)
    setTapSaid(null)
    for (const g of goalBook.goals) if (g.node !== null && g.node >= undoFrom) dropGoal(g.id)
    onEdit({
      record: edited,
      notes: kept(replayNotes?.notes ?? []),
      goals: kept(goalBook.goals),
    })
    const parent = record.nodes[undoFrom].setUpFrom ?? parentOf(record, undoFrom)
    setTip(parent ?? undefined)
    setPos(parent === null ? 0 : lineThrough(edited, parent).indexOf(parent) + 1)
  }

  const canSetUp = mNode !== null && !(placing && !playedOnBoard)

  // The branch or set-up board the position is on, which can be removed whole.
  const branch = useMemo(() => branchOf(record, mNode), [record, mNode])
  const removeBranch = () => {
    if (!onEdit || branch === null) return
    const edited = withoutBranch(replayNow, branch)
    goalsMoved(edited)
    setTool(null)
    setSpot(null)
    onEdit(edited)
    const to = isSetUpBoard(record, branch)
      ? (lineThrough(edited.record).at(-1) ?? null)
      : parentOf(record, branch)
    setTip(to ?? undefined)
    setPos(to === null ? 0 : lineThrough(edited.record, to).indexOf(to) + 1)
  }
  const removeButton = onEdit && branch !== null && (
    <RemoveButton key={branch} replay={replayNow} branch={branch} onRemove={removeBranch} />
  )

  const goToNode = (node: number) => {
    setLineShown(null)
    setTip(node)
    setPos(lineThrough(shown, node).indexOf(node) + 1)
  }

  const spanIndex = spans.findIndex((s) => at >= s.from && at <= s.to)
  const prevTurn = () => {
    const s = spans[spanIndex]
    seek(at > s.from || spanIndex === 0 ? s.from : spans[spanIndex - 1].from)
  }
  const nextTurn = () => seek(spans[spanIndex + 1]?.from ?? last)

  // Analysis at the node shown (docs/replay-viewer.md, The Analysis tab): always the turn
  // player's knowledge, and off from the end of a turn to the start of the next.
  const nodeShown: NoteAt = mAt > 0 ? mLine[mAt - 1] : null
  // At node 0 of a new game or an import's setup nodes: setup goals, for the record's player
  // (Player 1 on an all-seeing record), going first or second as the record says, if it does.
  const analysisAt = useMemo(
    () => analysisFrom(solver, record, mLine, mStates, nodeShown),
    [solver, record, mLine, mStates, nodeShown],
  )
  const { state: fromState, analyst } = analysisAt
  const setup: SetupPlace | null = analysisAt.setup
  const entries = useMemo(
    () => analysisEntries(db, record, fromState, analyst),
    [db, record, fromState, analyst],
  )
  /** What a run of these rows needs, at the node shown. */
  const specOf = (goal: ReplayGoal): RunSpec | null => {
    const spec = goalRunSpec(db, solver, analysisAt, entries, goal, runCards)
    const forward = import.meta.env.DEV ? forwardCap(solverOf(goal.id), goal.horizon) : undefined
    return spec && forward ? { ...spec, job: { ...spec.job, forward } } : spec
  }
  const allGoals = goalBook.goals
  const goalsHere = allGoals.filter((g) => g.node === nodeShown)
  // A set-up board is no position to play from until your Active Pokémon is placed.
  const noActive = board && !setup && analyst !== null && !fromState?.players[analyst].active
  // Asked for goals too: with the tab closed they run all the same.
  const asksObstacles =
    analyst !== null && !noActive && !step && (analysisOpen || goalsHere.length > 0)
  const obstacles = useMemo(() => {
    if (!asksObstacles || analyst === null) return []
    try {
      return solver.obstacles(analysisAt.record, analysisAt.node, analyst, runCards)
    } catch (e) {
      console.error("What is in the way of the odds couldn't be read", e)
      return []
    }
  }, [asksObstacles, analyst, solver, analysisAt, runCards])
  const stopped = obstacles.filter((o) => o.stops)
  const canRun = analyst !== null && entries.length > 0 && !noActive && stopped.length === 0
  // A goal runs when its node is reached, once: moving away and back keeps its result.
  useEffect(() => {
    if (!canRun) return
    for (const g of goalsHere) {
      if (goals.has(g.id)) continue
      const spec = specOf(g)
      if (spec) goals.start(g.id, spec)
    }
  })
  /** A goal's rows and its custom groups (none kept when it has none). */
  const goalBody = (parts: ResolvedPart[][], groups: ReplayGroup[]) => ({
    rows: storedRows(parts),
    ...(groups.length > 0 ? { groups } : {}),
  })
  const addGoal = (parts: ResolvedPart[][], groups: ReplayGroup[], when: GoalWhen) => {
    const id = allGoals.reduce((m, g) => Math.max(m, g.id + 1), 0)
    // A new goal is kept with the thinning level the builder picked.
    goalBook.onChange([...allGoals, { id, node: nodeShown, ...goalBody(parts, groups), ...when }])
  }
  const editGoal = (id: number, parts: ResolvedPart[][], groups: ReplayGroup[], when: GoalWhen) => {
    goalBook.onChange(
      allGoals.map((g) => {
        if (g.id !== id) return g
        const { groups: _, going: _going, ...rest } = g
        return { ...rest, ...goalBody(parts, groups), ...when }
      }),
    )
    goals.forget(id)
  }
  /** A goal's thinning level, set at its node for the whole analysis: the goal reruns. */
  const thinGoal = (id: number, thinning: Thinning) => {
    goalBook.onChange(allGoals.map((g) => (g.id === id ? { ...g, thinning } : g)))
    goals.forget(id)
  }
  /** Dev only: the solver a goal is asked of; the goal reruns. */
  const chooseSolver = (id: number, choice: SolverChoice) => {
    setSolverChoices((m) => new Map(m).set(id, choice))
    goals.forget(id)
  }
  const deleteGoal = (id: number) => {
    dropGoal(id)
    goalBook.onChange(allGoals.filter((g) => g.id !== id))
  }
  const noteGoal = (id: number, text: string | null) =>
    goalBook.onChange(
      allGoals.map((g) => {
        if (g.id !== id) return g
        const { note: _, ...rest } = g
        return text === null ? rest : { ...rest, note: text }
      }),
    )
  const goalViews: GoalView[] = goalsHere.map((goal) => ({
    goal,
    words: canRun
      ? goalWords(resolveStored(entries, goal.rows, goal.groups))
      : storedWords(db, goal.rows, goal.groups),
    available: isAvailable(goal),
    run: goals.runs.get(goal.id),
  }))
  /** The turn of a node of the record, on the line shown or another. */
  const turnTextAt = (node: number) => {
    const onLine = mSteps.find((s) => s.node === node)
    if (onLine) return onLine.turnText
    try {
      const { turn, firstPlayer } = solver.fold(record, node)
      return turnLabel(turn, firstPlayer, record.viewpoint)
    } catch {
      return 'Setup'
    }
  }
  const otherGoals: OtherGoal[] = allGoals
    .filter((g) => g.node !== nodeShown && (g.node === null || g.node in record.nodes))
    .map((goal) => ({
      goal,
      label: `${goal.node === null ? 'Start' : turnTextAt(goal.node)}: ${storedWords(db, goal.rows, goal.groups)}`,
    }))
  // Goal markers and log icons: the nodes with goals.
  const goalNodes = useMemo(
    () => new Map<NoteAt, string>(allGoals.map((g) => [g.node, storedWords(db, g.rows, g.groups)])),
    [allGoals, db],
  )
  const jumpToGoal = (node: NoteAt) => {
    setLineShown(null)
    if (node === null) setPos(0)
    else goToNode(node)
  }
  /** The log's goal icon: there, with Analysis open. */
  const openGoals = (node: NoteAt) => {
    jumpToGoal(node)
    if (wide) setTabState('analysis')
    else {
      setLogOpen(false)
      setAnalysisSheet(true)
    }
  }
  const stage = useRef<HTMLDivElement>(null)
  // A place on the board pointed at from Calculate, at the position it was pointed at in.
  const [pointed, setPointed] = useState<{
    record: GameRecord
    node: NoteAt
    focus: Focus
  } | null>(null)
  const showPlace = ({ cards, deck, active }: Pointed) => {
    setAnalysisSheet(false)
    const only = (player: number | undefined) => new Set(player === undefined ? [] : [player])
    const focus = { touched: new Set(cards), decks: only(deck), actives: only(active), seen: [] }
    setPointed({ record: shown, node: mNode, focus })
  }
  // Once it is outlined, and the sheet it was picked in is gone.
  useEffect(() => {
    const there = pointed && stage.current?.querySelector<HTMLElement>('.board .hit')
    if (!there) return
    there.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
    there.focus({ preventScroll: true })
  }, [pointed])
  // Where Calculate is off: a jump to your nearest turn, or a player's on an all-seeing record.
  const ownTurns = mSpans.filter(
    (s) => s.owner !== null && (record.viewpoint === 'all' || s.owner === record.viewpoint),
  )
  const distance = (s: TurnSpan) => (mAt < s.from ? s.from - mAt : mAt > s.to ? mAt - s.to : 0)
  const nearest = ownTurns.reduce<TurnSpan | null>(
    (best, s) => (best === null || distance(s) < distance(best) ? s : best),
    null,
  )
  // What the odds can't read from the record, for the turn's analysis.
  const unstated = useMemo(() => {
    if (!analysisOpen || !canRun || setup) return []
    try {
      return solver.unstated(analysisAt.record, analysisAt.node, runCards)
    } catch (e) {
      console.error("What the record doesn't say couldn't be read", e)
      return []
    }
  }, [analysisOpen, canRun, setup, solver, analysisAt, runCards])
  const typedHere = useMemo(() => {
    if (analyst === null || !fromState || !isTyped(record, analyst)) return null
    const { cards, size } = typedDeck(fromState, analyst)
    return { named: cards.reduce((n, [, count]) => n + count, 0), size }
  }, [analyst, fromState, record])
  const obstacleViews = (list: typeof obstacles) =>
    fromState
      ? list.map((o) => obstacleView(db, fromState, (p) => playerName(record.viewpoint, p), o))
      : []
  const place: AnalysisPlace = step
    ? { kind: 'importing' }
    : noActive
      ? { kind: 'noActive' }
      : stopped.length > 0
        ? { kind: 'stopped', obstacles: obstacleViews(stopped) }
        : canRun
          ? {
              kind: 'turn',
              entries,
              setup,
              unstated,
              obstacles: obstacleViews(obstacles),
              typedDeck: typedHere,
              onFind: addGoal,
            }
          : {
              kind: 'notYourTurn',
              theirBoard: facts?.opponentsTurn === true && nearest === null,
              jump: nearest && {
                label: `Go to ${nearest.text.replace(/^Your/, 'your')}`,
                go: () => setPos(nearest.from),
              },
            }

  const onKey = (e: KeyboardEvent | globalThis.KeyboardEvent) => {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return
    const key = e.key
    if (key === 'ArrowLeft') (e.shiftKey ? prevTurn : () => seek(at - 1))()
    else if (key === 'ArrowRight') (e.shiftKey ? nextTurn : () => seek(at + 1))()
    else if (key === 'Home') seek(0)
    else if (key === 'End') seek(last)
    else if (key === 'Escape' && lineView) setLineShown(null)
    else if (key === 'Escape' && byHandOn && tool) cancelTool()
    else if (key === 'Escape' && playOn && playing.begun) playing.cancel()
    else return
    e.preventDefault()
  }
  const onKeyRef = useLatest(onKey)
  // The same keys anywhere on the page, except while typing or in a dialog. A layout effect,
  // so the keys work as soon as the page shows (a passive one could still be pending).
  useLayoutEffect(() => {
    const listener = (e: globalThis.KeyboardEvent) => {
      const t = e.target
      if (t instanceof Element && t.closest('input, textarea, select, dialog')) return
      onKeyRef.current(e)
    }
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [onKeyRef])

  const side = useCallback((p: number): Side => (p === bottom ? 'a' : 'b'), [bottom])
  const name = useCallback((p: number) => playerName(dShown.viewpoint, p), [dShown.viewpoint])
  const show = useCallback((s: Shown) => setShownStack((st) => [...st, s]), [])
  const closeShown = useCallback(() => setShownStack([]), [])

  const confirm = (pick: Pick) => {
    asking?.confirm(pick)
    setShownStack([])
  }
  // Card instances that are all on the board at the question are picked there; anything
  // else in the options panel. Decided at the question, not where you've scrubbed to.
  const atQuestion = states[last] as State | undefined
  const onBoard =
    asking !== undefined &&
    atQuestion !== undefined &&
    asking.question.options.every((o) => typeof o === 'number' && isOnBoard(atQuestion, bottom, o))
  const questionPanel: QuestionPanelSpec | undefined =
    panel ??
    (asking && !onBoard && state
      ? {
          highlight: {
            prints: asking.question.options.filter((o) => typeof o === 'string'),
          },
          content: (
            <OptionsPanel
              asking={{ ...asking, confirm }}
              printOf={(pick) =>
                typeof pick === 'string' ? pick : (state.cards[pick]?.card ?? null)
              }
            />
          ),
        }
      : undefined)
  const highlight = questionPanel?.highlight
  // As a string, so a new panel each render doesn't redo the fold.
  const highlightKey =
    highlight === undefined ? null : highlight === 'prizes' ? 'prizes' : highlight.prints.join('\n')
  // What the board outlines at the question, when it can: the cards in question.
  const lastSeen = steps.at(-1)?.focus.seen
  const questionFocus = useMemo((): Focus | null => {
    if (highlightKey === null || !atQuestion) return null
    // A print question: the cards shown as a question mark, where the action put them.
    if (asked.length > 0)
      return {
        touched: new Set(asked),
        decks: new Set(),
        seen: (lastSeen ?? []).filter((s) => s.id !== null && asked.includes(s.id)),
      }
    if (highlightKey === 'prizes')
      return { touched: new Set(atQuestion.players[bottom].prizes), decks: new Set(), seen: [] }
    if (stopAt === undefined || !shown.nodes[stopAt]) return null
    try {
      const prints = highlightKey.split('\n')
      const after = solver.fold(shown, stopAt)
      const focus = focusOf(shown.nodes[stopAt].action, atQuestion, after)
      // Only the copies whose print is asked about, unless the record can't tell them apart.
      const ids = [...focus.touched].filter((id) => {
        const print = after.cards[id]?.card
        return print != null && prints.includes(print)
      })
      if (ids.length === 0) return { ...focus, seen: [] }
      // A card still in the deck (drawn or searched by this action): its deck.
      const decks = new Set(
        ids.filter((id) => !atQuestion.cards[id]).map((id) => after.cards[id].owner),
      )
      return { touched: new Set(ids), decks, seen: [] }
    } catch {
      return null
    }
  }, [highlightKey, atQuestion, asked, lastSeen, bottom, stopAt, shown, solver])
  const boardPick: BoardPick | null =
    onBoard && at === last
      ? {
          options: new Set(asking.question.options as number[]),
          picked: typeof asking.picked === 'number' ? asking.picked : null,
          confirm,
        }
      : null
  const pointedHere = pointed?.record === shown && pointed.node === mNode ? pointed : null
  const ctx: ViewerValue | null = state
    ? {
        // Support marks show while Analysis is open, and only then.
        db: analysisOpen && supportDb ? supportDb : db,
        state,
        knowledge,
        abilityUsed,
        // The options' outlines are the only highlight while picking; at a question answered
        // off the board, the cards in question.
        focus: boardPick
          ? null
          : at === last && questionFocus
            ? questionFocus
            : (pointedHere?.focus ?? current?.focus ?? null),
        hitText:
          at === last && questionFocus
            ? 'in question'
            : pointedHere
              ? 'shown from Calculate'
              : 'changed by this action',
        naming,
        tap: playOn
          ? playing.tap
          : !byHandOn || !tool
            ? null
            : tool.tool === 'damage'
              ? {
                  look: 'byHand',
                  takes: (place) => place.at === 'pokemon',
                  text: () => `${amountText(tool.amount)} damage by hand`,
                  marks: () => true,
                  use: (place) => {
                    if (place.at === 'pokemon') changeDamage(place.id, tool.amount)
                  },
                  held: NONE_HELD,
                }
              : tool.tool === 'place'
                ? {
                    // The deck's list shows as usual, unless it is typed: what isn't placed is there or in the prizes.
                    look: 'byHand',
                    takes: (at) => placing !== null && spotAt(bare, state, placing, at) !== null,
                    text: () => 'choose its cards',
                    marks: () => true,
                    use: (at) => placing && openSpot(spotAt(bare, state, placing, at)),
                    held: NONE_HELD,
                  }
                : tool.tool === 'conditions'
                  ? {
                      // Only an Active Pokémon has them (rulebook, Special Conditions).
                      look: 'byHand',
                      takes: (place) => activeOwner(state, place) !== null,
                      text: () => 'its Special Conditions',
                      marks: (place) => activeOwner(state, place) !== tool.player,
                      use: (place) => {
                        const player = activeOwner(state, place)
                        if (player !== null) setTool({ tool: 'conditions', player })
                      },
                      held: new Set(conditionsOn?.stack),
                    }
                  : {
                      look: 'byHand',
                      takes: () => true,
                      text: (place) => tapText(db, held, tapped(db, state, held, place)),
                      marks: (place) => {
                        const does = held && tapped(db, state, held, place).do
                        return does === 'move' || does === 'askDeck'
                      },
                      use: tapToMove,
                      held: held ? heldIds(state, held) : NONE_HELD,
                    },
        pick: boardPick,
        side,
        name,
        show,
        closeShown,
      }
    : null

  // The goal you have open: the one whose line the board shows, else, with Analysis open, the
  // only goal at this node.
  const openGoal =
    lineShown?.goal ?? (analysisOpen && goalsHere.length === 1 ? goalsHere[0].id : null)
  const reportDialog = report.open && (
    <ReportDialog
      from={{
        at: {
          node: nodeShown,
          turn: mSteps.find((s) => s.node === nodeShown)?.turnText ?? 'Setup',
          record,
        },
        import: report.import,
        goals: allGoals.map(
          (goal) =>
            goalViews.find((v) => v.goal.id === goal.id) ?? {
              goal,
              words: storedWords(db, goal.rows, goal.groups),
              run: goals.runs.get(goal.id),
            },
        ),
        open: openGoal,
        going: setup?.going ?? null,
        db: supportDb,
        solver,
        cardSupport: String(SUPPORT_DATA_VERSION),
      }}
      onClose={report.onClose}
    />
  )
  const topBar = (
    <>
      {tools}
      {step && (
        <QuestionBanner
          step={step}
          options={
            questionPanel && {
              open: questionOpen,
              onOpen: (o) => {
                setShownStack([])
                setQuestionOpen(o)
              },
              content: questionPanel.content,
              grid: questionPanel.highlight === 'prizes',
            }
          }
          toQuestion={{
            here: !lineView && mAt === mStates.length - 1,
            go: () => {
              setLineShown(null)
              setPos(mStates.length - 1)
            },
          }}
        />
      )}
    </>
  )

  if (!state || !ctx)
    return (
      <>
        {topBar}
        {notes}
        <p className="problem error">{foldError}</p>
        {reportDialog}
      </>
    )

  const turnText = current?.turnText ?? 'Setup'
  const positionText =
    at === 0 ? `Start, of ${last} actions` : `Action ${at} of ${last}, ${turnText}`
  const result =
    state.result && (state.result.winner === null ? 'Tie' : `${name(state.result.winner)} won`)

  /** The log's Note button: there, with the note bar unfolded (on a phone the log closes to
   *  show it). */
  const openNote = (p: number) => {
    seek(p)
    setNoteOpen(true)
    setLogOpen(false)
  }
  // The note bar, at the node shown; a line from the line tree takes no note.
  const noteBar = !lineView && replayNotes && (
    <NoteBar
      node={String(nodeShown)}
      text={noteMarks.get(nodeShown) ?? null}
      open={noteOpen}
      onOpen={setNoteOpen}
      onChange={(text) => {
        const rest = replayNotes.notes.filter((n) => n.node !== nodeShown)
        replayNotes.onChange(text === null ? rest : [...rest, { node: nodeShown, text }])
      }}
    />
  )
  const logNotes = lineView || !replayNotes ? {} : { noteNodes: noteMarks, onNote: openNote }
  const lineStart =
    lineView && lineShown ? { pos: lineView.from + 1, label: lineShown.label } : undefined
  const log = (
    <Log
      steps={steps}
      at={at}
      start={start}
      onJump={seek}
      onBranch={goToNode}
      {...logNotes}
      goalNodes={lineView ? undefined : goalNodes}
      onGoals={openGoals}
      lineStart={lineStart}
    />
  )
  const treeLines: TreeLines = {
    solver,
    picks: (goal) => treePicks.get(goal) ?? new Map(),
    pick: (goal, key, value) =>
      setTreePicks((m) => new Map(m).set(goal, new Map(m.get(goal)).set(key, value))),
    shown: lineShown,
    onShow: showLine,
  }
  const analysis = (
    <Analysis
      key={String(nodeShown)}
      place={place}
      goals={goalViews}
      others={otherGoals}
      supportDb={supportDb}
      onCancel={goals.cancel}
      onRerun={goals.rerun}
      onEdit={editGoal}
      onThinning={thinGoal}
      onDelete={deleteGoal}
      onNote={noteGoal}
      onJump={jumpToGoal}
      onShowPlace={showPlace}
      lines={treeLines}
      solvers={import.meta.env.DEV ? { of: solverOf, onChange: chooseSolver } : undefined}
      scroll={{
        top: () => analysisScroll.current,
        onScroll: (top) => {
          analysisScroll.current = top
        },
      }}
    />
  )

  return (
    <ViewerContext.Provider value={ctx}>
      {topBar}
      {notes}
      {foldError && (
        <p className="problem error">
          Stops at action {line[states.length - 1] + 1}: {foldError}
        </p>
      )}
      {lineShown && (
        <div className="line-bar cut">
          <span>
            Line: <strong>{lineShown.label}</strong>
          </span>
          <button type="button" className="primary" onClick={() => setLineShown(null)}>
            {mNode === null || mainLine.has(mNode) ? 'Back to the main line' : 'Back to the branch'}
          </button>
        </div>
      )}
      <div className={wide ? 'replay-body horizontal' : 'replay-body vertical'}>
        <div className="replay-stage" ref={stage}>
          <div className="board-wrap">
            {byHandOn && (
              <ByHandBar
                tool={tool}
                heldName={
                  conditionsOn
                    ? `${pokemonName(conditionsOn)} (${name(tool?.tool === 'conditions' ? tool.player : 0)})`
                    : held && cardName(db, held.print)
                }
                said={tapSaid?.at === mNode ? tapSaid.text : null}
                away={!placing}
                onCancel={cancelTool}
              />
            )}
            {playOn && (
              <PlayBar playing={playing} db={db} state={state} name={name} blocked={playBlocked} />
            )}
            {byHandOn && facts && (
              <BoardFactsRow
                facts={facts}
                nameOf={(id) => cardName(db, state?.cards[id]?.card ?? null)}
                off={!placing}
                onState={stateFacts}
                onPick={setWhichCard}
              />
            )}
            {noteBar}
            <Board
              adding={playOn ? 'play' : byHandOn ? 'byHand' : null}
              bottom={bottom}
              onlyNamed={onlyNamed}
              caption={
                <Caption
                  step={current}
                  start={
                    newGame
                      ? 'New game from your decklist.'
                      : board
                        ? 'Nothing placed yet.'
                        : 'Start of the game: both decks shuffled.'
                  }
                />
              }
            />
          </div>
          {playOn && (
            <PlayPanel
              playing={playing}
              db={db}
              blocked={playBlocked !== null}
              onLook={(id) => {
                const top = findPokemon(state, id)?.stack.at(-1)
                show({
                  kind: 'closeUp',
                  print: top === undefined ? null : (state.cards[top]?.card ?? null),
                })
              }}
              onUndo={canUndo ? undo : undefined}
              remove={removeButton}
              onSetUp={canSetUp ? setUpFromHere : undefined}
            />
          )}
          {byHandOn && (
            <ByHandPanel
              tool={tool}
              onTool={setBoardTool}
              onMove={(to) => held && moveCard(held.taken, to)}
              onCardsOn={() =>
                state &&
                held?.taken.from === 'pokemon' &&
                show({ kind: 'list', ...cardsOn(db, state, held.taken.card, hold) })
              }
              onLook={() => held && show({ kind: 'closeUp', print: held.print })}
              active={conditionsOn}
              onCondition={setCondition}
              // The opponent's, which most conditions go on, unless only yours is there.
              conditionsFor={state?.players[1 - bottom].active ? 1 - bottom : bottom}
              onUndo={canUndo ? undo : undefined}
              remove={removeButton}
              // A full Bench leaves no room to tap. The Lost Zone isn't offered: nothing in Standard uses it.
              places={[bottom, 1 - bottom].map((player) => {
                const s: Spot = { at: 'pile', zone: 'bench', player }
                return { label: spotName(s, bottom), open: () => openSpot(s) }
              })}
            />
          )}
          <div className="replay-controls">
            <Timeline
              steps={steps}
              spans={spans}
              at={at}
              label={positionText}
              onSeek={seek}
              onKey={onKey}
              notes={lineView ? undefined : noteMarks}
              goals={lineView ? undefined : goalNodes}
              lineStart={lineStart}
              question={
                step && !lineView
                  ? { pos: mStates.length - 1, text: `Question: ${step.prompt}` }
                  : undefined
              }
            />
            <div className="replay-buttons">
              <ScrubButton
                label="Previous turn"
                keys="Shift + ←"
                shortcut="Shift+ArrowLeft"
                onClick={prevTurn}
                disabled={at === 0}
              >
                <Icon name="prevTurn" />
              </ScrubButton>
              <ScrubButton
                label="Previous action"
                keys="←"
                shortcut="ArrowLeft"
                onClick={() => seek(at - 1)}
                disabled={at === 0}
              >
                <Icon name="prev" />
              </ScrubButton>
              <ScrubButton
                label="Next action"
                keys="→"
                shortcut="ArrowRight"
                onClick={() => seek(at + 1)}
                disabled={at === last}
              >
                <Icon name="next" />
              </ScrubButton>
              <ScrubButton
                label="Next turn"
                keys="Shift + →"
                shortcut="Shift+ArrowRight"
                onClick={nextTurn}
                disabled={at === last}
              >
                <Icon name="nextTurn" />
              </ScrubButton>
              <span className="replay-position">
                <strong>{turnText}</strong>
                {result && ` · ${result}`}
                <span className="muted">
                  {' '}
                  · {at}/{last}
                </span>
              </span>
              {onEdit && !lineView && (
                <button
                  type="button"
                  className="play"
                  aria-pressed={playOpen}
                  onClick={() => {
                    setTool(null)
                    setByHandOpen(false)
                    setPlayOpen(!playOpen)
                  }}
                >
                  Play
                </button>
              )}
              {onEdit && !lineView && board && (
                <button
                  type="button"
                  className="by-hand"
                  aria-pressed={byHandOpen}
                  onClick={() => {
                    // It opens ready to place, on the board itself.
                    if (byHandOpen) setTool(null)
                    else setBoardTool({ tool: 'place' })
                    setPlayOpen(false)
                    setByHandOpen(!byHandOpen)
                  }}
                >
                  By hand
                </button>
              )}
              {/* A board nothing was played on can still change itself. */}
              {onEdit && !lineView && (!board || playedOnBoard) && (
                <button type="button" disabled={!canSetUp} onClick={setUpFromHere}>
                  Set up from here
                </button>
              )}
              {!wide && (
                <span className="sheet-buttons">
                  <button type="button" onClick={() => setLogOpen(true)}>
                    Log
                  </button>
                  <button type="button" onClick={() => setAnalysisSheet(true)}>
                    Calculate <BetaTag />
                  </button>
                </span>
              )}
            </div>
          </div>
        </div>
        {wide && (
          <section className="replay-log cut" aria-label="Log and Calculate">
            <div className="replay-tabs" role="tablist" aria-label="Log or Calculate">
              {(['log', 'analysis'] as const).map((t) => (
                <button
                  key={t}
                  type="button"
                  role="tab"
                  className="tab"
                  id={`replay-tab-${t}`}
                  aria-selected={tab === t}
                  aria-controls="replay-tab-panel"
                  onClick={() => setTab(t)}
                >
                  {t === 'log' ? (
                    'Log'
                  ) : (
                    <>
                      Calculate <BetaTag />
                    </>
                  )}
                </button>
              ))}
            </div>
            <div
              className="replay-tab-panel"
              role="tabpanel"
              id="replay-tab-panel"
              aria-labelledby={`replay-tab-${tab}`}
            >
              {tab === 'log' ? log : analysis}
            </div>
          </section>
        )}
      </div>
      {!wide && logOpen && (
        <Dialog label="Log" className="log-sheet" onClose={() => setLogOpen(false)}>
          <h2>Log</h2>
          <Log
            steps={steps}
            at={at}
            start={start}
            onJump={(p) => {
              seek(p)
              setLogOpen(false)
            }}
            onBranch={goToNode}
            {...logNotes}
            goalNodes={lineView ? undefined : goalNodes}
            onGoals={openGoals}
            lineStart={lineStart}
          />
        </Dialog>
      )}
      {!wide && analysisSheet && (
        <Dialog
          label="Calculate"
          className="log-sheet analysis-sheet"
          onClose={() => setAnalysisSheet(false)}
        >
          <h2>Calculate</h2>
          {analysis}
        </Dialog>
      )}
      {placing && spot?.at === 'deck' && byHandOn && state && (
        <TypedDeckDialog
          state={state}
          placed={placing}
          player={spot.player}
          problem={tapSaid?.text ?? null}
          onType={typeDeck}
          onClose={() => setSpot(null)}
        />
      )}
      {placing && spot && spot.at !== 'deck' && byHandOn && (
        <SetUpDialog
          record={bare}
          placed={placing}
          spot={spot}
          you={bottom}
          problem={tapSaid?.text ?? null}
          onPlace={placeCards}
          onClose={() => setSpot(null)}
        />
      )}
      {placing && facts && whichCard && byHandOn && setUpAction?.type === 'setUp' && (
        <WhichCardDialog
          fact={whichCard}
          placed={placing}
          player={setUpAction.player}
          onPick={(card) => {
            stateFacts({ ...facts, [whichCard]: { card } })
            setWhichCard(null)
          }}
          onClose={() => setWhichCard(null)}
        />
      )}
      {boardAsked && boardNode !== null && (
        <GoesQuestion
          title="Change this board?"
          yes="Change the board"
          goes={goesAfter(replayNow, boardNode)}
          onYes={() => putBoard(boardAsked)}
          onClose={() => setBoardAsked(null)}
        />
      )}
      {shownStack.map((s, i) => (
        <ShownDialog key={i} shown={s} onClose={() => setShownStack((st) => st.slice(0, i))} />
      ))}
      {reportDialog}
    </ViewerContext.Provider>
  )
}

/** Marks analysis as in beta. Seen, not read out: the tab and button keep the name "Calculate". */
function BetaTag() {
  return (
    <span className="beta-tag" aria-hidden="true">
      Beta
    </span>
  )
}

/** The last line folded: its start, its nodes and the states. A change by hand, or its Undo, folds
 *  only what's new on a long line (a state depends on nothing but the start and the nodes up to
 *  it, and a record's nodes are never changed in place). */
let lastFold: {
  start: GameRecord['start']
  line: { at: number; node: GameRecord['nodes'][number] }[]
  states: State[]
} | null = null

/** The state before any action of `nodes` (a line of `record`), then after each; stops at
 *  the first that fails. `both`: each player's projection, to show each side as its owner
 *  knew it. */
function foldLine(
  solver: Solver,
  record: GameRecord,
  nodes: number[],
  both: readonly [GameRecord, GameRecord] | null,
): { states: State[]; foldError: string | null } {
  const states: State[] = []
  const foldOf = (r: GameRecord, node?: number) =>
    node === undefined ? solver.fold({ ...r, nodes: [] }) : solver.fold(r, node)
  const stateAt = (node?: number) =>
    both ? bothPlayers(foldOf(both[0], node), foldOf(both[1], node)) : foldOf(record, node)
  if (!both && lastFold?.start === record.start) {
    const { line, states: was } = lastFold
    let same = 0
    while (
      same < Math.min(nodes.length, was.length - 1) &&
      line[same].at === nodes[same] &&
      line[same].node === record.nodes[nodes[same]]
    )
      same++
    states.push(...was.slice(0, same + 1))
  }
  let foldError: string | null = null
  try {
    if (states.length === 0) states.push(stateAt())
    for (const node of nodes.slice(states.length - 1)) states.push(stateAt(node))
  } catch (e) {
    foldError = (e as Error).message
  }
  if (!both)
    lastFold = {
      start: record.start,
      line: nodes.map((at) => ({ at, node: record.nodes[at] })),
      states: [...states],
    }
  return { states, foldError }
}

type Tab = 'log' | 'analysis'
const TAB_KEY = 'porylabs.replay.tab'

/** The wide view's last tab pick (a convenience: storage can be unavailable). */
function savedTab(): Tab | null {
  try {
    const t = localStorage.getItem(TAB_KEY)
    return t === 'log' || t === 'analysis' ? t : null
  } catch {
    return null
  }
}

function saveTab(tab: Tab) {
  try {
    localStorage.setItem(TAB_KEY, tab)
  } catch {
    // Not remembered.
  }
}

/** The card data with support and review, loaded the first time `open` turns true. */
function useSupportDb(open: boolean): CardDb | null {
  const [db, setDb] = useState<CardDb | null>(null)
  useEffect(() => {
    if (!open || db) return
    let live = true
    loadCardDbWithSupport().then(
      (d) => live && setDb(d),
      (e: unknown) => console.error('Card support data failed to load; no support marks', e),
    )
    return () => {
      live = false
    }
  }, [open, db])
  return db
}

interface QuestionPanelSpec {
  content: ReactNode
  highlight: { prints: Pick[] } | 'prizes'
}

/** The current action over the Stadium line, with any cards it only looked at or revealed. */
function Caption({ step, start }: { step: LogStep | null; start: string }) {
  const { db, show, focus } = useViewer()
  if (!step) return <p className="caption-line cut muted">{start}</p>
  return (
    <>
      <p className="caption-line cut">
        {step.actor !== null && (
          <>
            <Player player={step.actor} />:{' '}
          </>
        )}
        {step.play && (
          <>
            <PlayTag />{' '}
          </>
        )}
        {step.byHand && (
          <>
            <ByHandTag />{' '}
          </>
        )}
        <Text parts={step.text} />
      </p>
      {step.focus.seen.length > 0 && (
        <ul className="seen-strip" aria-label="Looked at or revealed">
          {step.focus.seen.map((s, i) => {
            const onBoard = s.id !== null && focus?.touched.has(s.id)
            return (
              <li key={i}>
                <button
                  type="button"
                  className={onBoard ? 'seen-card hit' : 'seen-card'}
                  aria-label={`${s.count > 1 ? `${s.count} × ` : ''}${cardName(db, s.print)}`}
                  onClick={() => show({ kind: 'closeUp', print: s.print })}
                >
                  <CardFace db={db} print={s.print} />
                  {s.count > 1 && <span className="count">×{s.count}</span>}
                </button>
              </li>
            )
          })}
        </ul>
      )}
    </>
  )
}

/** What a set-up board's node holds, with its cards numbered from its first: the record gives them their
 *  numbers by the cards it has then, which change when a branch is removed. */
function placingText(node: GameRecord['nodes'][number]): string {
  const ids = node.action.changes.flatMap((c) =>
    c.type === 'fromDeck' ? c.cards.map((card) => card.id) : [],
  )
  const first = Math.min(...ids)
  return JSON.stringify(node, (key, value: unknown) =>
    typeof value === 'number' && ['id', 'on', 'pokemon'].includes(key) ? value - first : value,
  )
}

/** Whose Active Pokémon is at this place, if one is. */
function activeOwner(state: State, place: Place): number | null {
  if (place.at !== 'pokemon') return null
  const owner = state.players.findIndex((p) => p.active?.stack.includes(place.id))
  return owner < 0 ? null : owner
}

/** Whether `node` is `from` or comes after it on some line. */
function comesAfter(record: GameRecord, node: number, from: number): boolean {
  let at: number | null = node
  while (at !== null && at > from) at = parentOf(record, at)
  return at === from
}

/** Whether all of a player's cards are still in their deck. */
function nothingDealt(state: State, player: number): boolean {
  const p = state.players[player]
  return (
    !p.active &&
    [p.hand, p.bench, p.prizes, p.discard, p.lostZone, p.pending].every((zone) => zone.length === 0)
  )
}

/** Whether a card is where the board can show it as an option: in a Pokémon in play, or in
 *  the bottom player's hand. */
function isOnBoard(state: State, bottom: number, id: number): boolean {
  return state.players.some(
    (p, i) =>
      [p.active, ...p.bench].some((mon) => mon?.stack.includes(id)) ||
      (i === bottom && p.hand.includes(id)),
  )
}

/** A Replay that couldn't be opened (an unknown /replay/<id>, a share link that can't be
 * loaded): the home page exactly, with why over it. */
function NotOpened({ why }: { why: string }) {
  usePlainPage()
  return (
    <>
      <p className="problem error">{why}</p>
      <h1>Your Replays</h1>
      <YourReplays />
    </>
  )
}
