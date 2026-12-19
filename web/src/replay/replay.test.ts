// A Replay's goals and notes as a Replay file stores them (replayFile.ts).
import { describe, expect, it } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import { MAX_NOTE, noteGlimpse, type Replay, type ReplayGoal, thinningOf } from './replay.ts'
import { readReplayFile, writeReplayFile } from './replayFile.ts'

const record = { format: 'porylabs-game', version: 1, nodes: [] } as unknown as GameRecord
const replay: Replay = { record, notes: [], goals: [] }

const goal = (id: number, node: number | null, note?: string): ReplayGoal => ({
  id,
  node,
  rows: [[{ part: 'inHand', key: 'card:sv1-1', atLeast: 1 }]],
  horizon: 'thisTurn',
  ...(note === undefined ? {} : { note }),
})
/** A Replay file of this Replay. */
const encodeReplay = (s: Replay) => writeReplayFile('A Replay', { kind: 'replay', replay: s })
/** A Replay file read back: its Replay, or why not. */
function decodeReplay(text: string): { replay: Replay } | { error: string } {
  const read = readReplayFile(text)
  if ('error' in read) return read
  if (read.session.kind !== 'replay') throw new Error('read an import')
  return { replay: read.session.replay }
}
/** A Replay file written by hand. */
const codeOf = (body: object) =>
  JSON.stringify({ format: 'porylabs-replay', version: 2, name: 'A Replay', record, ...body })

