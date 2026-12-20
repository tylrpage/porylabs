// Report (docs/replay-viewer.md, "Report (M6.3)"): every report button opens the one dialog;
// Download report saves what it says it attaches and nothing else: the kind, every goal in the
// Replay and the open one. Goal runs are stubbed with a fake Worker.
import { fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { answer, fail, FakeWorker, tooBig } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalOdds } from '../game/types/GoalOdds.ts'
import type { ReplayGoal } from '../replay/replay.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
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
  seedReplay,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const record = JSON.parse(tinyDeck)
const seed = (goals: ReplayGoal[]) => seedReplay({ record, notes: [], goals })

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

const inHand: ReplayGoal = {
  id: 0,
  node: 9,
  rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
  horizon: 'thisTurn',
  note: 'my own note',
}

/** The Replay at its last node (9), with Analysis open. */
async function open() {
  openReplay()
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'End' })
  fireEvent.click(screen.getByRole('button', { name: 'Calculate' }))
  return screen.getByRole('dialog', { name: 'Calculate' })
}

/** The same goal at node 5, never reached in these tests (they jump to the end). */
const atStart: ReplayGoal = { ...inHand, id: 1, node: 5, note: undefined }

describe('Report on a Replay', () => {
  beforeEach(() => {
    FakeWorker.all = []
    vi.stubGlobal('Worker', FakeWorker)
  })

  it("the menu bar's Report: the kind, the node and the game, every goal and the open one", async () => {
    seed([atStart, inHand])
    await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    const dialog = reportDialog()
    // The fixture is all-seeing, so the UI counts by player.
    expect(dialog).toHaveTextContent("The game and the node you're on (Player 1's turn 1)")
    expect(dialog).toHaveTextContent('Every goal in this Replay, and the one you have open')
    expect(dialog).not.toHaveTextContent('usernames')
    expect(within(dialog).queryByRole('checkbox')).toBeNull()
    expect(within(dialog).getByRole('combobox', { name: 'What kind?' })).toHaveValue('bug')
    fireEvent.change(within(dialog).getByRole('textbox', { name: 'What went wrong?' }), {
      target: { value: 'The board looks wrong' },
    })
    const { fileName, json } = await downloadReport()
    expect(fileName).toMatch(/^porylabs-report-\d{4}-\d{2}-\d{2}\.json$/)
    // What the dialog said, and nothing else: no notes, no import.
    expect(Object.keys(json)).toEqual([
      'format',
      'version',
      'kind',
      'text',
      'node',
      'turn',
      'goals',
      'open',
      'record',
      'site',
      'cardSupport',
    ])
    expect(json).toMatchObject({
      format: 'porylabs-report',
      version: 2,
      kind: 'bug',
      text: 'The board looks wrong',
      node: 9,
      turn: "Player 1's turn 1",
      // The goal at node 5 wasn't reached this visit: no run.
      goals: [
        { goal: { node: 5 }, run: 'notRun', answer: null },
        { goal: { node: 9 }, run: 'done', answer: { odds: 0.5, line: [] } },
      ],
      open: 1,
      record,
      cardSupport: '1',
    })
  })

  it('the kind picked goes in the file', async () => {
    seed([inHand])
    await open()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.change(within(reportDialog()).getByRole('combobox', { name: 'What kind?' }), {
      target: { value: 'suggestion' },
    })
    const { json } = await downloadReport()
    expect(json.kind).toBe('suggestion')
  })

  it('no goal is open when several are at this node and no line is shown', async () => {
    seed([inHand, { ...inHand, id: 2, horizon: 'nextTurn' }])
    await open()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    expect((await downloadReport()).json).toMatchObject({ open: null })
  })

  it("a goal card has no report button: the menu bar's Report carries its answer", async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'odds', odds: 0.4567, notConsidered: ['MEG-131'] } as GoalOdds)
    expect(within(sheet).queryByRole('button', { name: /^Report/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.change(within(reportDialog()).getByRole('textbox', { name: 'What went wrong?' }), {
      target: { value: 'Poké Pad first' },
    })
    const { json } = await downloadReport()
    expect(json.text).toBe('Poké Pad first')
    expect(json.goals).toEqual([
      {
        goal: { node: 9, rows: inHand.rows, horizon: 'thisTurn', thinning: 'noSearches' },
        goalText: expect.stringMatching(/in hand, this turn$/),
        run: 'done',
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
    const { json } = await downloadReport()
    expect(json.goals[0].answer).toEqual({ odds: 1, line: [] })
  })

  it("a failed run has no report button: the menu bar's Report carries its error", async () => {
    seed([inHand])
    const sheet = await open()
    fail('the engine refused a step of the line')
    expect(sheet).toHaveTextContent("Couldn't find the odds: the engine refused a step of the line")
    expect(within(sheet).queryByRole('button', { name: 'Copy error' })).toBeNull()
    expect(within(sheet).queryByRole('button', { name: /^Report/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    const { json } = await downloadReport()
    expect(json.node).toBe(9)
    expect(json.goals[0]).toMatchObject({
      goal: { node: 9, rows: inHand.rows, horizon: 'thisTurn' },
      run: 'failed',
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

/** fetch with the site's data, and POST /api/report answered by `send` (its body recorded). */
function stubSend(send: () => Promise<Response>) {
  const sent: { url: string; method?: string; body: string }[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      if (url === '/api/report') {
        sent.push({ url, method: init?.method, body: String(init?.body) })
        return send()
      }
      return new Response(
        url.endsWith('card-support.json') ? '{"version":1,"cards":{}}' : cardsJson,
      )
    }),
  )
  return sent
}

const sendButton = () => within(reportDialog()).getByRole('button', { name: 'Send report' })

describe('Send report', () => {
  beforeEach(() => {
    FakeWorker.all = []
    vi.stubGlobal('Worker', FakeWorker)
  })

  it('says what gets sent and where it is kept', async () => {
    stubSend(async () => new Response('{"id":1}', { status: 201 }))
    seed([inHand])
    await open()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    expect(reportDialog()).toHaveTextContent(
      "Send report sends what you write and these to porylabs' reports database, kept so the site's owner can fix the problem:",
    )
    expect(reportDialog()).toHaveTextContent('Nothing else is sent.')
  })

  it('posts the report, the same JSON Download report saves, and says it was sent', async () => {
    const sent = stubSend(async () => new Response('{"id":7}', { status: 201 }))
    seed([inHand])
    await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.change(within(reportDialog()).getByRole('textbox', { name: 'What went wrong?' }), {
      target: { value: 'Riolu was in the deck' },
    })
    fireEvent.click(sendButton())
    expect(await within(reportDialog()).findByText('Report sent. Thank you!')).toBeInTheDocument()
    expect(sent).toHaveLength(1)
    expect(sent[0].method).toBe('POST')
    const { json } = await downloadReport()
    expect(JSON.parse(sent[0].body)).toEqual(json)
    expect(json.text).toBe('Riolu was in the deck')
    // Sent once: the button can't send it again.
    expect(within(reportDialog()).queryByRole('button', { name: 'Send report' })).toBeNull()
  })

  it.each([
    [413, 'This report is too big to send.'],
    [429, 'Too many reports from you in the last minute.'],
    [500, "The report couldn't be sent."],
  ])('a send refused with %i says why and offers Download report', async (status, why) => {
    stubSend(async () => new Response('{}', { status }))
    seed([inHand])
    await open()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(sendButton())
    const alert = await within(reportDialog()).findByRole('alert')
    expect(alert).toHaveTextContent(why)
    expect(alert).toHaveTextContent('Download it instead and send the file to the site owner.')
    expect((await downloadReport()).json.format).toBe('porylabs-report')
  })

  it('offline: the send fails and offers Download report', async () => {
    stubSend(async () => {
      throw new TypeError('Failed to fetch')
    })
    seed([inHand])
    await open()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    fireEvent.click(sendButton())
    const alert = await within(reportDialog()).findByRole('alert')
    expect(alert).toHaveTextContent("Couldn't reach porylabs: you may be offline.")
    expect((await downloadReport()).json.format).toBe('porylabs-report')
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
    expect(dialog).toHaveTextContent(
      /The game and the node you're on \([^)]*\), and the question you're on \(the prize question\)/,
    )
    const { json, fileName } = await downloadReport()
    expect(fileName).toMatch(/^porylabs-report-/)
    expect(json.import).toEqual({
      where: 'At the prize question',
      stop: null,
      skipped: [],
      log: fleadLog,
      deck: fleadDeck,
      prizes: [],
      played: [],
      answers: [],
    })
    expect(JSON.stringify(json)).not.toMatch(/Zed9000|Quill77/)
    expect(json).toMatchObject({ kind: 'bug', goals: [], open: null })
    expect(json.record.format).toBe('porylabs-game')
  })

  it("the stop note's Report a problem: where the import stopped", async () => {
    // A line the importer can't read in place of one the game needs (the Grookey evolves
    // later), early in your first turn.
    const log = named(fleadLog).replace(
      'Zed9000 played Grookey to the Bench.\n',
      'Zed9000 did something nobody logs.\n',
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

  it('a line the game fits without is skipped with a warning, and the report lists it', async () => {
    const log = named(fleadLog).replace(
      'Zed9000 played Grookey to the Bench.\n',
      'Zed9000 played Grookey to the Bench.\nZed9000 did something nobody logs.\n',
    )
    atPrizes(log)
    openReplay()
    const note = await screen.findByText(/The import skipped line/)
    expect(note).toHaveTextContent('You did something nobody logs.')
    expect(screen.queryByText(/The import stopped at line/)).toBeNull()
    expect(within(note.closest('.import-note')!).queryByRole('button')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    expect(reportDialog()).toHaveTextContent('and the lines it skipped')
    const { json } = await downloadReport()
    expect(json.import.stop).toBeNull()
    expect(json.import.skipped).toMatchObject([{ text: 'Player did something nobody logs.' }])
  })
})
