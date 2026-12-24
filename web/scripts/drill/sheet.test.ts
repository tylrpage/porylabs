// @vitest-environment node
// The drill sheet's server, over HTTP as the owner's browser uses it: what the page shows, and
// that a bad mark and its note are still there when the sheet is built again.

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import type { AddressInfo } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
// @ts-expect-error jsdom has no types here
import { JSDOM } from 'jsdom'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { DeckFact } from './facts.ts'
import {
  type ArchetypeQuestion,
  type CountQuestion,
  type DrillQuestion,
  questionKey,
  type TechQuestion,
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
  clue: ['Dreepy'],
  misfits: {
    Crustle: [[0], [0, 90]],
    'Dragapult Dusknoir': [
      [1, 2],
      [4, 62],
    ],
    'Mega Lucario': [
      [0, 2],
      [0, 90, 6, 82],
    ],
  },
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
  difficulty: 'very hard',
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
  difficulty: 'very hard',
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

const choice = (name: string, share: number) => ({
  print: db.cardsByName(name)[0].id,
  name,
  share,
})
const TRUMPET: TechQuestion = {
  type: 'tech',
  difficulty: 'hard',
  archetype: 'Mega Rayquaza',
  card: 'Terapagos ex',
  otherCard: 'Glass Trumpet',
  cards: [shown('Latias ex'), shown('Glass Trumpet'), shown('Ultra Ball')],
  choices: [
    choice('Blowtorch', 0.04),
    choice('Judge', 0),
    choice('Surfer', 0.002),
    choice('Terapagos ex', 0.96),
  ],
  answer: 'Terapagos ex',
  why: 'Mega Rayquaza decks with Glass Trumpet nearly always play Terapagos ex.',
  evidence: FACT.links[0],
}
const { otherCard: _, evidence: __, ...rest } = TRUMPET
const MIGHT: TechQuestion = { ...rest, difficulty: 'easy', why: '' }

const ICONS = { Dragapult: ['dragapult'], 'Mega Lucario': ['lucario-mega', 'hariyama'] }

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
  const server = sheetServer(questions, [FACT], db, file, ICONS)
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
    expect(html).toContain('Dragapult</span></strong> 90%')
    expect(html).toContain('Dusknoir</span></strong> 85%')
    expect(html).toContain('Dreepy says the most.')
    expect(html).toContain('Boss&#39;s Orders')
    expect(html).toContain('Not affiliated with Nintendo')
  })

  it("shows each choice and right answer with its archetype's icons, or its name alone", async () => {
    const html = await (await build(EASY)).page()
    const icon = (name: string) =>
      `<img src="https://r2.limitlesstcg.net/pokemon/gen9/${name}.png" alt="" height="36">`
    expect(html).toContain(
      `<button type="button" value="Mega Lucario"><span class="archetype">${icon('lucario-mega')}${icon('hariyama')}Mega Lucario</span>`,
    )
    expect(html).toContain('<span class="archetype">Crustle</span>')
    expect(html).toContain(
      `<strong><span class="archetype">${icon('dragapult')}Dragapult</span></strong> 90%`,
    )
  })

  /** What the tests use of an element: these files are checked without the browser's types. */
  interface Found {
    hidden: boolean
    value: string
    className: string
    textContent: string
    click: () => void
    dispatchEvent: (event: object) => void
    getAttribute: (name: string) => string | null
    hasAttribute: (name: string) => boolean
    querySelector: (css: string) => Found
    querySelectorAll: (css: string) => Iterable<Found>
  }
  /** The first question, as a browser shows it once the page's script has run. */
  const opened = async (q: DrillQuestion) => {
    const html = await (await build(q)).page()
    const { window } = new JSDOM(html, { runScripts: 'dangerously' }) as {
      window: { document: Found; Event: new (type: string, init?: object) => object }
    }
    const section = window.document.querySelector('section')
    const find = (css: string) => section.querySelector(css)
    const buttons = () => [...section.querySelectorAll('.options button')]
    return {
      window,
      find,
      hidden: () => find('.answer').hidden,
      buttons,
      click: (value: string) =>
        buttons()
          .find((b) => b.value === value)!
          .click(),
      colours: () => Object.fromEntries(buttons().map((b) => [b.value, b.className])),
      result: () => find('.result').textContent,
    }
  }

  it('hides the answer until one is clicked, then colours it and the right one (owner)', async () => {
    const wrong = await opened(EASY)
    expect(wrong.hidden()).toBe(true)
    expect(wrong.find('.share').hidden).toBe(true)
    wrong.click('Crustle')
    expect(wrong.hidden()).toBe(false)
    expect(wrong.find('.share').hidden).toBe(false)
    expect(wrong.result()).toBe('Wrong')
    expect(wrong.colours()).toEqual({
      Alakazam: '',
      Crustle: 'wrong',
      Dragapult: 'right',
      'Mega Lucario': '',
    })
    // Answered once: another click changes nothing.
    wrong.click('Dragapult')
    expect(wrong.result()).toBe('Wrong')

    const right = await opened(EASY)
    right.click('Dragapult')
    expect(right.result()).toBe('Right')
  })

  it('takes a typed deck where a question has no choices', async () => {
    const q = await opened(DRAGAPULT)
    expect(q.buttons()).toEqual([])
    const input = q.find('.deck')
    input.value = 'mega luc'
    input.dispatchEvent(new q.window.Event('input'))
    expect(q.buttons().map((b) => b.value)).toEqual(['Mega Lucario'])
    q.click('Mega Lucario')
    expect(q.colours()).toEqual({ Dragapult: 'right', 'Mega Lucario': 'wrong' })
  })

  it('says why the deck picked is wrong, clicked or typed, and nothing for a right one (owner)', async () => {
    const line = (q: { find: (css: string) => Found }) => {
      const { hidden, textContent } = q.find('.misfits')
      return hidden ? undefined : textContent
    }
    const type = async (deck: string) => {
      const q = await opened(DRAGAPULT)
      const input = q.find('.deck')
      input.value = deck
      input.dispatchEvent(new q.window.Event('input'))
      expect(line(q)).toBeUndefined()
      q.click(deck)
      return line(q)
    }
    expect(await type('Mega Lucario')).toBe(
      'Not Mega Lucario: none of its lists play Dreepy (90% of Dragapult lists do), and 6% play Ultra Ball (82%).',
    )
    expect(await type('Dragapult Dusknoir')).toBe(
      "Not Dragapult Dusknoir: 4% of its lists play both Boss's Orders and Ultra Ball (62% of Dragapult lists do).",
    )
    expect(await type('Dragapult')).toBeUndefined()

    for (const question of [EASY, { ...EASY, type: 'mulligan' as const }]) {
      const clicked = await opened(question)
      clicked.click('Crustle')
      expect(line(clicked)).toBe(
        'Not Crustle: none of its lists play Dreepy (90% of Dragapult lists do).',
      )
    }
    const right = await opened(EASY)
    right.click('Dragapult')
    expect(line(right)).toBeUndefined()
    const shown = await opened(EASY)
    shown.find('.reveal').click()
    expect(line(shown)).toBeUndefined()
  })

  it('offers no deck that cannot be picked, though Limitless has icons for it', async () => {
    const { 'Mega Lucario': _, ...misfits } = DRAGAPULT.misfits
    const q = await opened({ ...DRAGAPULT, misfits })
    const input = q.find('.deck')
    input.value = 'a'
    input.dispatchEvent(new q.window.Event('input'))
    expect(q.buttons().map((b) => b.value)).toEqual(['Dragapult', 'Dragapult Dusknoir'])
  })

  it('takes 0 to 4 for a card, a number for Energy, and a picture for a tech', async () => {
    const card = await opened(ABRA)
    expect(card.buttons().map((b) => b.value)).toEqual(['0', '1', '2', '3', '4'])
    card.click('3')
    expect(card.result()).toBe('Right')
    expect(card.colours()).toMatchObject({ 3: 'right', 4: 'right', 2: '' })

    const energy = await opened(ENERGY)
    energy.find('.number').value = '6'
    energy.find('form').dispatchEvent(new energy.window.Event('submit', { cancelable: true }))
    expect(energy.result()).toBe('Wrong')
    expect(energy.hidden()).toBe(false)

    const tech = await opened(TRUMPET)
    tech.click('Terapagos ex')
    expect(tech.result()).toBe('Right')
  })

  it('puts a line on the chart where the answer was, at the edge for one off the chart', async () => {
    const line = (q: { find: (css: string) => Found }) => {
      const yours = q.find('.spread .yours')
      return {
        x: Number(/translate\((.+)\)/.exec(yours.getAttribute('transform') ?? '')?.[1]),
        says: yours.textContent,
        kind: yours.getAttribute('class'),
        hidden: yours.hasAttribute('hidden'),
      }
    }
    const card = await opened(ABRA)
    expect(line(card).hidden).toBe(true)
    card.click('2')
    const x = Number(card.find('.spread > g:nth-last-of-type(3) circle').getAttribute('cx'))
    expect(line(card)).toEqual({ x, says: 'You: 2', kind: 'yours wrong', hidden: false })

    const energy = await opened(ENERGY)
    energy.find('.number').value = '30'
    energy.find('form').dispatchEvent(new energy.window.Event('submit', { cancelable: true }))
    expect(line(energy).says).toBe('You: 30 →')

    const revealed = await opened(ABRA)
    revealed.find('.reveal').click()
    expect(line(revealed).hidden).toBe(true)
  })

  it('shows the answer without one given', async () => {
    const q = await opened(EASY)
    q.find('.reveal').click()
    expect(q.hidden()).toBe(false)
    expect(q.result()).toBe('')
  })

  it('shows count questions with the kinds counted and the spread of counts', async () => {
    const sheet = await build(DRAGAPULT, ABRA, ENERGY)
    const card = await sheet.page('?sort=count')
    expect(card).toContain('How many Abra, of either kind, does this Alakazam deck play?')
    for (const print of ABRA.kinds) expect(card).toContain(`src="${db.cardOfPrint(print)!.image}"`)
    expect(card).toContain('<strong>3 or 4</strong>')
    expect(card).toContain('95% of Alakazam decks play 3 or 4.')
    expect(card).toContain('2: 5%, 3: 25%, 4: 70%')
    // Its chart, with the two right counts marked.
    const chart = new JSDOM(card).window.document.querySelector('.answer svg.spread')
    expect(chart.querySelectorAll('g.right')).toHaveLength(2)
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

  it('shows both tech questions, with their choices as pictures and how many lists play each', async () => {
    const sheet = await build(DRAGAPULT, TRUMPET, MIGHT)
    const goes = await sheet.page('?sort=goes-with')
    expect(goes).toContain('Which of these is this Mega Rayquaza deck likely to play?')
    for (const { print } of TRUMPET.choices)
      expect(goes).toContain(`src="${db.cardOfPrint(print)!.image}"`)
    expect(goes).toContain('Right: <strong>Terapagos ex</strong>')
    for (const text of ['4%', '0%', 'under 1%', '96%']) expect(goes).toContain(text)
    // The choices show how many play each (owner, 2026-12-22).
    expect(goes).not.toContain('that play each choice')
    expect(goes).toContain('93 lists, 5% of them against 47% of all 491')

    const might = await sheet.page('?sort=might-play')
    expect(might).toContain('Which of these do some Mega Rayquaza decks play?')
    expect(might).not.toContain('Why:')
    expect(might).not.toContain('that play each choice')
    expect(might).not.toContain('The deck fact rests on')
  })

  it('does not take a tech question for a count with the same cards', () => {
    const { choices: _, answer: __, ...same } = TRUMPET
    const count: CountQuestion = { ...HAMMER, ...same, type: 'fact', difficulty: 'very hard' }
    expect(questionKey(count)).not.toBe(questionKey(TRUMPET))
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

  it('shows mulligan questions on their own, each with its difficulty, and marks a bad one', async () => {
    const cards = [shown('Drakloak'), shown('Switch'), shown('Ultra Ball')]
    const mulligan: ArchetypeQuestion = { ...DRAGAPULT, type: 'mulligan', cards }
    const sheet = await build(DRAGAPULT, mulligan, { ...EASY, type: 'mulligan', cards })
    expect(await sheet.mark(mulligan, true, 'Unclear')).toBe(200)
    const html = await sheet.page('?sort=mulligan')
    expect(html).toContain('<a href="/?sort=mulligan" aria-current="page">Mulligan (2)</a>')
    expect(html.match(/<section /g)).toHaveLength(2)
    expect(html).toContain('(Mulligan, medium): Your opponent mulligans. Which deck is this?')
    expect(html).toContain('(Mulligan, easy): Your opponent mulligans. Which deck is this?')
    expect(html.match(/ checked/g)).toHaveLength(1)
    expect(html).toContain('Unclear')
    expect(await sheet.page('?sort=medium')).not.toContain('Unclear')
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
