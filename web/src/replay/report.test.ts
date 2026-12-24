// A report (docs/replay-viewer.md, "Report (M6.3)"): the one versioned JSON every Report
// dialog downloads, holding what the dialog says it attaches and nothing else.
import { describe, expect, it } from 'vitest'
import {
  goalReport,
  reportFileName,
  reportJson,
  REPORT_DRAWS,
  REPORT_GROUPS,
  reportedSolver,
  type ReportGoal,
  type ReportInput,
} from './report.ts'
import type { GameRecord, Solver } from '../game/solver.ts'
import type { SolverReport } from '../game/types/SolverReport.ts'
import type { ReplayGoal } from './replay.ts'
import type { GoalRun } from './useGoalRuns.ts'

const goal: ReplayGoal = {
  id: 3,
  node: 44,
  rows: [
    [{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }],
    [{ part: 'inHand', key: 'card:MEG-76', atLeast: 1 }],
  ],
  horizon: 'thisTurn',
  note: 'my note',
}

const record = { format: 'porylabs-game', nodes: [] } as unknown as GameRecord

const answered: ReportGoal = {
  goal,
  goalText: 'Solrock and Riolu in hand, this turn',
  run: 'done',
  answer: { odds: 0.87, line: ['Bench Meowth ex', 'Play Ultra Ball'] },
  outs: ['Riolu', 'Solrock', 'Ultra Ball'],
  notConsidered: [],
  skipped: [],
  solver: { draws: [], harmless: [] },
}

/** A goal at another node, never reached this visit: no run. */
const elsewhere: ReportGoal = {
  goal: {
    id: 5,
    node: 12,
    rows: [[{ part: 'inHand', key: 'card:MEG-76', atLeast: 1 }]],
    horizon: 'thisTurn',
  },
  goalText: 'Riolu in hand, this turn',
  run: 'notRun',
  answer: null,
  outs: [],
  notConsidered: [],
  skipped: [],
}

/** A Replay with goals at two nodes, reported at node 44 with its goal there open. */
const replay: ReportInput = {
  kind: 'bug',
  text: 'I would play Poké Pad first',
  at: { node: 44, turn: 'Your turn 4', record },
  goals: [elsewhere, answered],
  open: 1,
  site: 'abc123',
  cardSupport: '1',
}

const log = [
  'Setup',
  'Ash drew 7 cards for the opening hand.',
  '- 7 drawn cards.',
  '   • Riolu, Solrock',
  'Gary drew 7 cards for the opening hand.',
  'Ash played Riolu.',
].join('\n')

/** An import at a question: no goals, the board at the question. */
const importing: ReportInput = {
  kind: 'bug',
  text: "my prize was Switch, but it isn't offered",
  at: { node: 7, turn: 'Your turn 1', record },
  import: {
    where: 'At question 2: Which card did you play? (line 6: "Ash played Riolu.")',
    question: 'question 2',
    stop: { line: 6, text: 'Ash played Riolu.', message: 'Ash has no Riolu left.' },
    skipped: [{ line: 4, text: 'Gary waved at Ash.' }],
    log,
    deck: 'Pokémon: 1\n4 Riolu MEG 76',
    prizes: ['MEG-76'],
    played: [{ name: 'Riolu', prints: ['MEG-76'] }],
    answers: [],
  },
  goals: [],
  open: null,
  site: 'abc123',
  cardSupport: '1',
}

const parse = (input: ReportInput) => JSON.parse(reportJson(input))

