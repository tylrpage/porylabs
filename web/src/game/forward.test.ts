// The forward search as the page runs it (forward.ts, dev only), on the real WASM: its floors as
// they rise, the cap, and what is kept when it ends early. Expected odds: docs/test-lines.md.
import { beforeAll, describe, expect, it } from 'vitest'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import {
  analysisCards,
  createAnalysisRunner,
  replyTo,
  type AnalysisMessage,
  type AnalysisReply,
  type OddsJob,
  type RunEvents,
  type WorkerLike,
} from './analysis.ts'
import { answerForward, orOutOfMemory, type Floor, type ForwardAnswer } from './forward.ts'
import { loadSolver, type GameRecord } from './solver.ts'
import wasmDataUrl from './wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import testLines from '../../../solver/tests/fixtures/test-lines.json?raw'

// Line 1 of docs/test-lines.md: 234/2365.
const KNOWN = 234 / 2365
let job: OddsJob
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
  const db = new CardDb(JSON.parse(cardsJson) as CardData)
  const lines = JSON.parse(testLines) as {
    label: string
    record: GameRecord
    node: number | null
    goal: unknown
  }[]
  const line = lines.find((l) => l.label.startsWith('test line: 1, retreat'))!
  job = {
    record: JSON.stringify(line.record),
    node: line.node ?? undefined,
    goal: JSON.stringify(line.goal),
    horizon: 'thisTurn',
    cards: analysisCards(db, line.record),
  }
})

function asked(seconds: number | null, clock?: () => number) {
  const floors: Floor[] = []
  const found = answerForward(job, { seconds }, (f) => floors.push(f), clock)
  return { floors, found }
}

describe('the forward search on the page', () => {
  it('with no cap: the odds found so far rise to the whole answer', () => {
    const { floors, found } = asked(null)
    if (found.kind !== 'odds') throw new Error(found.kind)
    expect(found).toMatchObject({ whole: true, toldApart: [] })
    expect(found.odds).toBeCloseTo(KNOWN, 9)
    expect(floors.length).toBeGreaterThan(1)
    const odds = floors.map((f) => f.odds)
    expect(odds).toEqual([...odds].sort((a, b) => a - b))
    const positions = floors.map((f) => f.positions)
    expect(positions).toEqual([...positions].sort((a, b) => a - b))
    expect(floors.at(-1)).toEqual({ odds: found.odds, positions: found.positions })
  })

  it('stops at the cap with the odds found by then', () => {
    // A clock a second further each time it's read: the cap passes part way through.
    let now = 0
    const { floors, found } = asked(3, () => (now += 1000))
    if (found.kind !== 'odds') throw new Error(found.kind)
    expect(found.whole).toBe(false)
    expect(found.odds).toBeLessThanOrEqual(KNOWN + 1e-9)
    expect(floors.at(-1)?.odds).toBe(found.odds)
    expect(found.positions).toBeLessThan((asked(null).found as { positions: number }).positions)
  })

  it("refuses a goal that isn't this turn's", () => {
    expect(() => answerForward({ ...job, horizon: 'nextTurn' }, { seconds: 1 }, () => {})).toThrow(
      "this turn's goals only",
    )
  })
})

describe('running out of memory', () => {
  const fail = () => {
    throw new Error('unreachable')
  }
  it('is an answer when an allocation failed, else the error is thrown on', () => {
    const out = () => 'out'
    expect(orOutOfMemory(fail, () => true, out)).toBe('out')
    expect(() => orOutOfMemory(fail, () => false, out)).toThrow('unreachable')
  })
})

/** The runner over one stand-in worker on the real WASM, answering when told. */
function run(theJob: OddsJob) {
  let inbox: AnalysisMessage | undefined
  let terminated = false
  const worker: WorkerLike = {
    onmessage: null,
    onerror: null,
    postMessage: (m) => (inbox = m),
    terminate: () => (terminated = true),
  }
  const seen = { floors: [] as Floor[], answer: undefined as ForwardAnswer | undefined, other: 0 }
  const other = () => void seen.other++
  const events: RunEvents = {
    onStart() {},
    onFloor: (f) => seen.floors.push(f),
    onForward: (a) => (seen.answer = a),
    onDone: other,
    onTooBig: other,
    onNotAnsweredYet: other,
    onError: other,
  }
  const cancel = createAnalysisRunner(() => worker).run(theJob, events)
  const send = (data: AnalysisReply) => worker.onmessage?.({ data })
  return { seen, cancel, send, message: () => inbox!, ended: () => terminated }
}

describe('the runner with a forward search', () => {
  it('passes the floors on, then the answer, and ends the worker', () => {
    const r = run({ ...job, forward: { seconds: null } })
    replyTo(r.message(), r.send)
    expect(r.seen.answer).toMatchObject({ kind: 'odds', whole: true })
    expect(r.seen.floors.length).toBeGreaterThan(1)
    expect(r.seen.other).toBe(0)
    expect(r.ended()).toBe(true)
  })

  it('drops floors that come after Cancel', () => {
    const r = run({ ...job, forward: { seconds: null } })
    const { id } = r.message()
    r.send({ id, floor: { odds: 0.1, positions: 300 } })
    r.cancel()
    r.send({ id, floor: { odds: 0.2, positions: 600 } })
    expect(r.seen.floors).toEqual([{ odds: 0.1, positions: 300 }])
    expect(r.ended()).toBe(true)
  })
})
