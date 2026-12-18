// Report (docs/replay-viewer.md, "Report (M6.3)"): every report button opens the one dialog,
// preset for where it was pressed; Download report saves what it says it attaches and nothing
// else. Goal runs are stubbed with a fake Worker.
import { fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { answer, fail, FakeWorker, tooBig } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalOdds } from '../game/types/GoalOdds.ts'
import type { StudyGoal } from '../replay/study.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import fleadLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import fleadDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import cardsJson from '../../public/data/cards.json?raw'
import {
  downloadReport,
  forgetSaved,
  openReplay,
  reportDialog,
  seedImport,
  seedStudy,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const record = JSON.parse(tinyDeck)
const seed = (goals: StudyGoal[]) => seedStudy({ record, notes: [], goals })

beforeEach(() => {
  forgetSaved()
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async (url: string) =>
        new Response(url.endsWith('card-support.json') ? '{"version":1,"cards":{}}' : cardsJson),
    ),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

const inHand: StudyGoal = {
  id: 0,
  node: 9,
  rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
  horizon: 'thisTurn',
  note: 'my own note',
}

/** The Study at its last node (9), with Analysis open. */
async function open() {
  openReplay()
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'End' })
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}

const goalBox = () => within(reportDialog()).getByRole('checkbox', { name: /in hand, this turn/ })

