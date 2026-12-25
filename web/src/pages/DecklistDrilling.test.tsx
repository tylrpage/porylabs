import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureCards, fixtureFetch } from '../cards/fixture.ts'
import { type DailyFile, dayAfter, dayOf } from '../drill/daily.ts'
import type { EndlessAsk, EndlessBatch, EndlessHistory } from '../drill/endless.ts'
import type { Drill } from '../drill/question.ts'
import DrillPage from '../dev/DrillPage.tsx'
import DecklistDrilling from './DecklistDrilling.tsx'

// Before anything loads the cards, which are kept.
const SMALL = 'https://assets.tcgdex.net/en/me/me01/131/low.webp'
fixtureCards.find((c) => c.name === 'Ultra Ball')!.image = SMALL

const cards = [
  { print: 'MEG-131', count: 2 },
  { print: 'TEF-157', count: 1 },
]
const typed: Drill = {
  type: 'archetype',
  archetype: 'Dragapult',
  card: null,
  otherCard: null,
  difficulty: 'medium',
  question: {
    cards,
    answers: ['Dragapult'],
    odds: [0.9],
    // Of the decks below: Crustle, then Dragapult.
    misfits: [[[0], [4, 92]], null],
    why: 'Ultra Ball says it.',
  },
}
const energy: Drill = {
  type: 'energy',
  archetype: 'Crustle',
  card: 'Basic Fire Energy',
  otherCard: null,
  difficulty: 'very hard',
  question: {
    cards,
    answers: [8, 9],
    kinds: ['SVE-2'],
    spread: [
      { count: 8, share: 0.6 },
      { count: 9, share: 0.3 },
      { count: 12, share: 0.1 },
    ],
    why: '90% of Crustle decks play 8 or 9.',
    funFact: 'Decks with Eri play more.',
  },
}
const today = dayOf(Date.now())
const decks = ['Crustle', 'Dragapult']
const source = { lists: 9429, tournaments: 46, from: '2026-11-07', to: '2026-12-22' }
const file: DailyFile = {
  dailies: [
    { day: today, questions: [typed, energy], decks, source },
    { day: dayAfter(today), questions: [energy, typed], decks, source },
  ],
  decks,
  ranks: ['Dragapult', 'Crustle'],
  source,
  samples: [],
}

/** What the server was asked for in endless, in order. */
let asks: EndlessAsk[] = []
/** The server: one mixed batch, always in this order (functions/api/drill/endless.ts). */
function endless(ask: EndlessAsk): EndlessBatch {
  asks.push(ask)
  const all = [typed, energy]
  const { deck, difficulty } = ask.filter
  const fits = all.filter((q) =>
    deck ? q === energy && q.archetype === deck : !difficulty || q.difficulty === difficulty,
  )
  return {
    set: 1,
    decks,
    toAsk: ['Crustle'],
    source,
    questions: ask.more ? fits : [],
    about: ask.things.map((t) => all.filter((q) => q.type === t.type)),
  }
}
const savedEndless = () =>
  JSON.parse(localStorage.getItem('porylabs.drill.endless')!) as EndlessHistory

async function open(status = 200, page = <DecklistDrilling mode="daily" />) {
  const cardsFetch = fixtureFetch()
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      const answer = (body: unknown) => new Response(JSON.stringify(body), { status })
      if (url === '/dev-data/dailies.json') return answer(file)
      if (url === '/api/drill/endless')
        return answer(endless(JSON.parse(init!.body as string) as EndlessAsk))
      const day = /^\/api\/drill\/daily\?day=(.*)$/.exec(url)?.[1]
      return day ? answer(file.dailies.find((d) => d.day === day)) : cardsFetch(url)
    }),
  )
  return render(<MemoryRouter>{page}</MemoryRouter>)
}
const pickCrustle = async () => {
  fireEvent.change(await screen.findByRole('textbox', { name: 'Type a deck' }), {
    target: { value: 'crus' },
  })
  fireEvent.click(screen.getByRole('button', { name: 'Crustle' }))
}
const answerEight = () => {
  fireEvent.change(screen.getByRole('textbox', { name: 'How many?' }), { target: { value: '8' } })
  fireEvent.click(screen.getByRole('button', { name: 'Answer' }))
}

