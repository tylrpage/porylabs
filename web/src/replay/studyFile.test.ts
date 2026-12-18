// Study files (docs/replay-viewer.md, "Getting in and out (M6.3)"): what Export writes, read
// back as Open a file reads it.
import LZString from 'lz-string'
import { describe, expect, it } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import solverOpening from '../../../solver/tests/fixtures/solver-opening.json?raw'
import lucarioLog from '../../../solver/tests/fixtures/live/mlucario-ceruledge.txt?raw'
import lucarioDeck from '../../../solver/tests/fixtures/live/mlucario-ceruledge.deck.txt?raw'
import { anonymizeLog, type Session } from './session.ts'
import type { StudyGoal } from './study.ts'
import { exportFileName, readStudyFile, writeStudyFile } from './studyFile.ts'

// A record with a branch (the solver's turn 1, with a branch).
const record = JSON.parse(solverOpening) as GameRecord

const goals: StudyGoal[] = [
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

const study: Session = {
  kind: 'study',
  study: {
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

describe('Study files', () => {
  it('reads back a Study whole: its name, record (branches included), goals and notes', () => {
    const text = writeStudyFile('Pikachu ex · Dec 17', study)
    expect(readStudyFile(text)).toEqual({ name: 'Pikachu ex · Dec 17', session: study })
  })

  it('is plain, versioned JSON', () => {
    const value = JSON.parse(writeStudyFile('A', study))
    expect(value).toMatchObject({ format: 'porylabs-study', version: 2, name: 'A' })
    // Goal ids are the page's own numbering: the file doesn't keep them.
    expect(value.goals[0].id).toBeUndefined()
  })

  it('opens a file saved before the rename to porylabs', () => {
    const value = JSON.parse(writeStudyFile('Old', study))
    value.format = 'porytools-study'
    value.record.format = 'porytools-game'
    const read = readStudyFile(JSON.stringify(value))
    expect(read).toMatchObject({ name: 'Old', session: { kind: 'study' } })
  })

  it('reads back an import at its questions: the anonymized log, the deck and the answers', () => {
    const text = writeStudyFile('Importing', importing)
    expect(text).not.toContain('AshK')
    expect(text).not.toContain('MistyW')
    expect(readStudyFile(text)).toEqual({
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
    const read = readStudyFile(writeStudyFile('Changing', changing))
    expect(read).toEqual({
      name: 'Changing',
      session: { ...changing, log: anonymizeLog(pasted) },
    })
  })

  it('reads back a finished import: the Study it made, and its log, deck and answers', () => {
    const done: Session = {
      ...importing,
      stage: 'done',
      at: 0,
      notes: study.study.notes,
      goals,
    }
    const text = writeStudyFile('Finished', done, record)
    expect(text).not.toMatch(/AshK|MistyW/)
    // The Study it made, as any Study file holds it.
    expect(JSON.parse(text)).toMatchObject({
      record,
      notes: study.study.notes,
      goals: goals.map(({ id: _id, ...g }) => g),
    })
    expect(readStudyFile(text)).toEqual({
      name: 'Finished',
      session: { ...done, log: anonymizeLog(pasted) },
    })
  })

  it('opens a finished import made before files kept its log as a plain Study', () => {
    // Before, a finished import was written as the Study it made, with no import.
    const value = JSON.parse(writeStudyFile('Before', study))
    expect(value.import).toBeUndefined()
    expect(readStudyFile(JSON.stringify(value))).toEqual({ name: 'Before', session: study })
  })

  it('opens a bare game record as a Study with nothing else, and no name', () => {
    expect(readStudyFile(solverOpening)).toEqual({
      name: null,
      session: { kind: 'study', study: { record, notes: [], goals: [] } },
    })
  })

  it('refuses a file from a newer version, saying so', () => {
    const value = { ...JSON.parse(writeStudyFile('A', study)), version: 3 }
    expect(readStudyFile(JSON.stringify(value))).toEqual({
      error: 'This Study file is from a newer version of porylabs and can’t be opened here.',
    })
  })

  it('refuses a file that is not a Study file, saying so', () => {
    const not = { error: 'This isn’t a porylabs Study file.' }
    expect(readStudyFile('hello')).toEqual(not)
    expect(readStudyFile('{"format":"porylabs-feedback","version":1}')).toEqual(not)
    expect(readStudyFile('[]')).toEqual(not)
    expect(readStudyFile('')).toEqual(not)
  })

  it('no longer reads the old Study codes', () => {
    const code = LZString.compressToEncodedURIComponent(
      JSON.stringify({ format: 'porylabs-study', version: 1, record, notes: [], goals: [] }),
    )
    expect(readStudyFile(code)).toEqual({ error: 'This isn’t a porylabs Study file.' })
    // Nor the code's JSON written out.
    expect(readStudyFile(JSON.stringify({ format: 'porylabs-study', version: 1, record }))).toEqual(
      { error: 'This isn’t a porylabs Study file.' },
    )
  })

  it('refuses a Study file whose goals this version can’t read', () => {
    const value = JSON.parse(writeStudyFile('A', study))
    value.goals[0].horizon = 'nextYear'
    expect(readStudyFile(JSON.stringify(value))).toEqual({
      error:
        'This Study has goals this version of porylabs can’t read, so it can’t be opened here.',
    })
  })

  it('refuses a Study file with no game record, or a broken import', () => {
    const value = JSON.parse(writeStudyFile('A', study))
    delete value.record
    expect(readStudyFile(JSON.stringify(value))).toEqual({
      error: 'This Study file is damaged: it holds no game record.',
    })
    const broken = JSON.parse(writeStudyFile('B', importing))
    broken.import.answers = 'none'
    expect(readStudyFile(JSON.stringify(broken))).toEqual({
      error: 'This Study file is damaged: its import can’t be read.',
    })
  })

  it('names the file after the Study, without characters a file name can’t hold', () => {
    expect(exportFileName('Dragapult ex vs Gardevoir ex · Dec 17')).toBe(
      'Dragapult ex vs Gardevoir ex · Dec 17.porylabs.json',
    )
    expect(exportFileName('a/b: c?')).toBe('a-b- c-.porylabs.json')
  })
})
