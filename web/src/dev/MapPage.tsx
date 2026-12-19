// The map page, /dev/map (docs/solver.md, "The map of ways"): open a record (a pasted Replay
// file or record, or one of the wide run's kept games), pick a node and a Pokémon X, and see
// the map's answer for "X is Active" this turn (its range, why it stopped, what it left out,
// its line, the cases it doesn't judge yet and its text dump) beside the site's solver's odds
// for the same goal. Linked from nowhere, in production too (App.tsx); plain, for
// debugging. The site's analysis doesn't use the map.
import { useEffect, useMemo, useState } from 'react'
import { loadCardDb, type CardDb } from '../cards/db.ts'
import { parseDecklist } from '../deck/parse.ts'
import { analysisCards, analysisRunner, type OddsJob } from '../game/analysis.ts'
import { lineThrough, turnPlayer } from '../game/replay.ts'
import {
  importRunner,
  loadSolver,
  type GameRecord,
  type ImportInput,
  type Solver,
  type State,
} from '../game/solver.ts'
import type { Goal } from '../game/types/Goal'
import type { GoalAnswer } from '../game/types/GoalAnswer'
import type { MapStop } from '../game/types/MapStop'
import { playerEntries } from '../replay/goals.ts'
import { readReplayFile } from '../replay/replayFile.ts'
import { runMap, type MapResult } from './map.ts'
import mlucarioCeruledgeLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import mlucarioCeruledgeDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'
import alakazamMlucarioLog from '../../../solver/tests/fixtures/live/alakazam-mlucario.txt?raw'
import alakazamMlucarioDeck from '../../../solver/tests/fixtures/live/alakazam-mlucario.deck.txt?raw'
import alakazamDragapultLog from '../../../solver/tests/fixtures/live/alakazam-dragapult.txt?raw'
import alakazamDragapultDeck from '../../../solver/tests/fixtures/live/alakazam-dragapult.deck.txt?raw'
import alakazamGengarLog from '../../../solver/tests/fixtures/live/alakazam-gengar.txt?raw'
import alakazamGengarDeck from '../../../solver/tests/fixtures/live/alakazam-gengar.deck.txt?raw'
import alakazamMirrorLog from '../../../solver/tests/fixtures/live/alakazam-mirror.txt?raw'
import alakazamMirrorDeck from '../../../solver/tests/fixtures/live/alakazam-mirror.deck.txt?raw'
import alakazamHydrappleLog from '../../../solver/tests/fixtures/live/alakazam-hydrapple.txt?raw'
import alakazamHydrappleDeck from '../../../solver/tests/fixtures/live/alakazam-hydrapple.deck.txt?raw'

/** The wide run's kept games (`solver/tests/common/wide_run.rs`, `GAMES`). */
const KEPT_GAMES: { name: string; log: string; deck: string }[] = [
  { name: 'mlucario-ceruledge', log: mlucarioCeruledgeLog, deck: mlucarioCeruledgeDeck },
  { name: 'alakazam-mlucario', log: alakazamMlucarioLog, deck: alakazamMlucarioDeck },
  { name: 'alakazam-dragapult', log: alakazamDragapultLog, deck: alakazamDragapultDeck },
  { name: 'alakazam-gengar', log: alakazamGengarLog, deck: alakazamGengarDeck },
  { name: 'alakazam-mirror', log: alakazamMirrorLog, deck: alakazamMirrorDeck },
  { name: 'alakazam-hydrapple', log: alakazamHydrappleLog, deck: alakazamHydrappleDeck },
]

/** A kept game imported as the Rust tests do (`import_log`): every open question at its
 *  current pick. */
async function importKept(
  solver: Solver,
  db: CardDb,
  game: (typeof KEPT_GAMES)[number],
): Promise<GameRecord> {
  const decklist = parseDecklist(game.deck, db).lines.map(
    (l) => [l.printId, l.count] as [string, number],
  )
  const input: ImportInput = { decklist, prizes: [], answers: [], played: [] }
  const runner = importRunner(solver)
  const first = await runner.importLive(game.log, db, input)
  const answers = first.questions.map((q) => ({ key: q.key, pick: q.current }))
  return (await runner.importLive(game.log, db, { ...input, answers })).record
}

