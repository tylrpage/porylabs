// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { spritesOfDecks } from './deckIcons.ts'

// PokéAPI's own names and numbers.
const numbers = new Map([
  ['dragapult', 887],
  ['lucario-mega', 10059],
  ['hariyama', 297],
  ['noctowl', 164],
  ['ogerpon-wellspring-mask', 10273],
  ['ogerpon-cornerstone-mask', 10275],
  ['tauros-paldea-combat-breed', 10250],
])

describe('spritesOfDecks', () => {
  it("numbers each deck's icons, in Limitless's order", () => {
    const icons = {
      'Lucario Hariyama': ['lucario-mega', 'hariyama'],
      Dragapult: ['dragapult'],
    }
    const { decks, unknown } = spritesOfDecks(icons, numbers)
    expect(decks).toEqual({ Dragapult: [887], 'Lucario Hariyama': [10059, 297] })
    expect(Object.keys(decks)).toEqual(['Dragapult', 'Lucario Hariyama'])
    expect(unknown).toEqual([])
  })

  it('knows the forms PokéAPI names otherwise', () => {
    const icons = {
      'Tera Box': ['noctowl', 'ogerpon-wellspring'],
      'Cornerstone Mask Ogerpon': ['ogerpon-cornerstone'],
      'Paldean Tauros': ['tauros-paldea'],
    }
    expect(spritesOfDecks(icons, numbers).decks).toEqual({
      'Cornerstone Mask Ogerpon': [10275],
      'Paldean Tauros': [10250],
      'Tera Box': [164, 10273],
    })
  })

  it('leaves out Other, and says which icons it has no sprite for', () => {
    const icons = { Other: ['substitute'], 'New Deck': ['dragapult', 'newmon'] }
    expect(spritesOfDecks(icons, numbers)).toEqual({
      decks: { 'New Deck': [887] },
      unknown: ['New Deck: newmon'],
    })
  })
})
