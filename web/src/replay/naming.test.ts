import { describe, expect, it } from 'vitest'
import type { GameRecord, State } from '../game/solver.ts'
import { alikeGroups } from './naming.ts'

/** Three unknown cards in player 0's hand: two drawn together, then one. */
const draw = (...ids: number[]) => ({
  action: { changes: [{ type: 'draw', player: 0, cards: ids.map((id) => ({ id, card: null })) }] },
})
const recordSeenBy = (viewpoint: 'all' | number) =>
  ({ viewpoint, nodes: [draw(1, 2), draw(3)] }) as unknown as GameRecord
const state = {
  cards: Object.fromEntries([1, 2, 3].map((id) => [id, { owner: 0, card: null }])),
} as unknown as State

const groups = (viewpoint: 'all' | number) => alikeGroups(recordSeenBy(viewpoint), state, [1, 2, 3])

describe('the unknown cards of a hand', () => {
  it('their own player’s are told apart by when they came off the deck', () => {
    expect(groups(0)).toEqual([[1, 2], [3]])
    expect(groups('all')).toEqual([[1, 2], [3]])
  })

  it('the opponent’s are one group: nothing tells them apart', () => {
    expect(groups(1)).toEqual([[1, 2, 3]])
  })
})
