// @vitest-environment node
// A tournament's standings, hand-written in the shape Limitless's API sends them (as of
// December 2026) → the lists saved for decklist drilling. Expected cards are read off the
// printed cards: Dunsparce TEF 128 and PRE 79 have Gnaw and Dig, JTG 120 has Trading Places.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import {
  archetypeIcons,
  cardOf,
  countsByName,
  isCurrentForm,
  readStandings,
  type ApiCard,
  type ApiStanding,
} from './standings.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)

const DATE = '2026-12-20T18:00:00.000Z'
const card = (count: number, name: string, set: string, number: string): ApiCard => ({
  count,
  name,
  set,
  number,
})

const DUNSPARCE = [
  card(2, 'Dunsparce', 'TEF', '128'),
  card(1, 'Dunsparce', 'PRE', '79'),
  card(1, 'Dunsparce', 'JTG', '120'),
]
const BOSS = [card(1, "Boss's Orders", 'PAL', '172'), card(2, "Boss's Orders", 'MEG', '114')]

/** A standing whose list is `cards` filled up to 60 with basic Fire Energy. */
function standing(cards: ApiCard[], more: Partial<ApiStanding> = {}): ApiStanding {
  const energy = card(60 - cards.reduce((n, c) => n + c.count, 0), 'Fire Energy', 'MEE', '2')
  return {
    placing: 1,
    deck: { id: 'test', name: 'Test Deck' },
    decklist: { pokemon: cards, trainer: [], energy: [energy] },
    ...more,
  }
}

const read = (...standings: ApiStanding[]) => readStandings(DATE, standings, db)

describe('reading standings', () => {
  it('saves the print of every card, with its name and count', () => {
    const { saved, unknown } = read(standing([...DUNSPARCE, ...BOSS]))
    expect(unknown).toEqual([])
    expect(saved.date).toBe(DATE)
    expect(saved.players).toBe(1)
    expect(saved.lists).toEqual([
      {
        placing: 1,
        archetype: 'Test Deck',
        cards: [
          { name: 'Dunsparce', print: 'TEF-128', count: 2 },
          { name: 'Dunsparce', print: 'PRE-79', count: 1 },
          { name: 'Dunsparce', print: 'JTG-120', count: 1 },
          { name: "Boss's Orders", print: 'PAL-172', count: 1 },
          { name: "Boss's Orders", print: 'MEG-114', count: 2 },
          { name: 'Fire Energy', print: 'MEE-2', count: 53 },
        ],
      },
    ])
  })

  it('resolves prints with the same text to one card, and the two Dunsparce to two kinds', () => {
    const { cards } = read(standing([...DUNSPARCE, ...BOSS])).saved.lists[0]
    const [tef, pre, jtg, pal, meg] = cards.map((c) => cardOf(c, db))
    expect(tef).toBeDefined()
    expect(pre).toBe(tef)
    expect(jtg).toBeDefined()
    expect(jtg).not.toBe(tef)
    expect(jtg?.name).toBe(tef?.name)
    expect(pal).toBeDefined()
    expect(meg).toBe(pal)
  })

  it("saves a print under the site's set code and number", () => {
    // Limitless writes SVP for the promos the card data calls PR-SV.
    const promo = db.cards.find((c) => c.prints.some((p) => p.startsWith('PR-SV-')))!
    const print = promo.prints.find((p) => p.startsWith('PR-SV-'))!
    const number = print.slice('PR-SV-'.length).padStart(3, '0')
    const { saved, unknown } = read(standing([card(1, promo.name, 'SVP', number)]))
    expect(saved.lists[0].cards[0].print).toBe(print)
    expect(unknown).toEqual([])
  })

  it('reports a print the card data does not know by name, and keeps its list', () => {
    const strange = card(1, 'Dunsparce', 'ZZZ', '999')
    const { saved, unknown } = read(standing([strange]), standing([strange]))
    expect(unknown).toEqual(['Dunsparce ZZZ-999'])
    expect(saved.lists).toHaveLength(2)
    expect(saved.lists[0].cards[0]).toEqual({ name: 'Dunsparce', print: 'ZZZ-999', count: 1 })
    expect(cardOf(saved.lists[0].cards[0], db)).toBeUndefined()
  })

  it('reports a print that is another card in the card data, never resolving to that card', () => {
    // Two sets can share a code (30C and its Classic Collection), so the name has to agree too.
    const { saved, unknown } = read(standing([card(1, 'Pikachu', 'JTG', '120')]))
    expect(unknown).toEqual(['Pikachu JTG-120'])
    expect(cardOf(saved.lists[0].cards[0], db)).toBeUndefined()
  })

  it('saves no player name or handle', () => {
    const { saved, unknown } = read(
      standing([card(1, 'Dunsparce', 'ZZZ', '999')], {
        name: 'Secret Person',
        player: 'secret_handle',
        country: 'XX',
        record: { wins: 5, losses: 0, ties: 0 },
        drop: null,
      }),
    )
    const text = JSON.stringify({ saved, unknown })
    expect(text).not.toMatch(/secret/i)
    expect(Object.keys(saved).sort()).toEqual(['date', 'form', 'lists', 'players'])
    expect(Object.keys(saved.lists[0]).sort()).toEqual(['archetype', 'cards', 'placing'])
    expect(Object.keys(saved.lists[0].cards[0]).sort()).toEqual(['count', 'name', 'print'])
  })

  it('leaves out standings with no list or not 60 cards, but counts their players', () => {
    const short = standing([])
    short.decklist!.energy[0].count = 59
    const { saved } = read(standing(DUNSPARCE), standing([], { decklist: undefined }), short)
    expect(saved.players).toBe(3)
    expect(saved.lists).toHaveLength(1)
  })

  it('counts cards by name, all prints and kinds together', () => {
    const { cards } = read(standing([...DUNSPARCE, ...BOSS])).saved.lists[0]
    expect(countsByName(cards)).toEqual({ Dunsparce: 4, "Boss's Orders": 3, 'Fire Energy': 53 })
  })

  it("reads each archetype's icons, and none for a list without an archetype", () => {
    const icons = ['alakazam', 'dudunsparce']
    const decks = [{ name: 'Alakazam Dudunsparce', icons }, { name: 'Unpictured' }, undefined]
    expect(archetypeIcons(decks.map((deck) => standing([], { deck })))).toEqual({
      'Alakazam Dudunsparce': icons,
    })
  })

  it('knows the old form, without prints, from the current one', () => {
    const old = { date: DATE, players: 1, lists: [{ placing: 1, cards: { Dunsparce: 4 } }] }
    expect(isCurrentForm(old)).toBe(false)
    expect(isCurrentForm(JSON.parse(JSON.stringify(read(standing([])).saved)))).toBe(true)
  })
})
