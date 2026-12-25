// Replay files (docs/replay-viewer.md, "Getting in and out (M6.3)"): what Export writes, read
// back as Open a file reads it.
import LZString from 'lz-string'
import { describe, expect, it } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import solverOpening from '../../../solver/tests/fixtures/solver-opening.json?raw'
import lucarioLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import lucarioDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'
import { anonymizeLog, type Session } from './session.ts'
import type { ReplayGoal } from './replay.ts'
import keptV2 from './fixtures/replay-v2.porylabs.json?raw'
import keptV4 from './fixtures/replay-v4.porylabs.json?raw'
import {
  exportFileName,
  readReplayFile,
  writeReplayFile,
  type ReplayFileStep,
} from './replayFile.ts'

// A record with a branch (the solver's turn 1, with a branch).
const record = JSON.parse(solverOpening) as GameRecord

const goals: ReplayGoal[] = [
  {
    id: 0,
    node: 3,
    rows: [
      [{ part: 'inHand', key: 'group:mine', atLeast: 1 }],
      [{ part: 'canAttack', pokemon: 'Pikachu ex', attack: 'Thunder' }],
    ],
    horizon: 'thisTurn',
    groups: [{ key: 'group:mine', name: 'Mine', cards: ['card:ASC-113'] }],
    thinning: 'all',
    note: 'Why not Thunder?',
  },
  {
    id: 1,
    node: null,
    rows: [[{ part: 'energyAttached', atLeast: 2, energy: null, pokemon: 'Pikachu ex' }]],
    horizon: 'yourTurn1',
    going: 'second',
  },
]

const replay: Session = {
  kind: 'replay',
  replay: {
    record,
    notes: [
      { node: null, text: 'Before the opening hand' },
      { node: 2, text: 'A main-line note' },
    ],
    goals,
  },
}

// The log as pasted, with both usernames in it.
const pasted = lucarioLog.replaceAll('Opponent', 'MistyW').replaceAll('Player', 'AshK')

const importing: Extract<Session, { kind: 'import' }> = {
  kind: 'import',
  log: pasted,
  deck: lucarioDeck,
  prizes: ['me1-1'],
  played: [{ name: 'Ceruledge ex', prints: ['SSP-36'] }],
  answers: [{ key: { kind: 'hand', node: 3 } as never, pick: { cards: ['a'] } as never }],
  stage: 'questions',
  at: 1,
}

const game = (replay as Extract<Session, { kind: 'replay' }>).replay

