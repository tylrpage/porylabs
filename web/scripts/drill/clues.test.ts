// @vitest-environment node
// Cards shown and made-up lists → the why of an archetype question (docs/decklist-drilling.md): the fewest
// cards that rule out the other decks. The shares are worked out by hand from the lists.

import { describe, expect, it } from 'vitest'
import { clueText } from './clues.ts'

const whyOf = (...args: Parameters<typeof clueText>) => clueText(...args)?.why

/** 100 lists, the first of `parts` in so many of them, and so on. */
const deck = (...parts: [number, ...string[]][]) =>
  parts.flatMap(([n, ...cards]) =>
    Array.from({ length: n }, () => ({ counts: Object.fromEntries(cards.map((c) => [c, 1])) })),
  )
const cards = (...names: string[]) => names.map((name) => ({ name, listName: name }))

describe('the why of an archetype question', () => {
  it('is one card where that rules out every other deck', () => {
    const lists = new Map([
      ['Typhlosion', deck([90, 'Victini', 'Judge'], [10, 'Judge'])],
      ['Dragapult', deck([100, 'Judge'])],
    ])
    expect(whyOf(cards('Judge', 'Victini'), ['Typhlosion'], undefined, lists)).toBe(
      'Typhlosion is the only deck that plays Victini (90% of its lists).',
    )
  })

  it('is the fewest cards that do together, with what each could be alone (owner, 2026-12-22)', () => {
    // Risky Ruins is in Golisopod too, and Chi-Yu in Malamar: only together are they Blaziken.
    const lists = new Map([
      ['Blaziken', deck([80, 'Risky Ruins', 'Chi-Yu', 'Judge'], [20, 'Judge'])],
      ['Golisopod', deck([60, 'Risky Ruins', 'Judge'], [40, 'Judge'])],
      ['Malamar', deck([100, 'Chi-Yu', 'Judge'])],
    ])
    const shown = cards('Judge', 'Risky Ruins', 'Chi-Yu')
    expect(whyOf(shown, ['Blaziken'], undefined, lists)).toBe(
      'Blaziken is the only deck that plays both Risky Ruins and Chi-Yu (80% of its lists). Risky Ruins alone could be Golisopod. Chi-Yu alone could be Malamar.',
    )
  })

  it('says nearly where a few other lists play them, and nothing of a card many decks play (owner, 2026-12-22)', () => {
    const other = deck([50, 'Budew'], [50, 'Dawn'])
    const lists = new Map([
      ['Greninja', deck([96, 'Budew', 'Dawn'], [4, 'Budew'])],
      ['Froslass', deck([4, 'Budew', 'Dawn'], [46, 'Budew'], [50, 'Dawn'])],
      ['A', other],
      ['B', other],
      ['C', other],
    ])
    expect(whyOf(cards('Budew', 'Dawn'), ['Greninja'], undefined, lists)).toBe(
      'Greninja is nearly the only deck that plays both Budew and Dawn (96% of its lists).',
    )
  })

  it('names up to three other decks a card could be (owner, 2026-12-22)', () => {
    const lists = new Map([
      ['Greninja', deck([100, 'Budew', 'Dawn'])],
      ['A', deck([90, 'Budew'], [10, 'Judge'])],
      ['B', deck([80, 'Budew'], [20, 'Judge'])],
      ['C', deck([70, 'Budew'], [30, 'Dawn'])],
    ])
    expect(whyOf(cards('Budew', 'Dawn'), ['Greninja'], undefined, lists)).toBe(
      'Greninja is the only deck that plays both Budew and Dawn (100% of its lists). Budew alone could be A or B. Dawn alone could be C.',
    )
  })

  it('names each other deck by the cards shown that point to it most, not only those of the clue (owner, 2026-12-24)', () => {
    // The clue is Genesect and Psychic. Every deck plays Poffin, so it is never named. Dusknoir plays Fez and Psychic
    // always. Alone, Fez holds 1 of 1 + 0.15 + 0.15 of the other decks (77%): enough beside 100% for both together.
    const field = (fez: number) =>
      new Map([
        ['Alakazam', deck([87, 'Genesect', 'Fez', 'Psychic', 'Poffin'], [13, 'Fez', 'Psychic'])],
        ['Dusknoir', deck([100, 'Fez', 'Psychic', 'Poffin'])],
        ['Lopunny', deck([fez, 'Fez', 'Poffin'], [100 - fez, 'Poffin'])],
        [
          'Toucannon',
          deck([57, 'Genesect', 'Poffin'], [fez, 'Fez', 'Poffin'], [43 - fez, 'Poffin']),
        ],
      ])
    const why = (fez: number) => {
      const lists = field(fez)
      const shown = cards('Genesect', 'Fez', 'Poffin', 'Psychic')
      return whyOf(shown, ['Alakazam'], [...lists.keys()], lists)
    }
    expect(why(15)).toContain('Genesect alone could be Toucannon.')
    expect(why(15)).toMatch(/ (Fez|Psychic) alone could be Dusknoir\./)
  })

  it('names two cards together where neither says it alone (owner, 2026-12-24)', () => {
    // Of the other decks, only Toxtricity plays Pecharunt with Gravity Mountain; each alone holds 1 of 2 (50%).
    const lists = new Map([
      ['Zoroark', deck([100, 'Pecharunt', 'Gravity', 'Budew'])],
      ['Toxtricity', deck([100, 'Pecharunt', 'Gravity'])],
      ['Greninja', deck([100, 'Gravity', 'Budew'])],
      ['Dragapult', deck([100, 'Pecharunt', 'Budew'])],
    ])
    expect(whyOf(cards('Pecharunt', 'Gravity', 'Budew'), ['Zoroark'], undefined, lists)).toContain(
      'Pecharunt and Gravity together could be Toxtricity.',
    )
  })

  it('names every right deck, and rules out only the choices where there are some', () => {
    const lists = new Map([
      ['Dragapult', deck([100, 'Hammer'])],
      ['Dudunsparce', deck([50, 'Hammer'], [50, 'Dawn'])],
      ['Blaziken', deck([100, 'Dawn'])],
      ['Starmie', deck([100, 'Hammer'])],
    ])
    const right = ['Dragapult', 'Dudunsparce']
    expect(whyOf(cards('Hammer'), right, [...right, 'Blaziken'], lists)).toBe(
      'Of these choices, Dragapult and Dudunsparce are the only decks that play Hammer (75% of their lists).',
    )
    expect(whyOf(cards('Hammer'), right, undefined, lists)).toBeUndefined()
  })

  it('is none where no three cards rule out the others, so the question is not asked', () => {
    const lists = new Map([
      ['Known', deck([100, 'Budew', 'Judge', 'Dawn'])],
      ['Twin', deck([100, 'Budew', 'Judge', 'Dawn'])],
    ])
    expect(whyOf(cards('Budew', 'Judge', 'Dawn'), ['Known'], undefined, lists)).toBeUndefined()
  })
})