describe('Report on a Study', () => {
  beforeEach(() => {
    FakeWorker.all = []
    vi.stubGlobal('Worker', FakeWorker)
  })

  it("the menu bar's Report: the node and the game, each goal here unticked", async () => {
    seed([inHand])
    await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    const dialog = reportDialog()
    // The fixture is all-seeing, so the UI counts by player.
    expect(dialog).toHaveTextContent("The game and the node you're on (Player 1's turn 1)")
    expect(dialog).not.toHaveTextContent('usernames')
    expect(goalBox()).not.toBeChecked()
    fireEvent.change(within(dialog).getByRole('textbox', { name: 'What went wrong?' }), {
      target: { value: 'The board looks wrong' },
    })
    const { fileName, json } = await downloadReport()
    expect(fileName).toMatch(/^porytools-report-\d{4}-\d{2}-\d{2}\.json$/)
    // What the dialog said, and nothing else: no notes, no import, no goal unticked.
    expect(Object.keys(json)).toEqual([
      'format',
      'version',
      'text',
      'node',
      'turn',
      'goals',
      'record',
      'site',
      'cardSupport',
    ])
    expect(json).toMatchObject({
      format: 'porytools-report',
      version: 1,
      text: 'The board looks wrong',
      node: 9,
      turn: "Player 1's turn 1",
      goals: [],
      record,
      cardSupport: '1',
    })
  })

  it('a goal ticked in the dialog goes in with its result', async () => {
    seed([inHand])
    await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(goalBox())
    const { json } = await downloadReport()
    expect(json.goals).toHaveLength(1)
    expect(json.goals[0].answer).toEqual({ odds: 0.5, line: [] })
  })

  it("a goal card has no report button: the menu bar's Report, with the goal ticked, carries its answer", async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'odds', odds: 0.4567, notConsidered: ['MEG-131'] } as GoalOdds)
    expect(within(sheet).queryByRole('button', { name: /^Report/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(goalBox())
    fireEvent.change(within(reportDialog()).getByRole('textbox', { name: 'What went wrong?' }), {
      target: { value: 'Poké Pad first' },
    })
    const { json } = await downloadReport()
    expect(json.text).toBe('Poké Pad first')
    expect(json.goals).toEqual([
      {
        goal: { node: 9, rows: inHand.rows, horizon: 'thisTurn', thinning: 'noSearches' },
        goalText: expect.stringMatching(/in hand, this turn$/),
        answer: { odds: 0.4567, line: [] },
        outs: [],
        notConsidered: ['Ultra Ball'],
        skipped: [],
      },
    ])
  })

  it('an answer with a skipped line shows the note, and the report carries the skips', async () => {
    seed([inHand])
    const sheet = await open()
    const skip = { card: 'Ultra Ball', step: 'its discard', reason: 'TooFewPicks' }
    answer({ kind: 'odds', odds: 0.5, skipped: [skip] } as GoalOdds)
    expect(sheet).toHaveTextContent("1 line couldn't be checked: the odds may be low")
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(goalBox())
    const { json } = await downloadReport()
    expect(json.goals[0].skipped).toEqual([skip])
  })

  it('Report on "Too big for now": no answer, the widest draw in its solver section', async () => {
    seed([inHand])
    const sheet = await open()
    const tooBigReport = {
      widest: { card: "Lillie's Determination", drawn: 8, groups: 835778 },
      draws: 0,
      positions: 12,
    }
    tooBig({ draws: [], harmless: [], tooBig: tooBigReport })
    expect(within(sheet).queryByRole('button', { name: /^Report/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(goalBox())
    const { json } = await downloadReport()
    expect(json.goals[0].answer).toBeNull()
    expect(json.goals[0].solver.tooBig).toEqual(tooBigReport)
  })

  it('Report on "Already true here"', async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'alreadyTrue' } as GoalOdds)
    expect(within(sheet).queryByRole('button', { name: /^Report/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(goalBox())
    const { json } = await downloadReport()
    expect(json.goals[0].answer).toEqual({ odds: 1, line: [] })
  })

  it("a failed run has no report button: the menu bar's Report ticks its error", async () => {
    seed([inHand])
    const sheet = await open()
    fail('the engine refused a step of the line')
    expect(sheet).toHaveTextContent("Couldn't find the odds: the engine refused a step of the line")
    expect(within(sheet).queryByRole('button', { name: 'Copy error' })).toBeNull()
    expect(within(sheet).queryByRole('button', { name: /^Report/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(goalBox())
    expect(goalBox().closest('label')).toHaveTextContent('this turn, with its error')
    const { json } = await downloadReport()
    expect(json.node).toBe(9)
    expect(json.goals[0]).toMatchObject({
      goal: { node: 9, rows: inHand.rows, horizon: 'thisTurn' },
      answer: null,
      error: 'the engine refused a step of the line',
    })
  })

  it('never offers a report button on "Not available yet"', async () => {
    seed([{ ...inHand, horizon: 'nextTurn' }])
    const sheet = await open()
    expect(sheet).toHaveTextContent('Not available yet')
    expect(within(sheet).queryByRole('button', { name: /^Report/ })).toBeNull()
  })
})

// The log with usernames, as pasted from PTCG Live (the fixture's are replaced already).
const named = (log: string) => log.replaceAll('Player', 'Zed9000').replaceAll('Opponent', 'Quill77')

describe('Report on an import', () => {
  const atPrizes = (log: string) =>
    seedImport({
      kind: 'import',
      log,
      deck: fleadDeck,
      prizes: [],
      played: [],
      answers: [],
      stage: 'prizes',
      at: 0,
    })

  it("the prize panels have no report button; the menu bar's Report carries the node, the log anonymized, the deck and answers", async () => {
    atPrizes(named(fleadLog))
    openReplay()
    const prizes = await screen.findByRole('region', { name: 'Your prize cards' })
    expect(within(prizes).queryByRole('button', { name: /report a problem/i })).toBeNull()
    fireEvent.click(within(prizes).getAllByRole('button', { name: 'Unknown prize. Fill it in' })[0])
    expect(screen.queryByRole('button', { name: /report a problem/i })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    const dialog = reportDialog()
    expect(dialog).toHaveTextContent("The import's log, with both usernames replaced")
    expect(dialog).toHaveTextContent('Your decklist and your answers so far')
    expect(dialog).toHaveTextContent("The game and the node you're on")
    const { json, fileName } = await downloadReport()
    expect(fileName).toMatch(/^porytools-report-/)
    expect(json.import).toEqual({
      where: 'At the prize question',
      stop: null,
      log: fleadLog,
      deck: fleadDeck,
      prizes: [],
      played: [],
      answers: [],
    })
    expect(JSON.stringify(json)).not.toMatch(/Zed9000|Quill77/)
    expect(json.goals).toEqual([])
    expect(json.record.format).toBe('porytools-game')
  })

  it("the stop note's Report a problem: where the import stopped", async () => {
    // A line the importer can't read, early in your first turn.
    const log = named(fleadLog).replace(
      'Zed9000 played Grookey to the Bench.\n',
      'Zed9000 played Grookey to the Bench.\nZed9000 did something nobody logs.\n',
    )
    atPrizes(log)
    openReplay()
    const note = await screen.findByText(/The import stopped at line/)
    fireEvent.click(
      within(note.closest('.import-note')!).getByRole('button', { name: 'Report a problem' }),
    )
    expect(reportDialog()).toHaveTextContent('and where the import stopped')
    const { json } = await downloadReport()
    expect(json.import.stop).toMatchObject({ text: 'Player did something nobody logs.' })
    expect(JSON.stringify(json)).not.toMatch(/Zed9000|Quill77/)
  })
})