describe('Replay files', () => {
  it('reads back a Replay whole: its name, record (branches included), goals and notes', () => {
    const text = writeReplayFile('Pikachu ex · Dec 17', replay)
    expect(readReplayFile(text)).toEqual({ name: 'Pikachu ex · Dec 17', session: replay })
  })

  it('is plain, versioned JSON', () => {
    const value = JSON.parse(writeReplayFile('A', replay))
    expect(value).toMatchObject({ format: 'porylabs-replay', version: 5, name: 'A' })
    // Goal ids are the page's own numbering: the file doesn't keep them.
    expect(value.goals[0].id).toBeUndefined()
  })

  it('opens a file saved before the rename to porylabs', () => {
    const value = JSON.parse(writeReplayFile('Old', replay))
    value.format = 'porytools-replay'
    value.record.format = 'porytools-game'
    const read = readReplayFile(JSON.stringify(value))
    expect(read).toMatchObject({ name: 'Old', session: { kind: 'replay' } })
  })

  it('reads back an import at its questions: the anonymized log, the deck and the answers', () => {
    const text = writeReplayFile('Importing', importing)
    expect(text).not.toContain('AshK')
    expect(text).not.toContain('MistyW')
    expect(readReplayFile(text)).toEqual({
      name: 'Importing',
      session: { ...importing, log: anonymizeLog(pasted) },
    })
  })

  it('keeps the notes and goals an import carries back to its questions (Change answers)', () => {
    const changing: Session = {
      ...importing,
      notes: [{ node: 4, text: 'kept' }],
      goals: [goals[0]],
      anchors: { notes: [{ turn: 1, sig: 'x', nth: 0, same: 0 }], goals: [null] },
    }
    const read = readReplayFile(writeReplayFile('Changing', changing))
    expect(read).toEqual({
      name: 'Changing',
      session: { ...changing, log: anonymizeLog(pasted) },
    })
  })

  it('reads back a finished import: the Replay it made, and its log, deck and answers', () => {
    const done: Session = {
      ...importing,
      stage: 'done',
      at: 0,
      notes: replay.replay.notes,
      goals,
    }
    const text = writeReplayFile('Finished', done, record)
    expect(text).not.toMatch(/AshK|MistyW/)
    // The Replay it made, as any Replay file holds it.
    expect(JSON.parse(text)).toMatchObject({
      record,
      notes: replay.replay.notes,
      goals: goals.map(({ id: _id, ...g }) => g),
    })
    expect(readReplayFile(text)).toEqual({
      name: 'Finished',
      session: { ...done, log: anonymizeLog(pasted) },
    })
  })

  it('opens a finished import made before files kept its log as a plain Replay', () => {
    // Before, a finished import was written as the Replay it made, with no import.
    const value = JSON.parse(writeReplayFile('Before', replay))
    expect(value.import).toBeUndefined()
    expect(readReplayFile(JSON.stringify(value))).toEqual({ name: 'Before', session: replay })
  })

  it('opens a bare game record as a Replay with nothing else, and no name', () => {
    expect(readReplayFile(solverOpening)).toEqual({
      name: null,
      session: { kind: 'replay', replay: { record, notes: [], goals: [] } },
    })
  })

  it('refuses a file from a newer version, saying so', () => {
    const value = { ...JSON.parse(writeReplayFile('A', replay)), version: 6 }
    expect(readReplayFile(JSON.stringify(value))).toEqual({
      error: 'This Replay file is from a newer version of porylabs and can’t be opened here.',
    })
  })

  it('reads back an import the player added to, finished or while its answers change', () => {
    const { record } = game
    const added = { record, imported: 1 }
    for (const stage of ['done', 'questions'] as const) {
      const session: Session = { ...importing, stage, notes: [], goals: [], added }
      const read = readReplayFile(writeReplayFile('Added', session, record))
      expect(read).toEqual({
        name: 'Added',
        session: { ...session, log: anonymizeLog(pasted) },
      })
    }
  })

  it('refuses an import that claims more nodes than its record has', () => {
    const added = { record: game.record, imported: 1 }
    const value = JSON.parse(writeReplayFile('A', { ...importing, stage: 'done', added }))
    value.import.imported = 9999
    expect(readReplayFile(JSON.stringify(value))).toEqual({
      error: expect.stringMatching(/damaged/),
    })
  })

  it('opens the kept version 2 file: its record, goals and notes', () => {
    // The file every future version must still read: a real finished import, written by
    // version 2. Never rewrite it; a format change adds a step that brings it up.
    const read = readReplayFile(keptV2)
    if ('error' in read) throw new Error(read.error)
    expect(read.name).toBe('Grookey and Dipplin · kept v2 file')
    const session = read.session
    if (session.kind !== 'import') throw new Error('not a finished import')
    expect(session.stage).toBe('done')
    expect(session.notes).toEqual([
      { node: null, text: 'Before the opening hand' },
      { node: 4, text: 'Should I have kept Grookey back?' },
    ])
    expect(session.goals?.map((g) => [g.node, g.horizon, g.rows[0][0].part])).toEqual([
      [4, 'thisTurn', 'inHand'],
      [null, 'yourTurn1', 'inPlay'],
    ])
    // The record the import made rides beside it, as written.
    expect(JSON.parse(keptV2).record.nodes).toHaveLength(105)
  })

  it('opens the kept version 4 file: two boards with one typed deck, as they were', () => {
    const read = readReplayFile(keptV4)
    if ('error' in read) throw new Error(read.error)
    if (read.session.kind !== 'replay') throw new Error('not a Replay')
    const { record, goals, notes } = read.session.replay
    expect(record).toEqual(JSON.parse(keptV4).record)
    expect(record.start.players[0].deck).toMatchObject({ typed: true, count: 28 })
    expect(goals.map((g) => g.node)).toEqual([0, 1])
    expect(notes).toEqual([{ node: 1, text: 'The second board' }])
  })

  describe('older versions, through one step per version', () => {
    // Steps the test supplies: version 2 → 3 renames notes to remarks, 3 → 4 renames them back.
    const ran: string[] = []
    const steps: ReplayFileStep[] = [
      ({ notes, ...file }) => (ran.push('2→3'), { ...file, remarks: notes }),
      ({ remarks, ...file }) => (ran.push('3→4'), { ...file, notes: remarks }),
    ]
    const at = (version: number) =>
      JSON.stringify({ ...JSON.parse(writeReplayFile('A', replay)), version })

    it('runs each step from the file’s version up to the current one, in order', () => {
      ran.length = 0
      expect(readReplayFile(at(2), steps)).toEqual({ name: 'A', session: replay })
      expect(ran).toEqual(['2→3', '3→4'])
      ran.length = 0
      const fromThree = { ...JSON.parse(at(3)), remarks: replay.replay.notes }
      delete fromThree.notes
      expect(readReplayFile(JSON.stringify(fromThree), steps)).toEqual({
        name: 'A',
        session: replay,
      })
      expect(ran).toEqual(['3→4'])
    })

    it('runs no step for the current version, and refuses a newer one as before', () => {
      ran.length = 0
      expect(readReplayFile(at(4), steps)).toEqual({ name: 'A', session: replay })
      expect(ran).toEqual([])
      expect(readReplayFile(at(5), steps)).toEqual({
        error: 'This Replay file is from a newer version of porylabs and can’t be opened here.',
      })
      expect(ran).toEqual([])
    })
  })

  it('refuses a file that is not a Replay file, saying so', () => {
    const not = { error: 'This isn’t a porylabs Replay file.' }
    expect(readReplayFile('hello')).toEqual(not)
    expect(readReplayFile('{"format":"porylabs-feedback","version":1}')).toEqual(not)
    expect(readReplayFile('[]')).toEqual(not)
    expect(readReplayFile('')).toEqual(not)
  })

  it('no longer reads the old Replay codes', () => {
    const code = LZString.compressToEncodedURIComponent(
      JSON.stringify({ format: 'porylabs-replay', version: 1, record, notes: [], goals: [] }),
    )
    expect(readReplayFile(code)).toEqual({ error: 'This isn’t a porylabs Replay file.' })
    // Nor the code's JSON written out.
    expect(
      readReplayFile(JSON.stringify({ format: 'porylabs-replay', version: 1, record })),
    ).toEqual({ error: 'This isn’t a porylabs Replay file.' })
  })

  it('refuses a Replay file whose goals this version can’t read', () => {
    const value = JSON.parse(writeReplayFile('A', replay))
    value.goals[0].horizon = 'nextYear'
    expect(readReplayFile(JSON.stringify(value))).toEqual({
      error:
        'This Replay has goals this version of porylabs can’t read, so it can’t be opened here.',
    })
  })

  it('refuses a Replay file with no game record, or a broken import', () => {
    const value = JSON.parse(writeReplayFile('A', replay))
    delete value.record
    expect(readReplayFile(JSON.stringify(value))).toEqual({
      error: 'This Replay file is damaged: it holds no game record.',
    })
    const broken = JSON.parse(writeReplayFile('B', importing))
    broken.import.answers = 'none'
    expect(readReplayFile(JSON.stringify(broken))).toEqual({
      error: 'This Replay file is damaged: its import can’t be read.',
    })
  })

  it('names the file after the Replay, without characters a file name can’t hold', () => {
    expect(exportFileName('Dragapult ex vs Gardevoir ex · Dec 17')).toBe(
      'Dragapult ex vs Gardevoir ex · Dec 17.porylabs.json',
    )
    expect(exportFileName('a/b: c?')).toBe('a-b- c-.porylabs.json')
  })
})
