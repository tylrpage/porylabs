// The dev-only solver choice on each goal of the Analysis tab (docs/replay-viewer.md, "The
// forward search, dev only"): which solver a goal is asked of, the forward search's cap, what
// shows as it runs and when it ends, and that none of it is saved, shared, reported or on the
// live site. Runs are stubbed with a fake Worker.
import { act, cleanup, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { answer, FakeWorker, floor, forwardAnswer, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalOdds } from '../game/types/GoalOdds.ts'
import type { ReplayGoal } from '../replay/replay.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'
import {
  downloadReport,
  exportReplay,
  forgetSaved,
  openReplay,
  savedSession,
  seedReplay,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const goalAt = (id: number, horizon: ReplayGoal['horizon'] = 'thisTurn'): ReplayGoal => ({
  id,
  node: 9,
  rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
  horizon,
  thinning: 'none',
})

beforeEach(() => {
  FakeWorker.all = []
  forgetSaved()
  vi.stubGlobal('Worker', FakeWorker)
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async (url: string) =>
        new Response(url.endsWith('card-support.json') ? '{"version":1,"cards":{}}' : cardsJson),
    ),
  )
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
})

/** The page at the goals' node with Calculate open: its goal cards. */
async function open(...goals: ReplayGoal[]) {
  seedReplay({ record: JSON.parse(tinyDeck), notes: [], goals })
  openReplay()
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'End' })
  fireEvent.click(screen.getByRole('button', { name: 'Calculate' }))
  return within(screen.getByRole('dialog', { name: 'Calculate' })).getAllByRole('article')
}

const solverOf = (card: HTMLElement) => within(card).getByRole('combobox', { name: 'Solver' })
const askForward = (card: HTMLElement) =>
  fireEvent.change(solverOf(card), { target: { value: 'forward' } })
const capOf = (card: HTMLElement) =>
  within(card).getByRole('spinbutton', { name: 'Cap in seconds' })
const setCap = (card: HTMLElement, value: string) => {
  fireEvent.change(capOf(card), { target: { value } })
  fireEvent.blur(capOf(card))
}
const click = (card: HTMLElement, name: string) =>
  fireEvent.click(within(card).getByRole('button', { name }))
const caps = () => running().map((r) => r.job.forward)

const odds = (value: number, whole: boolean, toldApart: string[] = []) =>
  forwardAnswer({ kind: 'odds', odds: value, whole, positions: 12_345, toldApart })

describe('The solver choice', () => {
  it("is each goal's own: the site's solver at first, the forward search with a 20 s cap", async () => {
    const [one, two] = await open(goalAt(0), goalAt(1))
    expect(solverOf(one)).toHaveValue('site')
    expect(caps()).toEqual([undefined])
    askForward(two)
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    expect(one).toHaveTextContent('50%')
    expect(caps()).toEqual([{ seconds: 20 }])
    odds(0.6, true)
    expect(one).toHaveTextContent('50%')
    expect(two).toHaveTextContent('60%')
  })

  it('reruns the goal at a changed cap, at No cap, and by the other solver', async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    expect(caps()).toEqual([{ seconds: 20 }])
    setCap(card, '45')
    expect(caps()).toEqual([{ seconds: 45 }])
    fireEvent.click(within(card).getByRole('checkbox', { name: 'No cap' }))
    expect(caps()).toEqual([{ seconds: null }])
    fireEvent.change(solverOf(card), { target: { value: 'site' } })
    expect(caps()).toEqual([undefined])
  })

  it("keeps the last cap when what's typed is no time", async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    const [before] = running()
    for (const typed of ['', '0', '-3']) {
      setCap(card, typed)
      expect(capOf(card)).toHaveValue(20)
    }
    expect(running()[0].worker).toBe(before.worker)
  })

  it('has no thinning choice with the forward search, which never thins', async () => {
    const [card] = await open(goalAt(0))
    expect(within(card).getByRole('combobox', { name: 'Thinning' })).toBeInTheDocument()
    askForward(card)
    expect(within(card).queryByRole('combobox', { name: 'Thinning' })).toBeNull()
  })

  it("is off for a goal that isn't this turn's", async () => {
    const [card] = await open(goalAt(0, 'nextTurn'))
    expect(solverOf(card)).toBeDisabled()
    expect(solverOf(card)).toHaveValue('site')
  })

  it("doesn't pass from a deleted goal to a new one that takes its number", async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    click(card, 'Delete')
    fireEvent.click(screen.getByRole('button', { name: 'Find odds' }))
    expect(solverOf(screen.getAllByRole('article')[0])).toHaveValue('site')
    expect(caps()).toEqual([undefined])
  })
})

