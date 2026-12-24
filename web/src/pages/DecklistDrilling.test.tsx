import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureCards, fixtureFetch } from '../cards/fixture.ts'
import { type DailyFile, dayAfter, dayOf } from '../drill/daily.ts'
import type { Drill } from '../drill/question.ts'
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
const file: DailyFile = {
  dailies: [
    { day: today, questions: [typed, energy] },
    { day: dayAfter(today), questions: [energy, typed] },
  ],
  decks: ['Crustle', 'Dragapult'],
  icons: {},
  ranks: ['Dragapult', 'Crustle'],
  source: { lists: 9429, tournaments: 46, from: '2026-11-07', to: '2026-12-22' },
  samples: [],
}

async function open(status = 200) {
  const cardsFetch = fixtureFetch()
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) =>
      url.startsWith('/dev-data')
        ? new Response(JSON.stringify(file), { status })
        : cardsFetch(url),
    ),
  )
  return render(<DecklistDrilling />)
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
    const decks = file.decks
    file.decks = [...Array.from({ length: 10 }, (_, i) => `Mega ${i}`), 'Ogerpon Meganium']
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
      file.decks = decks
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
      for (const key of ['0', '5']) fireEvent.keyDown(document.body, { key })
      expect(screen.getByRole('status')).toBeEmptyDOMElement()
      fireEvent.keyDown(document.body, { key: '3' })
      expect(screen.getByRole('status')).toHaveTextContent('Right')
    } finally {
      first.questions = before
    }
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
    await open(404)
    expect(await screen.findByRole('alert')).toHaveTextContent('npm run drill-dailies')
    await open()
    fireEvent.click(screen.getAllByRole('button', { name: 'Try again' })[0])
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
  })
})