const percent = (p: number) => `${(p * 100).toFixed(2)}%`

const STOPS: Record<MapStop, string> = {
  Explored: 'Explored: everything that could move the answer was valued',
  NotJudged: 'Not judged: everything valued, ways not judged yet keep the ceiling up',
  Width: 'Width: the range is narrower than the width asked',
  Budget: 'Budget: the position budget is spent',
}

type Run<T> =
  { status: 'running' } | { status: 'done'; value: T } | { status: 'error'; message: string }

type SiteOdds =
  { kind: 'answer'; answer: GoalAnswer } | { kind: 'tooBig' } | { kind: 'notAnsweredYet' }

export default function MapPage() {
  const [solver, setSolver] = useState<Solver | null>(null)
  const [db, setDb] = useState<CardDb | null>(null)
  const [loadError, setLoadError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    Promise.all([loadSolver(), loadCardDb()]).then(
      ([s, d]) => {
        if (!live) return
        setSolver(s)
        setDb(d)
      },
      (e: unknown) => live && setLoadError((e as Error).message),
    )
    return () => {
      live = false
    }
  }, [])

  return (
    <section>
      <h1>The map of ways (debugging)</h1>
      <p className="muted">
        “X is Active” this turn: the map’s answer beside the site’s solver. The site’s analysis
        doesn’t use the map yet.
      </p>
      {loadError ? (
        <p role="alert">{loadError}</p>
      ) : solver && db ? (
        <MapTool solver={solver} db={db} />
      ) : (
        <p className="muted">Loading…</p>
      )}
    </section>
  )
}

function MapTool({ solver, db }: { solver: Solver; db: CardDb }) {
  const [code, setCode] = useState('')
  const [kept, setKept] = useState(KEPT_GAMES[0].name)
  const [record, setRecord] = useState<GameRecord | null>(null)
  const [opening, setOpening] = useState<string | null>(null)
  const [openError, setOpenError] = useState<string | null>(null)
  // Each record opened starts a fresh question.
  const [opened, setOpened] = useState(0)

  const open = (next: GameRecord) => {
    setRecord(next)
    setOpened((n) => n + 1)
    setOpenError(null)
  }
  const openCode = () => {
    const read = readReplayFile(code)
    if ('error' in read) setOpenError(read.error)
    else if (read.session.kind !== 'replay')
      setOpenError('An import at its questions: finish it first.')
    else open(read.session.replay.record)
  }
  const openKept = () => {
    const game = KEPT_GAMES.find((g) => g.name === kept)!
    setOpening(game.name)
    importKept(solver, db, game).then(
      (r) => {
        setOpening(null)
        open(r)
      },
      (e: unknown) => {
        setOpening(null)
        setOpenError((e as Error).message)
      },
    )
  }

  return (
    <>
      <h2>Record</h2>
      <label htmlFor="map-code">A Replay file or a game record (JSON)</label>
      <textarea id="map-code" rows={3} value={code} onChange={(e) => setCode(e.target.value)} />
      <p>
        <button type="button" onClick={openCode}>
          Open
        </button>
      </p>
      <p>
        <label htmlFor="map-kept">Or a kept game </label>
        <select id="map-kept" value={kept} onChange={(e) => setKept(e.target.value)}>
          {KEPT_GAMES.map((g) => (
            <option key={g.name}>{g.name}</option>
          ))}
        </select>{' '}
        <button type="button" onClick={openKept} disabled={opening !== null}>
          Import
        </button>
        {opening && <span className="muted"> Importing {opening}…</span>}
      </p>
      {openError && <p role="alert">{openError}</p>}
      {record && <Question key={opened} solver={solver} db={db} record={record} />}
    </>
  )
}