describe('A forward search running', () => {
  /** A run going, with the clock the test moves. */
  async function started(cap: string | null) {
    const [card] = await open(goalAt(0))
    vi.useFakeTimers()
    askForward(card)
    if (cap === null) fireEvent.click(within(card).getByRole('checkbox', { name: 'No cap' }))
    else setCap(card, cap)
    return card
  }
  const pass = (seconds: number) => act(() => void vi.advanceTimersByTime(seconds * 1000))

  it('shows the time so far, the time until the cap and the rising odds', async () => {
    const card = await started('30')
    pass(12)
    expect(card).toHaveTextContent('12s')
    expect(card).toHaveTextContent('18s until the cap')
    expect(card).not.toHaveTextContent('at least')
    floor({ odds: 0.1239, positions: 300 })
    // Rounded down: never over-claimed.
    expect(card).toHaveTextContent('at least 12.3%')
    floor({ odds: 0.31, positions: 900 })
    expect(card).toHaveTextContent('at least 31%')
    pass(25)
    expect(card).toHaveTextContent('37s')
    expect(card).toHaveTextContent('0s until the cap')
  })

  it('with no cap says the time so far and no time left', async () => {
    const card = await started(null)
    pass(75)
    floor({ odds: 0.2, positions: 300 })
    expect(card).toHaveTextContent('1m 15s')
    expect(card).toHaveTextContent('at least 20%')
    expect(card).not.toHaveTextContent(/until|left/)
  })

  it('Cancel keeps the best odds found so far, and can run again', async () => {
    const card = await started(null)
    floor({ odds: 0.2, positions: 1300 })
    pass(8)
    click(card, 'Cancel')
    expect(running()).toEqual([])
    expect(card).toHaveTextContent('Cancelled')
    expect(card).toHaveTextContent('at least 20%')
    expect(card).toHaveTextContent('1,300 positions')
    expect(card).toHaveTextContent('8s')
    click(card, 'Find odds')
    expect(caps()).toEqual([{ seconds: null }])
  })

  it('Cancel before any odds claims none', async () => {
    const card = await started(null)
    click(card, 'Cancel')
    expect(card).toHaveTextContent('Cancelled')
    expect(card).not.toHaveTextContent('%')
  })

  it('running out of memory keeps the best odds found so far', async () => {
    const card = await started(null)
    floor({ odds: 0.2, positions: 1300 })
    pass(8)
    forwardAnswer({ kind: 'outOfMemory' })
    expect(card).toHaveTextContent('Out of memory')
    expect(card).toHaveTextContent('at least 20%')
    expect(card).toHaveTextContent('1,300 positions')
  })
})

describe("A forward search's answer", () => {
  it('is the odds when whole, with the positions and the time', async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    odds(0.6, true)
    expect(card).toHaveTextContent('60%')
    expect(card).not.toHaveTextContent('at least')
    expect(card).toHaveTextContent('12,345 positions')
    expect(card).toHaveTextContent(/\d+s/)
    expect(within(card).queryByRole('alert')).toBeNull()
  })

  it('is "at least" at the cap', async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    odds(0.6, false)
    expect(card).toHaveTextContent('at least 60%')
    expect(card).toHaveTextContent('Stopped at the cap')
  })

  it('warns of cards told apart later, by name', async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    odds(0.6, true, ['ASC-113'])
    expect(within(card).getByRole('alert')).toHaveTextContent('ASC-113')
  })

  it('says when the goal already holds', async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    forwardAnswer({ kind: 'alreadyTrue' })
    expect(card).toHaveTextContent('Already true here')
  })
})

describe('Dev only', () => {
  it('is in no saved Replay, Replay file or report', async () => {
    const [card] = await open(goalAt(0))
    askForward(card)
    setCap(card, '45')
    odds(0.6, true)
    fireEvent.change(within(card).getByRole('textbox', { name: /note/i }), {
      target: { value: 'saved after' },
    })
    await vi.waitFor(async () =>
      expect((await savedSession()).replay.goals[0].note).toBe('saved after'),
    )
    const goal = { ...goalAt(0), note: 'saved after' }
    // What a share link holds is the Replay file.
    expect((await savedSession()).replay.goals).toEqual([goal])
    expect((await exportReplay()).text).not.toMatch(/forward|"seconds"/)
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    const { json } = await downloadReport()
    // A report leaves the goal's id and note out.
    const { id: _, ...reported } = goalAt(0)
    expect(json.goals).toEqual([
      expect.objectContaining({ goal: reported, run: 'notRun', answer: null }),
    ])
    expect(JSON.stringify(json.goals)).not.toMatch(/forward|"seconds"/)
  })

  it('is not on the live site', async () => {
    vi.stubEnv('DEV', false)
    const [card] = await open(goalAt(0))
    expect(within(card).queryByRole('combobox', { name: 'Solver' })).toBeNull()
    expect(within(card).getByRole('combobox', { name: 'Thinning' })).toBeInTheDocument()
    expect(caps()).toEqual([undefined])
    cleanup()
  })
})
