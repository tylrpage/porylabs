import { describe, expect, it } from 'vitest'
import { migrate, withoutLiveIds, type Session } from './session.ts'

const old = (fields: object) =>
  ({ kind: 'import', log: 'L', deck: 'D', answers: [], at: 2, ...fields }) as unknown as Session

describe('migrate', () => {
  it('opens an old save on the prize question (then first) at the first question', () => {
    expect(migrate(old({ prizes: ['MEG-130'], onPrizes: true, done: false }))).toEqual({
      kind: 'import',
      log: 'L',
      deck: 'D',
      prizes: ['MEG-130'],
      played: [],
      answers: [],
      stage: 'questions',
      at: 0,
    })
  })

  it('keeps an old save where it was, or finished', () => {
    expect(migrate(old({ onPrizes: false, done: false }))).toMatchObject({
      stage: 'questions',
      at: 2,
      prizes: [],
    })
    expect(migrate(old({ done: true }))).toMatchObject({ stage: 'done' })
    expect(migrate(old({}))).not.toHaveProperty('done')
  })

  it('opens a record saved before Replays as a Replay', () => {
    const record = { format: 'porylabs-game', version: 1, nodes: [] }
    const saved = { kind: 'record', json: JSON.stringify(record) } as unknown as Session
    expect(migrate(saved)).toEqual({ kind: 'replay', replay: { record, notes: [], goals: [] } })
  })

  it('gives a Replay saved before notes an empty list', () => {
    const record = { format: 'porylabs-game', version: 1, nodes: [] }
    const saved = { kind: 'replay', replay: { record } } as unknown as Session
    expect(migrate(saved)).toEqual({ kind: 'replay', replay: { record, notes: [], goals: [] } })
  })
})

describe('withoutLiveIds', () => {
  it('drops the Live IDs before card names and keeps other brackets', () => {
    expect(withoutLiveIds('You evolved (sv6_14) Grookey to (sv6_15) Thwackey on the Bench.')).toBe(
      'You evolved Grookey to Thwackey on the Bench.',
    )
    expect(withoutLiveIds('played (sv6-5_38) Fezandipiti ex and (me1_12_ph) Ralts (x).')).toBe(
      'played Fezandipiti ex and Ralts (x).',
    )
  })
})