function Question({ solver, db, record }: { solver: Solver; db: CardDb; record: GameRecord }) {
  const line = useMemo(() => lineThrough(record), [record])
  const [node, setNode] = useState<number | undefined>(line.at(-1))
  const [name, setName] = useState('')
  const [widthPoints, setWidthPoints] = useState('1')
  const [budget, setBudget] = useState('20000')
  const [map, setMap] = useState<Run<MapResult> | null>(null)
  const [site, setSite] = useState<Run<SiteOdds> | null>(null)
  const runner = useMemo(() => analysisRunner(), [])
  const [cancels, setCancels] = useState<(() => void)[]>([])
  useEffect(() => () => runner.dispose(), [runner])

  const folded = useMemo((): { state: State } | { error: string } => {
    try {
      return { state: solver.fold(record, node) }
    } catch (e) {
      return { error: (e as Error).message }
    }
  }, [solver, record, node])
  const player =
    'state' in folded && folded.state.phase === 'play' && folded.state.firstPlayer !== null
      ? turnPlayer(folded.state.turn, folded.state.firstPlayer)
      : null
  const names = useMemo(() => {
    if (!('state' in folded) || player === null) return []
    const pokemon = playerEntries(db, record, folded.state, player)
      .filter((e) => e.card.kind === 'pokemon')
      .map((e) => e.card.name)
    return [...new Set(pokemon)]
  }, [db, record, folded, player])
  const x = names.includes(name) ? name : (names[0] ?? '')

  const run = () => {
    for (const cancel of cancels) cancel()
    const goal: Goal = {
      part: 'inPlay',
      cards: { names: [x], prints: [] },
      atLeast: 1,
      place: 'active',
    }
    const job: OddsJob = {
      record: JSON.stringify(record),
      node,
      goal: JSON.stringify(goal),
      horizon: 'thisTurn',
      cards: analysisCards(db, record),
    }
    const width = Number(widthPoints) / 100
    const max = budget.trim() === '' ? undefined : Number(budget)
    setMap({ status: 'running' })
    setSite({ status: 'running' })
    const cancelMap = runMap(
      { ...job, width, max },
      (value) => setMap({ status: 'done', value }),
      (message) => setMap({ status: 'error', message }),
    )
    const cancelSite = runner.run(job, {
      onStart() {},
      onDone: (answer) => setSite({ status: 'done', value: { kind: 'answer', answer } }),
      onTooBig: () => setSite({ status: 'done', value: { kind: 'tooBig' } }),
      onNotAnsweredYet: () => setSite({ status: 'done', value: { kind: 'notAnsweredYet' } }),
      onError: (message) => setSite({ status: 'error', message }),
    })
    setCancels([cancelMap, cancelSite])
  }

  return (
    <>
      <h2>Question</h2>
      <p>
        <label htmlFor="map-node">Node </label>
        <select
          id="map-node"
          value={node ?? ''}
          onChange={(e) => setNode(e.target.value === '' ? undefined : Number(e.target.value))}
        >
          <option value="">the start</option>
          {line.map((n) => (
            <option key={n} value={n}>
              after node {n}: {record.nodes[n].action.type}
            </option>
          ))}
        </select>
      </p>
      {'error' in folded && <p role="alert">{folded.error}</p>}
      {player === null ? (
        <p className="muted">Not in a player’s turn here.</p>
      ) : (
        <>
          <p>
            <label htmlFor="map-x">Pokémon X </label>
            <select id="map-x" value={x} onChange={(e) => setName(e.target.value)}>
              {names.map((n) => (
                <option key={n}>{n}</option>
              ))}
            </select>{' '}
            is Active (Player {player + 1}’s turn)
          </p>
          <p>
            <label htmlFor="map-width">Width (points) </label>
            <input
              id="map-width"
              type="number"
              min="0"
              step="0.1"
              value={widthPoints}
              onChange={(e) => setWidthPoints(e.target.value)}
            />{' '}
            <label htmlFor="map-budget">Position budget (empty: none) </label>
            <input
              id="map-budget"
              type="number"
              min="1"
              value={budget}
              onChange={(e) => setBudget(e.target.value)}
            />
          </p>
          <p>
            <button type="button" onClick={run} disabled={x === ''}>
              Run
            </button>{' '}
            {cancels.length > 0 && (map?.status === 'running' || site?.status === 'running') && (
              <button
                type="button"
                onClick={() => {
                  for (const cancel of cancels) cancel()
                  setCancels([])
                  if (map?.status === 'running') setMap({ status: 'error', message: 'Cancelled' })
                  if (site?.status === 'running') setSite({ status: 'error', message: 'Cancelled' })
                }}
              >
                Cancel
              </button>
            )}
          </p>
        </>
      )}
      {site && <SiteView run={site} />}
      {map && <MapView run={map} />}
    </>
  )
}