describe('the daily', () => {
  beforeEach(() => localStorage.clear())

  it('says nothing of the answer before one is given, then what is right, why, and why not the one picked', async () => {
    await open()
    expect(await screen.findByRole('heading', { name: 'Which deck is this?' })).toBeInTheDocument()
    expect(screen.queryByText('Ultra Ball says it.')).not.toBeInTheDocument()
    await pickCrustle()
    expect(screen.getByRole('status')).toHaveTextContent('Wrong')
    expect(screen.getByRole('button', { name: /Right Dragapult 90%/ })).toBeDisabled()
    expect(screen.getByText('Ultra Ball says it.')).toBeInTheDocument()
    expect(
      screen.getByText('Not Crustle: 4% of its lists play Ultra Ball (92% of Dragapult lists do).'),
    ).toBeInTheDocument()
  })

  it('goes on to the next question, shows the spread of a count, and ends with the score', async () => {
    const writeText = vi.fn(async () => {})
    vi.stubGlobal(
      'navigator',
      Object.assign(Object.create(navigator), { clipboard: { writeText } }),
    )
    await open()
    await pickCrustle()
    fireEvent.click(screen.getByRole('button', { name: 'Next' }))
    expect(
      screen.getByRole('heading', {
        name: 'How many Basic Fire Energy does this Crustle deck play?',
      }),
    ).toBeInTheDocument()
    answerEight()
    expect(screen.getByRole('status')).toHaveTextContent('Right')
    expect(
      screen.getByRole('img', {
        name: 'Lists that play each count: 8: 60%, 9: 30%, 12: 10%. You: 8',
      }),
    ).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'See your result' }))
    expect(screen.getByRole('heading', { name: '1 of 2 right' })).toBeInTheDocument()
    expect(screen.getByText(/in a row/)).toHaveTextContent('1 day in a row')
    fireEvent.click(screen.getByRole('button', { name: 'Copy result' }))
    expect(await screen.findByRole('button', { name: 'Copied' })).toBeInTheDocument()
    expect(writeText).toHaveBeenCalledWith(expect.stringContaining('🟥🟩 1/2'))
  })

  it('goes on where it was left, and shows a question again from the result', async () => {
    const first = await open()
    await pickCrustle()
    first.unmount()
    await open()
    expect(await screen.findByRole('heading', { name: /How many/ })).toBeInTheDocument()
    answerEight()
    fireEvent.click(screen.getByRole('button', { name: 'See your result' }))
    const squares = within(screen.getByRole('list', { name: 'Questions' }))
    fireEvent.click(squares.getByRole('button', { name: 'Question 1: Wrong' }))
    expect(screen.getByText('Ultra Ball says it.')).toBeInTheDocument()
  })

  it("leaves yesterday's unfinished one behind", async () => {
    const current = { day: dayAfter(today, -1), answers: ['Crustle'] }
    localStorage.setItem('porylabs.drill.daily', JSON.stringify({ current, finished: {} }))
    await open()
    expect(await screen.findByRole('heading', { name: 'Which deck is this?' })).toBeInTheDocument()
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
  })

  it('shows every copy as a card, and says how many more decks match what is typed (owner, 2026-12-24)', async () => {
    const [first] = file.dailies
    first.decks = [...Array.from({ length: 10 }, (_, i) => `Mega ${i}`), 'Ogerpon Meganium']
    try {
      await open()
      fireEvent.change(await screen.findByRole('textbox', { name: 'Type a deck' }), {
        target: { value: 'mega' },
      })
      const shown = within(screen.getByRole('list', { name: 'Cards shown' }))
      expect(shown.getAllByRole('listitem')).toHaveLength(3)
      // 8 of the 11 without a mouse.
      expect(screen.getByText('3 more: keep typing')).toBeTruthy()
      fireEvent.change(screen.getByRole('textbox', { name: 'Type a deck' }), {
        target: { value: 'megan' },
      })
      expect(screen.queryByText(/more: keep typing/)).toBeNull()
      expect(screen.getByRole('button', { name: 'Ogerpon Meganium' })).toBeTruthy()
    } finally {
      first.decks = decks
    }
  })

  it('picks the first deck found with Enter, and nothing when none is (owner, 2026-12-24)', async () => {
    await open()
    const box = await screen.findByRole('textbox', { name: 'Type a deck' })
    fireEvent.change(box, { target: { value: 'zzz' } })
    fireEvent.submit(box.closest('form')!)
    expect(screen.queryByText('Wrong')).toBeNull()
    // Both decks have an r: Crustle is first.
    fireEvent.change(box, { target: { value: 'r' } })
    fireEvent.submit(box.closest('form')!)
    expect(screen.getByText('Wrong')).toBeTruthy()
    expect(screen.getByRole('button', { name: /Wrong Crustle/ })).toBeTruthy()
  })

  it('opens a card at full resolution, and the small one if that fails (owner, 2026-12-24)', async () => {
    await open()
    const list = within(await screen.findByRole('list', { name: 'Cards shown' }))
    const [card] = list.getAllByRole('button')
    fireEvent.click(card)
    const big = () => within(screen.getByRole('dialog')).getByRole('img') as HTMLImageElement
    expect(big().src).toBe('https://assets.tcgdex.net/en/me/me01/131/high.webp')
    fireEvent.error(big())
    expect(big().src).toBe(SMALL)
  })

  it('starts in the box with a mouse, and at the question without one', async () => {
    const { unmount } = await open()
    await screen.findByRole('textbox', { name: 'Type a deck' })
    expect(document.activeElement).toBe(
      screen.getByRole('heading', { name: 'Which deck is this?' }),
    )
    unmount()
    vi.stubGlobal('matchMedia', () => ({
      matches: true,
      addEventListener: () => {},
      removeEventListener: () => {},
    }))
    try {
      await open()
      const box = await screen.findByRole('textbox', { name: 'Type a deck' })
      expect(document.activeElement).toBe(box)
    } finally {
      vi.stubGlobal('matchMedia', undefined)
    }
  })

  it('has Next ready for Enter once answered, but not for an Enter held down (owner, 2026-12-24)', async () => {
    await open()
    await pickCrustle()
    const next = screen.getByRole('button', { name: 'Next' })
    expect(document.activeElement).toBe(next)
    // fireEvent says false when the key's own action is prevented.
    expect(fireEvent.keyDown(next, { key: 'Enter', repeat: true })).toBe(false)
    expect(fireEvent.keyDown(next, { key: 'Enter' })).toBe(true)
  })

  it.each([
    ['stays put when the run starts in view', 100, 0],
    ['goes back up to the run when its start is out of view', -100, 1],
  ])('%s, on the next question (owner, 2026-12-24)', async (_, top, times) => {
    const scroll = vi.fn()
    Element.prototype.scrollIntoView = scroll
    const rect = vi
      .spyOn(Element.prototype, 'getBoundingClientRect')
      .mockReturnValue(new DOMRect(0, top, 300, 800))
    try {
      await open()
      await pickCrustle()
      fireEvent.click(screen.getByRole('button', { name: 'Next' }))
      expect(scroll).toHaveBeenCalledTimes(times)
    } finally {
      rect.mockRestore()
      Reflect.deleteProperty(Element.prototype, 'scrollIntoView')
    }
  })

  it('picks a count of 0 to 4 with its number key (owner, 2026-12-24)', async () => {
    const [first] = file.dailies
    const before = first.questions
    first.questions = [
      {
        ...energy,
        type: 'count',
        question: { ...energy.question, answers: [2], spread: [{ count: 2, share: 1 }] },
      },
      typed,
    ]
    try {
      await open()
      await screen.findByRole('button', { name: '2' })
      fireEvent.keyDown(document.body, { key: '5' })
      fireEvent.keyDown(document.body, { key: '2', ctrlKey: true })
      expect(screen.getByRole('status')).toBeEmptyDOMElement()
      fireEvent.keyDown(document.body, { key: '2' })
      expect(screen.getByRole('status')).toHaveTextContent('Right')
      // A second key changes nothing.
      fireEvent.keyDown(document.body, { key: '3' })
      expect(screen.getByRole('status')).toHaveTextContent('Right')
    } finally {
      first.questions = before
    }
  })

  it('numbers the choices, and picks one with its key (owner, 2026-12-24)', async () => {
    const [first] = file.dailies
    const before = first.questions
    const choices = ['Alakazam', 'Crustle', 'Dragapult', 'Greninja']
    first.questions = [
      {
        ...typed,
        difficulty: 'easy',
        question: { ...typed.question, choices, odds: [0, 0, 1, 0], misfits: [] },
      },
    ]
    try {
      await open()
      const third = await screen.findByRole('button', { name: 'Dragapult' })
      expect(third).toHaveTextContent('3 Dragapult')
      // Each with its icon, from porylabs itself (owner, 2026-12-24).
      const icons = [...third.querySelectorAll('img')].map((img) => img.getAttribute('src'))
      expect(icons).toEqual(['/deck-icons/887.png'])
      for (const key of ['0', '5']) fireEvent.keyDown(document.body, { key })
      expect(screen.getByRole('status')).toBeEmptyDOMElement()
      fireEvent.keyDown(document.body, { key: '3' })
      expect(screen.getByRole('status')).toHaveTextContent('Right')
    } finally {
      first.questions = before
    }
  })

  it('credits Limitless with a link, and loads nothing from them (owner, 2026-12-24)', async () => {
    const { container } = await open()
    await pickCrustle()
    const link = screen.getByRole('link', { name: 'Limitless' })
    expect(link).toHaveAttribute('href', 'https://play.limitlesstcg.com')
    expect(link.parentElement).toHaveTextContent(
      "Based on 9,429 decklists from 46 online tournaments on Limitless, November 7 to December 22, 2026. porylabs isn't affiliated with or endorsed by Limitless.",
    )
    expect(container.innerHTML).not.toContain('limitlesstcg.net')
  })

  it('says a fun fact only once answered, apart from the why', async () => {
    await open()
    await pickCrustle()
    fireEvent.click(screen.getByRole('button', { name: 'Next' }))
    expect(screen.queryByText(/Fun fact/)).toBeNull()
    answerEight()
    expect(screen.getByText('90% of Crustle decks play 8 or 9.')).toBeTruthy()
    expect(screen.getByText('Fun fact:').parentElement!.textContent).toBe(
      'Fun fact: Decks with Eri play more.',
    )
  })

  it('says so when the questions are missing, and can try again', async () => {
    await open(500)
    expect(await screen.findByRole('alert')).toHaveTextContent(
      "The questions couldn't be loaded. Try again shortly.",
    )
    await open()
    fireEvent.click(screen.getAllByRole('button', { name: 'Try again' })[0])
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
  })

  it('says so when there is no daily for the date', async () => {
    await open(404)
    expect(await screen.findByText(/no daily for today/)).toBeInTheDocument()
  })

  it('asks search engines to leave the page out', async () => {
    await open()
    expect(document.querySelector('meta[name="robots"]')).toHaveAttribute('content', 'noindex')
  })
})