describe('the report JSON', () => {
  it('from a Replay with goals at several nodes: the kind, the text, the node, every goal, the open one and the game', () => {
    expect(parse(replay)).toEqual({
      format: 'porylabs-report',
      version: 2,
      kind: 'bug',
      text: 'I would play Poké Pad first',
      node: 44,
      turn: 'Your turn 4',
      goals: [
        {
          goal: {
            node: 12,
            rows: elsewhere.goal.rows,
            horizon: 'thisTurn',
            thinning: 'noSearches',
          },
          goalText: 'Riolu in hand, this turn',
          run: 'notRun',
          answer: null,
          outs: [],
          notConsidered: [],
          skipped: [],
        },
        {
          goal: {
            node: 44,
            rows: goal.rows,
            horizon: 'thisTurn',
            // Always written, the default for a goal stored without one: the level it ran at.
            thinning: 'noSearches',
          },
          goalText: 'Solrock and Riolu in hand, this turn',
          run: 'done',
          answer: { odds: 0.87, line: ['Bench Meowth ex', 'Play Ultra Ball'] },
          outs: ['Riolu', 'Solrock', 'Ultra Ball'],
          notConsidered: [],
          skipped: [],
          solver: { draws: [], harmless: [] },
        },
      ],
      open: 1,
      record,
      site: 'abc123',
      cardSupport: '1',
    })
  })

  it('from a Replay with no goal open: every goal, open null, and nothing of the import', () => {
    const json = parse({ ...replay, open: null })
    expect(json.goals).toHaveLength(2)
    expect(json.open).toBeNull()
    expect(json).not.toHaveProperty('import')
  })

  it('carries the kind the player picked', () => {
    expect(parse({ ...replay, kind: 'suggestion' }).kind).toBe('suggestion')
    expect(parse({ ...replay, kind: 'other' }).kind).toBe('other')
  })

  it('from an import at a question: its log, where, stop and skipped lines with both usernames replaced, deck and answers', () => {
    const json = parse(importing)
    expect(json.import).toEqual({
      where: 'At question 2: Which card did you play? (line 6: "Player played Riolu.")',
      stop: { line: 6, text: 'Player played Riolu.', message: 'Player has no Riolu left.' },
      skipped: [{ line: 4, text: 'Opponent waved at Player.' }],
      log: log.replaceAll('Ash', 'Player').replaceAll('Gary', 'Opponent'),
      deck: 'Pokémon: 1\n4 Riolu MEG 76',
      prizes: ['MEG-76'],
      played: [{ name: 'Riolu', prints: ['MEG-76'] }],
      answers: [],
    })
    expect(reportJson(importing)).not.toMatch(/Ash|Gary/)
    expect(json).toMatchObject({ kind: 'bug', node: 7, turn: 'Your turn 1', goals: [], open: null })
  })

  it("from an import's intro (no board): no node, turn or game", () => {
    const json = parse({ ...importing, at: undefined })
    expect(json).not.toHaveProperty('node')
    expect(json).not.toHaveProperty('turn')
    expect(json).not.toHaveProperty('record')
    expect(json.import.deck).toBe(importing.import!.deck)
  })

  it("from a goal's failed run: the error, no answer, the solver section where it was raised", () => {
    const solver: SolverReport = {
      draws: [],
      harmless: [['MEE-5', 'TEST-2']],
      notExact: { card: 'Basic Psychic Energy', draw: 'Energy Draw 2 Pokémon' },
    }
    const run = {
      job: {},
      status: { kind: 'failed', message: 'NotExact', solver },
      cards: [],
    } as unknown as GoalRun
    const part = goalReport({
      goal,
      goalText: answered.goalText,
      run,
      db: null,
      solver: {} as Solver,
    })
    const [json] = parse({ ...replay, text: '', goals: [part], open: 0 }).goals
    expect(json).toMatchObject({ run: 'failed', answer: null, error: 'NotExact', solver })
    expect(Object.keys(json).slice(3, 5)).toEqual(['answer', 'error'])
  })

  it("names a goal's run: none this visit, or its status", () => {
    const report = (run: GoalRun | undefined) =>
      goalReport({ goal, goalText: '', run, db: null, solver: {} as Solver }).run
    expect(report(undefined)).toBe('notRun')
    expect(report({ job: {}, status: { kind: 'tooBig' }, cards: [] } as unknown as GoalRun)).toBe(
      'tooBig',
    )
    expect(
      report({ job: {}, status: { kind: 'running', since: 0 }, cards: [] } as unknown as GoalRun),
    ).toBe('running')
  })

  it('is downloaded as porylabs-report-<date>.json', () => {
    expect(reportFileName(new Date(2026, 11, 7))).toBe('porylabs-report-2026-12-07.json')
  })

  it('carries the skipped lines: card, step and reason', () => {
    const skipped = [{ card: 'Ultra Ball', step: 'its discard', reason: 'TooFewPicks' }]
    expect(parse({ ...replay, goals: [{ ...answered, skipped }] }).goals[0].skipped).toEqual(
      skipped,
    )
  })

  it("carries the solver section: each draw's groups and their sources", () => {
    const solver: SolverReport = {
      draws: [
        {
          line: ["play Lillie's Determination"],
          card: "Lillie's Determination",
          kind: 'draw',
          harmless: ['MEE-5'],
          stack: [],
          groups: [
            {
              cards: [{ count: 1, prints: ['MEG-76'] }],
              chance: 0.3,
              odds: 1,
              example: { kind: 'cards', value: ['MEG-76', 'MEE-5'] },
              source: { by: 'line', rules: ['goalHolds'] },
            },
          ],
        },
      ],
      harmless: [],
    }
    expect(parse({ ...replay, goals: [{ ...answered, solver }] }).goals[0].solver).toEqual(solver)
  })

  it('keeps the likeliest groups of a big draw and the first draws, and counts the rest', () => {
    const group = (chance: number) => ({
      cards: [],
      chance,
      odds: 0,
      example: { kind: 'cards' as const, value: [] },
      source: { by: 'ceiling' as const },
    })
    // 25 groups: the 5 least likely (chance 0.001 each) are left out.
    const groups = [
      ...Array.from({ length: 5 }, () => group(0.001)),
      ...Array.from({ length: 20 }, () => group(0.04975)),
    ]
    const draw = { line: [], card: 'Judge', kind: 'draw' as const, harmless: [], stack: [], groups }
    const solver: SolverReport = {
      draws: Array.from({ length: REPORT_DRAWS + 2 }, () => draw),
      harmless: [],
    }
    const reported = reportedSolver(solver)
    expect(reported.draws).toHaveLength(REPORT_DRAWS)
    expect(reported.drawsLeft).toBe(2)
    expect(reported.draws[0].groups).toHaveLength(REPORT_GROUPS)
    expect(reported.draws[0].groups.every((g) => g.chance === 0.04975)).toBe(true)
    expect(reported.draws[0].groupsLeft?.count).toBe(5)
    expect(reported.draws[0].groupsLeft?.chance).toBeCloseTo(0.005)
    // A small section is carried as it is.
    const small: SolverReport = { draws: [{ ...draw, groups: groups.slice(0, 3) }], harmless: [] }
    expect(reportedSolver(small)).toEqual(small)
  })

  it('has no solver section when the run gave none (too big)', () => {
    const [json] = parse({
      ...replay,
      goals: [{ ...answered, answer: null, solver: undefined }],
    }).goals
    expect(json).not.toHaveProperty('solver')
    expect(json.answer).toBeNull()
  })

  it('stores a goal as the Replay does: no id, no note, the node kept', () => {
    const [, { goal: stored }] = parse(replay).goals
    expect(stored).not.toHaveProperty('id')
    expect(stored).not.toHaveProperty('note')
    expect(stored.node).toBe(44)
  })

  it('keeps groups and going when the goal has them', () => {
    const groups = [{ key: 'g1', name: 'Gongs', cards: ['card:A-1'] }]
    const [{ goal: stored }] = parse({
      ...replay,
      goals: [{ ...answered, goal: { ...goal, going: 'second', groups } }],
    }).goals
    expect(stored.going).toBe('second')
    expect(stored.groups).toEqual(groups)
  })

  it('has a null node at the start of a new game', () => {
    expect(parse({ ...replay, at: { node: null, turn: 'Setup', record } }).node).toBeNull()
  })
})
