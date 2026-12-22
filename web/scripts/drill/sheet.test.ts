// @vitest-environment node
// The drill sheet's server, over HTTP as the owner's browser uses it: what the page shows, and
// that a bad mark and its note are still there when the sheet is built again.

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import type { AddressInfo } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { DeckFact } from './facts.ts'
import {
  type ArchetypeQuestion,
  type CountQuestion,
  type DrillQuestion,
  questionKey,
} from './questions.ts'
import { sheetServer } from './sheet.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)
const shown = (name: string, count = 1) => ({ print: db.cardsByName(name)[0].id, name, count })

const DRAGAPULT: ArchetypeQuestion = {
  type: 'archetype',
  difficulty: 'medium',
  archetype: 'Dragapult',
  cards: [shown('Dreepy', 2), shown("Boss's Orders"), shown('Ultra Ball')],
  answers: [{ archetype: 'Dragapult', odds: 0.9 }],
  why: 'Dragapult 90%. Dreepy says the most.',
  odds: [
    { archetype: 'Dragapult', odds: 0.9 },
    { archetype: 'Dragapult Dusknoir', odds: 0.07 },
  ],
}
const DUSKULL: ArchetypeQuestion = {
  ...DRAGAPULT,
  difficulty: 'hard',
  archetype: 'Dusknoir',
  cards: [shown('Duskull'), shown('Switch'), shown('Ultra Ball')],
  answers: [{ archetype: 'Dusknoir', odds: 0.85 }],
  why: 'Dusknoir 85%.',
}

const EASY: ArchetypeQuestion = {
  ...DRAGAPULT,
  difficulty: 'easy',
  cards: [shown('Dreepy'), shown('Drakloak'), shown('Dragapult ex')],
  choices: ['Alakazam', 'Crustle', 'Dragapult', 'Mega Lucario'],
}

const ABRA: CountQuestion = {
  type: 'count',
  difficulty: 'easy',
  archetype: 'Alakazam',
  card: 'Abra',
  kinds: ['MEG-54', 'TWM-80'],
  cards: [shown('Dunsparce'), shown('Poké Pad'), shown('Ultra Ball')],
  answers: [3, 4],
  why: '95% of Alakazam decks play 3 or 4.',
  spread: [
    { count: 2, share: 0.05 },
    { count: 3, share: 0.25 },
    { count: 4, share: 0.7 },
  ],
}
const ENERGY: CountQuestion = {
  ...ABRA,
  type: 'energy',
  card: 'Energy',
  kinds: [],
  answers: [7, 8, 9],
  why: '88% of Alakazam decks play 7, 8 or 9.',
  spread: [
    { count: 5, share: 0.002 },
    { count: 6, share: 0.12 },
    { count: 7, share: 0.88 },
  ],
}

const FACT: DeckFact = {
  archetype: 'Dragapult',
  way: 'apart',
  cards: [
    { listName: 'Blaziken ex', label: 'Blaziken ex' },
    { listName: 'Crushing Hammer', label: 'Crushing Hammer' },
  ],
  links: [
    {
      given: { listName: 'Blaziken ex', label: 'Blaziken ex' },
      other: { listName: 'Crushing Hammer', label: 'Crushing Hammer' },
      older: { lists: 93, share: 0.05, of: 491, all: 0.47 },
      newer: { lists: 33, share: 0.09, of: 156, all: 0.38 },
    },
  ],
}
const HAMMER: CountQuestion = {
  type: 'fact',
  difficulty: 'hard',
  archetype: 'Dragapult',
  card: 'Crushing Hammer',
  kinds: ['POR-71'],
  otherCard: 'Blaziken ex',
  cards: [shown('Torchic'), shown('Combusken'), shown('Blaziken ex')],
  answers: [0],
  why: 'Dragapult decks with Blaziken ex rarely play Crushing Hammer.',
  spread: [
    { count: 0, share: 0.94 },
    { count: 4, share: 0.06 },
  ],
  evidence: FACT.links[0],
}