describe('endless', () => {
  beforeEach(() => {
    localStorage.clear()
    asks = []
  })
  const openEndless = () => open(200, <DecklistDrilling mode="endless" />)
  const score = () =>
    ['Right', 'Answered', 'Streak'].map(
      (name) => screen.getByText(name, { selector: 'dt' }).nextElementSibling!.textContent,
    )

  it('asks one question after another, and keeps the score', async () => {
    const first = await openEndless()
    await pickCrustle()
    expect(score()).toEqual(['0', '1', '0'])
    fireEvent.click(screen.getByRole('button', { name: 'Next' }))
    answerEight()
    expect(score()).toEqual(['1', '2', '1'])
    // Round again: there is always another.
    fireEvent.click(screen.getByRole('button', { name: 'Next' }))
    expect(await screen.findByRole('heading', { name: 'Which deck is this?' })).toBeInTheDocument()
    first.unmount()
    await openEndless()
    await screen.findByRole('textbox')
    expect(score()).toEqual(['1', '2', '1'])
  })

  it('keeps to one deck, with questions that name it, and remembers that', async () => {
    const first = await openEndless()
    fireEvent.change(await screen.findByRole('combobox', { name: 'Decks' }), {
      target: { value: 'Crustle' },
    })
    expect(await screen.findByRole('heading', { name: /this Crustle deck/ })).toBeInTheDocument()
    expect(screen.queryByRole('combobox', { name: 'Difficulty' })).toBeNull()
    expect(score()).toEqual(['0', '0', '0'])
    first.unmount()
    await openEndless()
    expect(await screen.findByRole('combobox', { name: 'Decks' })).toHaveValue('Crustle')
  })

  it('says so when nothing is that hard, and goes on with another difficulty', async () => {
    await openEndless()
    const box = await screen.findByRole('combobox', { name: 'Difficulty' })
    fireEvent.change(box, { target: { value: 'easy' } })
    expect(await screen.findByText(/no questions like that today/)).toBeInTheDocument()
    fireEvent.change(box, { target: { value: 'medium' } })
    expect(await screen.findByRole('heading', { name: 'Which deck is this?' })).toBeInTheDocument()
  })

  it('leaves a deck that is gone from the set, and asks about all of them', async () => {
    localStorage.setItem(
      'porylabs.drill.endless',
      JSON.stringify({ misses: [], filter: { deck: 'Gone' } }),
    )
    await openEndless()
    expect(await screen.findByRole('combobox', { name: 'Decks' })).toHaveValue('')
    expect(await screen.findByRole('textbox')).toBeInTheDocument()
    expect(asks.map((a) => a.filter)).toEqual([{ deck: 'Gone' }, {}])
  })

  it('says so when no more can be fetched, only once there is no question left', async () => {
    await openEndless()
    await screen.findByRole('textbox')
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => Promise.reject(new TypeError('offline'))),
    )
    await pickCrustle()
    fireEvent.click(screen.getByRole('button', { name: 'Next' }))
    expect(screen.queryByRole('alert')).toBeNull()
    answerEight()
    fireEvent.click(await screen.findByRole('button', { name: 'Next' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('you may be offline')
    expect(score()).toEqual(['1', '2', '1'])
  })

  it("brings back a daily's misses, and doesn't count its answers", async () => {
    await open()
    await pickCrustle()
    fireEvent.click(screen.getByRole('button', { name: 'Next' }))
    answerEight()
    const saved = savedEndless()
    expect(saved).toMatchObject({ right: 0, answered: 0, streak: 0 })
    expect(saved.misses.map((m) => m.thing.archetype)).toEqual(['Dragapult'])
    fireEvent.click(screen.getByRole('button', { name: 'See your result' }))
    expect(screen.getByRole('link', { name: 'Keep drilling' })).toHaveAttribute(
      'href',
      '/decklist-drilling/endless',
    )
  })
})

describe('the developing page', () => {
  beforeEach(() => localStorage.clear())

  it('plays any day over and over without touching what the real page saved, and can reset that', async () => {
    localStorage.setItem('porylabs.drill.daily', '{"finished":{}}')
    await open(200, <DrillPage />)
    await pickCrustle()
    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
    fireEvent.change(screen.getByRole('combobox', { name: 'Questions to play' }), {
      target: { value: dayAfter(today) },
    })
    expect(screen.getByRole('heading', { name: /How many/ })).toBeInTheDocument()
    expect(localStorage.getItem('porylabs.drill.daily')).toBe('{"finished":{}}')
    expect(localStorage.getItem('porylabs.drill.endless')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Reset the real page' }))
    expect(localStorage.getItem('porylabs.drill.daily')).toBeNull()
  })
})
