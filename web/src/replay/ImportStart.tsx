// The New options: a PTCG Live log (with your decklist) to import, a board to set up from a
// decklist, a new game from a decklist (off for now: features.ts), side by side
// (docs/live-import.md, The flow; docs/replay-viewer.md, Getting in and out).
import { useEffect, useId, useMemo, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import Problems from '../components/Problems.tsx'
import { parseDecklist, type Problem } from '../deck/parse.ts'
import { DECK_SIZE, validateDeck } from '../deck/validate.ts'
import { LIVE_SAMPLES } from '../game/samples.ts'
import { importRunner, type GameRecord, type LogNeed, type Solver } from '../game/solver.ts'
import { NEW_FROM_DECKLIST } from './features.ts'
import type { Session } from './session.ts'
import { fitsLog, useReplayDecks, type ReplayDeck } from './replayDecks.ts'

const isRecordText = (text: string) => /"format"\s*:\s*"pory(labs|tools)-game"/.test(text)

export default function ImportStart({
  db,
  solver,
  onOpen,
}: {
  db: CardDb
  solver: Solver
  onOpen(session: Session): void
}) {
  const decks = useReplayDecks(db)
  return (
    <div className="import-start">
      <LiveZone db={db} solver={solver} decks={decks} onOpen={onOpen} />
      <DecklistZone
        db={db}
        title="Set up a board"
        about="Place the cards of a position, then ask for the odds of a goal this turn. With no decklist, you add only the cards that matter to your deck."
        optional
        make={(decklist) => solver.newBoard(db, decklist)}
        decks={decks}
        onOpen={onOpen}
      />
      {NEW_FROM_DECKLIST && (
        <DecklistZone
          db={db}
          title="New game from a decklist"
          about="A new game from your decklist, before the opening hand: ask how likely your setup is."
          make={(decklist) => solver.newGame(db, decklist)}
          decks={decks}
          onOpen={onOpen}
        />
      )}
    </div>
  )
}

/** New from a decklist: a Replay whose record `make` starts from it. Every Saved Replay's deck can fill
 *  the box. */
function DecklistZone({
  db,
  title,
  about,
  optional = false,
  make,
  decks,
  onOpen,
}: {
  db: CardDb
  title: string
  about: string
  /** It can start with no decklist. */
  optional?: boolean
  make(decklist: [string, number][]): GameRecord
  decks: ReplayDeck[]
  onOpen(session: Session): void
}) {
  const [deck, setDeck] = useState('')
  const [problems, setProblems] = useState<Problem[]>([])
  const id = useId()

  const open = (decklist: [string, number][]) =>
    onOpen({
      kind: 'replay',
      replay: { record: make(decklist), notes: [], goals: [] },
    })
  const start = () => {
    if (optional && deck.trim() === '') return open([])
    const parsed = parseDecklist(deck, db)
    if (parsed.lines.length === 0 && parsed.problems.length === 0)
      return setProblems([error('Paste a decklist first.')])
    const rules = parsed.entries.length > 0 ? validateDeck(parsed.entries, db) : []
    const found = [...parsed.problems, ...rules]
    setProblems(found)
    // A game needs a deck it can deal: 60 cards with a Basic Pokémon. Other rules (copies,
    // legality) are shown, and the game uses the list as written.
    const total = parsed.entries.reduce((n, e) => n + e.count, 0)
    const hasBasic = parsed.entries.some(
      (e) => e.card.kind === 'pokemon' && e.card.stage === 'Basic',
    )
    const unreadable = parsed.problems.some((p) => p.severity === 'error')
    if (unreadable || total !== DECK_SIZE || !hasBasic) return
    open(parsed.lines.map((l) => [l.printId, l.count] as [string, number]))
  }

  return (
    <section className="import-zone cut" aria-labelledby={`${id}-h`}>
      <div className="zone-head">
        <h2 id={`${id}-h`}>{title}</h2>
        <ReplayDeckSelect
          decks={decks}
          onPick={(d) => {
            setDeck(d.text)
            setProblems([])
          }}
        />
      </div>
      <p className="muted small">{about}</p>
      <textarea
        className="decklist-input"
        aria-label="Decklist"
        placeholder={
          (optional ? 'Optional. ' : '') +
          'Paste a PTCG Live or Limitless decklist\nPokémon: 12\n4 Dreepy TWM 128\n…'
        }
        value={deck}
        onChange={(e) => {
          setDeck(e.target.value)
          setProblems([])
        }}
        rows={10}
        spellCheck={false}
      />
      <Problems problems={problems} />
      <div className="zone-actions">
        <button type="button" className="primary" onClick={start}>
          Open
        </button>
      </div>
    </section>
  )
}

function LiveZone({
  db,
  solver,
  decks,
  onOpen,
}: {
  db: CardDb
  solver: Solver
  decks: ReplayDeck[]
  onOpen(session: Session): void
}) {
  const [log, setLog] = useState('')
  const [deck, setDeck] = useState('')
  const [problems, setProblems] = useState<Problem[]>([])
  const id = useId()
  const needs = useLogNeeds(log, db, solver)
  // Only the Saved Replays' decks that fit the log.
  const fitting = useMemo(
    () => (needs ? decks.filter((d) => fitsLog(needs, d.decklist, db)) : []),
    [needs, decks, db],
  )

  const start = () => {
    const found: Problem[] = []
    if (log.trim() === '') found.push(error('Paste a PTCG Live log first.'))
    else if (isRecordText(log))
      found.push(error('This is a game record: open it with Open a file on Your Replays.'))
    else if (!solver.isLiveLog(log)) found.push(error("This doesn't look like a PTCG Live log."))
    const parsed = parseDecklist(deck, db)
    found.push(...parsed.problems.filter((p) => p.severity === 'error'))
    if (parsed.lines.length === 0)
      found.push(error('Add your decklist: the import needs it to tell your cards apart.'))
    setProblems(found)
    if (found.length === 0)
      onOpen({
        kind: 'import',
        log,
        deck,
        prizes: [],
        played: [],
        answers: [],
        stage: 'intro',
        at: 0,
      })
  }

  return (
    <section className="import-zone cut" aria-labelledby={`${id}-h`}>
      <div className="zone-head">
        <h2 id={`${id}-h`}>Import from PTCG Live</h2>
        {import.meta.env.DEV && (
          <SampleSelect
            samples={LIVE_SAMPLES}
            onPick={(s) => {
              setLog(s.log)
              setDeck(s.deck)
              setProblems([])
            }}
          />
        )}
      </div>
      <p className="muted small">
        After a game, copy the log from PTCG Live and paste it here with the decklist you played.
        Questions follow for anything the log doesn&apos;t show.
      </p>
      <textarea
        className="decklist-input"
        aria-label="PTCG Live log"
        placeholder="Setup&#10;… drew 7 cards for the opening hand."
        value={log}
        onChange={(e) => setLog(e.target.value)}
        rows={10}
        spellCheck={false}
      />
      <div className="zone-label-row">
        <label className="zone-label" htmlFor={`${id}-deck`}>
          Your decklist
        </label>
        <ReplayDeckSelect
          decks={fitting}
          onPick={(d) => {
            setDeck(d.text)
            setProblems([])
          }}
        />
      </div>
      <textarea
        id={`${id}-deck`}
        className="decklist-input"
        placeholder={
          'The decklist you played, as PTCG Live exports it\nPokémon: 12\n4 Dreepy TWM 128\n…'
        }
        value={deck}
        onChange={(e) => setDeck(e.target.value)}
        rows={8}
        spellCheck={false}
      />
      <Problems problems={problems} />
      <div className="zone-actions">
        <button type="button" className="primary" onClick={start}>
          Import
        </button>
      </div>
    </section>
  )
}

/** What a decklist needs to fit this log (`Solver.logNeeds`), read off the main thread; null
 *  until it's read, or when the text isn't a PTCG Live log. */
function useLogNeeds(log: string, db: CardDb, solver: Solver): LogNeed[] | null {
  const runner = useMemo(() => importRunner(solver), [solver])
  const isLog = useMemo(() => solver.isLiveLog(log), [solver, log])
  const [read, setRead] = useState<{ log: string; needs: LogNeed[] } | null>(null)
  useEffect(() => {
    if (!isLog) return
    let live = true
    runner.logNeeds(log, db).then(
      (needs) => live && setRead({ log, needs }),
      () => live && setRead({ log, needs: [] }),
    )
    return () => {
      live = false
    }
  }, [runner, log, isLog, db])
  return isLog && read?.log === log ? read.needs : null
}

/** Use a deck from your Replays: a dropdown of Saved Replays' decks, by Replay name, most
 *  recent first. Picking one fills the decklist box (still editable), and the dropdown goes
 *  back to its label. Not shown with no decks to offer. */
function ReplayDeckSelect({
  decks,
  onPick,
}: {
  decks: ReplayDeck[]
  onPick(deck: ReplayDeck): void
}) {
  if (decks.length === 0) return null
  return (
    <select
      aria-label="Use a deck from your Replays"
      className="replay-deck-select"
      value=""
      onChange={(e) => {
        const deck = decks.find((d) => d.id === e.target.value)
        if (deck) onPick(deck)
      }}
    >
      <option value="" disabled>
        Use a deck from your Replays…
      </option>
      {decks.map((d) => (
        <option key={d.id} value={d.id}>
          {d.name}
        </option>
      ))}
    </select>
  )
}

/** A dropdown of samples: picking one loads it, and the dropdown goes back to "Sample…". */
function SampleSelect<S extends { name: string }>({
  samples,
  onPick,
}: {
  samples: S[]
  onPick(sample: S): void
}) {
  return (
    <select
      aria-label="Sample"
      value=""
      onChange={(e) => {
        const sample = samples[Number(e.target.value)]
        if (sample) onPick(sample)
      }}
    >
      <option value="" disabled>
        Sample…
      </option>
      {samples.map((s, i) => (
        <option key={s.name} value={i}>
          {s.name}
        </option>
      ))}
    </select>
  )
}

const error = (message: string): Problem => ({ severity: 'error', message })