describe('Energy in the clue of a mulligan question (owner, 2026-12-23: it makes a question easier)', () => {
  const shown = (...names: string[]) =>
    names.map((name) => ({ name, listName: name, isEnergy: ['Fire', 'Psychic'].includes(name) }))
  // Fire and Psychic are each in another deck, and so are Hammer and Dawn: either pair settles it.
  const lists = new Map([
    ['Known', deck([80, 'Fire', 'Psychic', 'Hammer', 'Dawn'], [20, 'Hammer', 'Dawn'])],
    ['A', deck([100, 'Fire', 'Hammer'])],
    ['B', deck([100, 'Psychic', 'Dawn'])],
  ])
  const settled = (...names: string[]) => clueText(shown(...names), ['Known'], undefined, lists)!

  it('counts as one card however many types it takes, and says as much alone as they do together', () => {
    expect(settled('Fire', 'Psychic')).toMatchObject({
      clue: ['Fire', 'Psychic'],
      size: 1,
      alone: 1,
    })
    // Two other cards are two, and the better of them alone is in one more deck: 1 / (1 + 1).
    expect(settled('Hammer', 'Dawn')).toMatchObject({
      clue: ['Hammer', 'Dawn'],
      size: 2,
      alone: 0.5,
    })
  })

  it('is the clue before two other cards that more lists play, so showing it never adds to the clue', () => {
    expect(settled('Hammer', 'Dawn', 'Fire', 'Psychic').clue).toEqual(['Fire', 'Psychic'])
  })
})