let dir: string
let file: string
let close: () => Promise<void> = async () => {}
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'drill-sheet-'))
  file = join(dir, 'drill-marks.json')
})
afterEach(async () => {
  await close()
  rmSync(dir, { recursive: true })
})

/** Builds the sheet from these questions and serves it, in place of the one before. */
async function build(...questions: DrillQuestion[]) {
  await close()
  const server = sheetServer(questions, [FACT], db, file)
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
  close = () => new Promise((done) => server.close(() => done()))
  const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}/`
  return {
    page: (query = '') => fetch(url + query).then((r) => r.text()),
    mark: (q: DrillQuestion, bad: boolean, note: string, type = 'application/json') =>
      fetch(`${url}mark`, {
        method: 'POST',
        headers: { 'Content-Type': type },
        body: JSON.stringify({ key: questionKey(q), bad, note }),
      }).then((r) => r.status),
  }
}

describe('the drill sheet', () => {
  it('shows each question: its cards as pictures, the right answers with their odds, the why', async () => {
    const html = await (await build(DRAGAPULT, DUSKULL)).page()
    for (const { print } of [...DRAGAPULT.cards, ...DUSKULL.cards])
      expect(html).toContain(`src="${db.cardOfPrint(print)!.image}"`)
    expect(html).toContain('×2')
    expect(html).toContain('<strong>Dragapult</strong> 90%')
    expect(html).toContain('<strong>Dusknoir</strong> 85%')
    expect(html).toContain('Dreepy says the most.')
    expect(html).toContain('Boss&#39;s Orders')
    expect(html).toContain('Not affiliated with Nintendo')
  })

  it('shows count questions with the kinds counted and the spread of counts', async () => {
    const sheet = await build(DRAGAPULT, ABRA, ENERGY)
    const card = await sheet.page('?sort=count')
    expect(card).toContain('How many Abra, of either kind, does this Alakazam deck play?')
    for (const print of ABRA.kinds) expect(card).toContain(`src="${db.cardOfPrint(print)!.image}"`)
    expect(card).toContain('<strong>3 or 4</strong>')
    expect(card).toContain('95% of Alakazam decks play 3 or 4.')
    expect(card).toContain('2: 5%, 3: 25%, 4: 70%')
    expect(card).not.toContain('Energy in all')

    const energy = await sheet.page('?sort=energy')
    expect(energy).toContain('How many Energy in all does this Alakazam deck play?')
    expect(energy).toContain('5: under 1%, 6: 12%, 7: 88%')
    expect(energy).toContain('<strong>7, 8 or 9</strong>')
    expect(energy).not.toContain('Abra')
  })

  it('shows a count from a fact: asked like any other, with what the fact rests on below', async () => {
    const html = await (await build(DRAGAPULT, HAMMER)).page('?sort=fact')
    expect(html).toContain('How many Crushing Hammer does this Dragapult deck play?')
    expect(html).toContain('<strong>0</strong>')
    expect(html).toContain('Lists with Blaziken ex that play each count: 0: 94%, 4: 6%.')
    expect(html).toContain('93 lists, 5% of them against 47% of all 491')
    expect(html).toContain('33 lists, 9% of them against 38% of all 156')
  })

  it('asks for one kind where the fact is about one', async () => {
    const one: CountQuestion = { ...HAMMER, card: 'Abra', kinds: ['TWM-80'], oneKind: true }
    const html = await (await build(one)).page()
    expect(html).toContain('How many Abra of this kind does this Dragapult deck play?')
  })

  it('lists every deck fact with the lists it rests on and how it did in the newer ones', async () => {
    const sheet = await build(DRAGAPULT)
    expect(await sheet.page()).toContain('<a href="/facts">Deck facts (1)</a>')
    const html = await sheet.page('facts')
    expect(html).toContain('Dragapult (1)')
    expect(html).toContain('With Blaziken ex, rarely Crushing Hammer.')
    expect(html).toContain('Found in 93 lists, 5% of them against 47% of all 491')
    expect(html).toContain('Newer: 33 lists, 9% of them against 38% of all 156')
  })

  it('marks one of two count questions with the same cards', async () => {
    const sheet = await build(ABRA, ENERGY)
    await sheet.mark(ENERGY, true, 'Too easy')
    expect((await sheet.page('?sort=energy')).match(/ checked/g)).toHaveLength(1)
    expect(await sheet.page('?sort=count')).not.toContain(' checked')
  })

  it('shows one sort at a time, marked questions from earlier sheets too', async () => {
    await (await build(DUSKULL)).mark(DUSKULL, true, 'From before')
    const sheet = await build(DRAGAPULT, EASY)
    const cards = (html: string) => html.match(/<section /g)?.length ?? 0
    expect(cards(await sheet.page())).toBe(3)
    const easy = await sheet.page('?sort=easy')
    expect(cards(easy)).toBe(1)
    expect(easy).toContain('Mega Lucario')
    expect(easy).toContain('<a href="/?sort=easy" aria-current="page">Easy (1)</a>')
    expect(easy).toContain('<a href="/">All (2)</a>')
    const hard = await sheet.page('?sort=hard')
    expect(cards(hard)).toBe(1)
    expect(hard).toContain('From before')
  })

  it('still shows a mark saved before questions had a difficulty', async () => {
    const { difficulty: _, ...old } = DRAGAPULT
    const saved = [{ markedAt: '2026-12-21T00:00:00.000Z', note: 'An old one', question: old }]
    writeFileSync(file, JSON.stringify(saved))
    const sheet = await build(EASY)
    expect(await sheet.page()).toContain('An old one')
    expect(await sheet.mark(old as DrillQuestion, false, '')).toBe(200)
    expect(await sheet.page()).not.toContain('An old one')
  })

  it('keeps a bad mark and its note when built again', async () => {
    const first = await build(DRAGAPULT, DUSKULL)
    expect(await first.mark(DRAGAPULT, true, 'Too easy </textarea>')).toBe(200)

    const html = await (await build(DUSKULL, DRAGAPULT)).page()
    expect(html).toContain('Too easy &lt;/textarea&gt;')
    expect(html.match(/ checked/g)).toHaveLength(1)
  })

  it('still shows a marked question the new build does not have', async () => {
    await (await build(DRAGAPULT)).mark(DRAGAPULT, true, 'Two decks fit')
    const next = await build(DUSKULL)
    expect(await next.page()).toContain('Two decks fit')
    // Marking another keeps it.
    await next.mark(DUSKULL, true, 'Unclear')
    const html = await (await build()).page()
    expect(html).toContain('Two decks fit')
    expect(html).toContain('Unclear')
  })

  it('saves the whole question with its mark, for a session to read', async () => {
    await (await build(DRAGAPULT)).mark(DRAGAPULT, true, 'Two decks fit')
    const saved = JSON.parse(readFileSync(file, 'utf8'))
    expect(saved).toEqual([
      { markedAt: expect.any(String), note: 'Two decks fit', question: DRAGAPULT },
    ])
  })

  it('takes a mark back', async () => {
    const sheet = await build(DRAGAPULT)
    await sheet.mark(DRAGAPULT, true, 'Oops')
    await sheet.mark(DRAGAPULT, false, 'Oops')
    expect(await sheet.page()).not.toContain('Oops')
    expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual([])
  })

  it('refuses a question it does not have, and a form another site could post', async () => {
    const sheet = await build(DRAGAPULT)
    expect(await sheet.mark(DUSKULL, true, '')).toBe(400)
    expect(await sheet.mark(DRAGAPULT, true, '', 'text/plain')).toBe(400)
  })

  it('never overwrites a marks file it cannot read', async () => {
    writeFileSync(file, '[{"note": ')
    expect(() => sheetServer([DRAGAPULT], [], db, file)).toThrow(/drill-marks\.json/)
    expect(readFileSync(file, 'utf8')).toBe('[{"note": ')
  })
})
