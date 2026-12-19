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
import { exportFileName, readReplayFile, writeReplayFile } from './replayFile.ts'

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

describe('Replay files', () => {
  it('reads back a Replay whole: its name, record (branches included), goals and notes', () => {
    const text = writeReplayFile('Pikachu ex · Dec 17', replay)
    expect(readReplayFile(text)).toEqual({ name: 'Pikachu ex · Dec 17', session: replay })
  })

  it('is plain, versioned JSON', () => {
    const value = JSON.parse(writeReplayFile('A', replay))
    expect(value).toMatchObject({ format: 'porylabs-replay', version: 2, name: 'A' })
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
    const value = { ...JSON.parse(writeReplayFile('A', replay)), version: 3 }
    expect(readReplayFile(JSON.stringify(value))).toEqual({
      error: 'This Replay file is from a newer version of porylabs and can’t be opened here.',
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
