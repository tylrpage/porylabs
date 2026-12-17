import { describe, expect, it } from 'vitest'
import { highResImage } from './useCardImage.ts'

describe('highResImage', () => {
  it('swaps a TCGdex low image for its high one', () => {
    expect(highResImage('https://assets.tcgdex.net/en/sv/sv06/017/low.webp')).toBe(
      'https://assets.tcgdex.net/en/sv/sv06/017/high.webp',
    )
  })

  it('swaps a pokemontcg.io image for its hires one', () => {
    expect(highResImage('https://images.pokemontcg.io/sv6/17.png')).toBe(
      'https://images.pokemontcg.io/sv6/17_hires.png',
    )
  })

  it('has none for other URLs', () => {
    expect(highResImage('https://images.pokemontcg.io/sv6/17_hires.png')).toBeUndefined()
    expect(highResImage('https://example.com/low.webp')).toBeUndefined()
  })
})