function SiteView({ run }: { run: Run<SiteOdds> }) {
  let text: string
  if (run.status === 'running') text = 'Running…'
  else if (run.status === 'error') text = `Error: ${run.message}`
  else if (run.value.kind === 'tooBig') text = 'Too big'
  else if (run.value.kind === 'notAnsweredYet') text = 'Not answered yet'
  else if (run.value.answer.kind === 'alreadyTrue') text = 'Already true'
  else text = percent(run.value.answer.odds)
  return (
    <section aria-labelledby="map-site">
      <h2 id="map-site">The site’s solver</h2>
      <p>
        Odds: <output aria-label="Site odds">{text}</output>
      </p>
    </section>
  )
}

function MapView({ run }: { run: Run<MapResult> }) {
  let body
  if (run.status === 'running') body = <p>Running…</p>
  else if (run.status === 'error') body = <p role="alert">Error: {run.message}</p>
  else if (run.value.kind === 'tooBig') body = <p>Too big</p>
  else if (run.value.kind === 'notAnsweredYet') body = <p>Not answered yet</p>
  else {
    const a = run.value
    body = (
      <>
        <p>
          Range:{' '}
          <output aria-label="Range">
            {a.floor === a.ceiling
              ? percent(a.floor)
              : `${percent(a.floor)} to ${percent(a.ceiling)}`}
          </output>
          {a.alreadyTrue && ' (already true at the node)'}
        </p>
        <p>
          Stopped: <output aria-label="Stop">{STOPS[a.stop]}</output>, after {a.positions} positions
          ({a.ceilingPositions} for the groups&rsquo; own ceilings, {a.listingPositions} for the
          groups listed)
        </p>
        {a.noWay && <p>No way to: {a.noWay}</p>}
        <h3>Line</h3>
        {a.line.length ? (
          <ol aria-label="Line">
            {a.line.map((play, i) => (
              <li key={i}>{play.way}</li>
            ))}
          </ol>
        ) : (
          <p className="muted">No play.</p>
        )}
        <h3>Left out</h3>
        {a.leftOut.length ? (
          <ul aria-label="Left out">
            {a.leftOut.map((l, i) => (
              <li key={i}>
                {l.line}: {l.groups} group{l.groups === 1 ? '' : 's'}
                {l.ways ? `, ${l.ways} open way${l.ways === 1 ? '' : 's'}` : ''}
                {l.unlisted ? `, groups not listed yet (reached ${percent(l.unlisted)})` : ''},
                reached {percent(l.chance)}
              </li>
            ))}
          </ul>
        ) : (
          <p className="muted">Nothing.</p>
        )}
        <h3>Not judged yet</h3>
        {a.notJudged.length ? (
          <ul aria-label="Not judged yet">
            {a.notJudged.map((n, i) => (
              <li key={i}>{n}</li>
            ))}
          </ul>
        ) : (
          <p className="muted">Nothing.</p>
        )}
        <h3>Dump</h3>
        <pre aria-label="Dump" style={{ overflowX: 'auto', fontSize: '0.8em' }}>
          {a.dump}
        </pre>
      </>
    )
  }
  return (
    <section aria-labelledby="map-map">
      <h2 id="map-map">The map</h2>
      {body}
    </section>
  )
}