describe('goals and notes in a Replay file', () => {
  it('refuses a newer version without reading any of it', () => {
    const future = JSON.stringify({
      format: 'porylabs-replay',
      version: 99,
      record,
      goals: [{ new: 'shape' }],
    })
    expect(decodeReplay(future)).toEqual({ error: expect.stringMatching(/newer version/) })
  })

  it('carries notes, and reads a file without notes or goals as having none', () => {
    const noted: Replay = {
      record,
      notes: [
        { node: null, text: 'Going second' },
        { node: 3, text: 'Should have kept the Switch' },
      ],
      goals: [],
    }
    expect(decodeReplay(encodeReplay(noted))).toEqual({ replay: noted })
    expect(decodeReplay(codeOf({}))).toEqual({ replay })
  })

  it('keeps only well-formed notes, within the limit', () => {
    const code = codeOf({
      notes: [
        { node: 1, text: 'x'.repeat(MAX_NOTE + 50) },
        { node: 'a', text: 'bad' },
        { text: 'nowhere' },
        7,
      ],
    })
    expect(decodeReplay(code)).toEqual({
      replay: { record, notes: [{ node: 1, text: 'x'.repeat(MAX_NOTE) }], goals: [] },
    })
  })

  it('carries goals: their rows, horizon, node and note, in order', () => {
    const goals: ReplayGoal[] = [
      goal(0, null),
      {
        id: 1,
        node: 7,
        rows: [
          [
            { part: 'inHand', key: 'card:a', atLeast: 2 },
            { part: 'inHand', key: 'card:b', atLeast: 1 },
          ],
          [{ part: 'inHand', key: 'card:c', atLeast: 1 }],
        ],
        horizon: 'thisTurn',
        note: 'Needs the Ball',
      },
    ]
    const withGoals: Replay = { record, notes: [], goals }
    expect(decodeReplay(encodeReplay(withGoals))).toEqual({ replay: withGoals })
  })

  it('carries a goal by next turn', () => {
    const goals: ReplayGoal[] = [{ ...goal(0, 4), horizon: 'nextTurn' }]
    const withGoals: Replay = { record, notes: [], goals }
    expect(decodeReplay(encodeReplay(withGoals))).toEqual({ replay: withGoals })
  })

  it('carries setup goals: by your turn 1 or 2, going first or second', () => {
    const goals: ReplayGoal[] = [
      { ...goal(0, null), horizon: 'yourTurn1', going: 'first' },
      { ...goal(1, null), horizon: 'yourTurn2', going: 'second' },
      { ...goal(2, 3), horizon: 'yourTurn2' },
    ]
    const withGoals: Replay = { record, notes: [], goals }
    expect(decodeReplay(encodeReplay(withGoals))).toEqual({ replay: withGoals })
  })

  it("carries a goal's thinning level, and a goal without one reads as the default", () => {
    const goals: ReplayGoal[] = [
      { ...goal(0, 4), thinning: 'all' },
      { ...goal(1, 4), thinning: 'none' },
      goal(2, 4),
    ]
    const withGoals: Replay = { record, notes: [], goals }
    expect(decodeReplay(encodeReplay(withGoals))).toEqual({ replay: withGoals })
    expect(goals.map(thinningOf)).toEqual(['all', 'none', 'noSearches'])
  })

  it('carries Can attack and Energy attached rows, Pokémon by name', () => {
    const goals: ReplayGoal[] = [
      {
        id: 0,
        node: 3,
        rows: [
          [{ part: 'canAttack', pokemon: 'Dragapult ex', attack: 'Phantom Dive' }],
          [
            { part: 'energyAttached', atLeast: 2, energy: 'Fire', pokemon: 'Dragapult ex' },
            { part: 'energyAttached', atLeast: 1, energy: null, pokemon: 'Drakloak' },
          ],
        ],
        horizon: 'thisTurn',
      },
    ]
    const withGoals: Replay = { record, notes: [], goals }
    expect(decodeReplay(encodeReplay(withGoals))).toEqual({ replay: withGoals })
  })

  it('carries In play rows and the custom groups saved with the goal', () => {
    const goals: ReplayGoal[] = [
      {
        id: 0,
        node: 3,
        rows: [
          [{ part: 'inPlay', key: 'custom-1', atLeast: 2, where: 'bench' }],
          [{ part: 'inPlay', key: 'card:sv1-9', atLeast: 1, where: 'inPlay' }],
        ],
        horizon: 'thisTurn',
        groups: [{ key: 'custom-1', name: 'Attackers', cards: ['sv1-1', 'sv1-2'] }],
      },
    ]
    const withGoals: Replay = { record, notes: [], goals }
    expect(decodeReplay(encodeReplay(withGoals))).toEqual({ replay: withGoals })
  })

  it('refuses In play rows and groups it cannot read whole', () => {
    const row = (part: object) => ({ node: 1, rows: [[part]], horizon: 'thisTurn' })
    const inPlay = { part: 'inPlay', key: 'card:a', atLeast: 1, where: 'inPlay' }
    const bad = [
      row({ ...inPlay, where: 'discard' }),
      row({ ...inPlay, atLeast: 0 }),
      row({ ...inPlay, key: undefined }),
      { ...row(inPlay), groups: [{ key: 'custom-1', name: 'G' }] },
      { ...row(inPlay), groups: [{ key: 'custom-1', name: 'G', cards: [3] }] },
      { ...row(inPlay), groups: 'none' },
    ]
    for (const g of bad as object[])
      expect(decodeReplay(codeOf({ goals: [g] }))).toEqual({
        error: expect.stringMatching(/goals/),
      })
  })

  it('refuses Can attack and Energy attached rows that are missing what they need', () => {
    const bad = [
      { part: 'canAttack', pokemon: 'Dragapult ex' },
      { part: 'canAttack', pokemon: 3, attack: 'Phantom Dive' },
      { part: 'energyAttached', atLeast: 0, energy: null, pokemon: 'Dreepy' },
      { part: 'energyAttached', atLeast: 1, energy: 7, pokemon: 'Dreepy' },
      { part: 'energyAttached', atLeast: 1, energy: 'Fire' },
    ]
    for (const part of bad)
      expect(
        decodeReplay(codeOf({ goals: [{ node: 1, rows: [[part]], horizon: 'thisTurn' }] })),
      ).toEqual({ error: expect.stringMatching(/goals/) })
  })

  it('numbers the goals it reads, and never saves those numbers', () => {
    const code = encodeReplay({ record, notes: [], goals: [goal(5, 1), goal(9, 2)] })
    const decoded = decodeReplay(code)
    expect('replay' in decoded && decoded.replay.goals.map((g: ReplayGoal) => g.id)).toEqual([0, 1])
    expect(JSON.parse(code).goals[0]).not.toHaveProperty('id')
  })

  it('refuses a Replay whose goals it cannot read whole, rather than half-reading them', () => {
    const unknownPart = { node: 1, rows: [[{ part: 'knockOut', name: 'X' }]], horizon: 'thisTurn' }
    const unknownHorizon = { ...goal(0, 1), horizon: 'turn3' }
    const noRows = { node: 1, horizon: 'thisTurn' }
    const oddGoing = { ...goal(0, null), horizon: 'yourTurn1', going: 'third' }
    const oddThinning = { ...goal(0, 1), thinning: 'some' }
    for (const bad of [unknownPart, unknownHorizon, noRows, oddGoing, oddThinning])
      expect(decodeReplay(codeOf({ goals: [goal(0, 1), bad] }))).toEqual({
        error: expect.stringMatching(/goals/),
      })
  })

  it('keeps a goal note within the limit and drops an empty one', () => {
    const decoded = decodeReplay(
      codeOf({
        goals: [
          { ...goal(0, 1), note: 'y'.repeat(MAX_NOTE + 9) },
          { ...goal(1, 2), note: '' },
        ],
      }),
    )
    expect('replay' in decoded && decoded.replay.goals.map((g: ReplayGoal) => g.note)).toEqual([
      'y'.repeat(MAX_NOTE),
      undefined,
    ])
  })
})

describe('noteGlimpse', () => {
  it('keeps a short note whole, on one line', () => {
    expect(noteGlimpse('Went second\n  then')).toBe('Went second then')
  })
  it('caps a long note at a word, with an ellipsis', () => {
    expect(noteGlimpse('Should have played Ultra Ball')).toBe('Should have played…')
    expect(noteGlimpse('Should have gone second')).toBe('Should have gone…')
  })
  it('cuts a word longer than the cap', () => {
    expect(noteGlimpse('x'.repeat(100))).toBe(`${'x'.repeat(20)}…`)
  })
})
