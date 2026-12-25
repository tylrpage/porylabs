import { type ReactNode, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { CardDb } from '../cards/db.ts'
import { printLabel } from '../cards/ids.ts'
import useCardImage, { highResImage } from '../components/useCardImage.ts'
import Dialog from '../replay/Dialog.tsx'
import { useLatest } from '../replay/hooks.ts'
import deckIcons from './deckIcons.json'
import Mark from './Mark.tsx'
import {
  type Answer,
  asksText,
  countsText,
  type Drill,
  isRight,
  isUpTo4,
  misfitLine,
  percent,
  shareText,
  spreadText,
} from './question.ts'
import Spread from './Spread.tsx'

/** Every deck that can be picked, by name. */
export interface Decks {
  decks: string[]
}

/** A mouse, so a keyboard: typing needs no on-screen one, which would cover the cards. */
const hasMouse = () =>
  typeof window.matchMedia === 'function' &&
  window.matchMedia('(hover: hover) and (pointer: fine)').matches

/**
 * One drill question: the cards shown, what it asks, and its answers. Once there is an `answer`, also
 * which were right and why, then `next`. Mount it per question (keyed).
 */
export default function DrillQuestion({
  drill,
  db,
  decks,
  answer,
  onAnswer,
  next,
}: {
  drill: Drill
  db: CardDb
  decks: Decks
  answer: Answer | undefined
  onAnswer: (answer: Answer) => void
  next: ReactNode
}) {
  const { type, question } = drill
  const heading = useRef<HTMLHeadingElement>(null)
  const section = useRef<HTMLElement>(null)
  const asks = useId()
  // Ready to type where there is a box for it (it is described by the question's words); else keyboard and
  // screen reader users start at the words.
  useLayoutEffect(() => {
    const box = hasMouse() ? section.current?.querySelector('input') : null
    ;(box ?? heading.current)?.focus({ preventScroll: true })
  }, [])
  // Once answered, Enter goes on (owner, 2026-12-24). A question opened again starts at its words.
  const isDone = answer !== undefined
  const wasDone = useRef(isDone)
  useLayoutEffect(() => {
    if (isDone && !wasDone.current)
      section.current
        ?.querySelector<HTMLButtonElement>('.drill-why > button')
        ?.focus({ preventScroll: true })
    wasDone.current = isDone
  }, [isDone])
  // Holding Enter down to answer doesn't also go on, past the why.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Enter' && e.repeat) e.preventDefault()
    }
    const el = section.current
    el?.addEventListener('keydown', onKey)
    return () => el?.removeEventListener('keydown', onKey)
  }, [])
  const isDeck = type === 'archetype' || type === 'mulligan'
  const misfit = isDeck && answer !== undefined && misfitLine(decks, drill, String(answer), db)
  return (
    <section ref={section} className="drill">
      <ul className="drill-cards" aria-label="Cards shown">
        {/* Every copy is a card of its own (owner, 2026-12-24). */}
        {question.cards.flatMap(({ print, count }) =>
          Array.from({ length: count }, (_, i) => (
            <li key={`${print} ${i}`}>
              <CardPicture print={print} db={db} />
            </li>
          )),
        )}
      </ul>
      <h2 id={asks} ref={heading} tabIndex={-1}>
        {asksText(drill, db)}
      </h2>
      {!!question.kinds?.length && (
        <ul className="drill-cards counted" aria-label="Counted">
          {question.kinds.map((print) => (
            <li key={print}>
              <CardPicture print={print} db={db} />
            </li>
          ))}
        </ul>
      )}
      {type === 'tech' ? (
        <CardChoices drill={drill} db={db} answer={answer} onAnswer={onAnswer} />
      ) : !isDeck ? (
        isUpTo4(drill) ? (
          <Options
            drill={drill}
            options={[0, 1, 2, 3, 4].map((n) => ({ value: n, label: n }))}
            answer={answer}
            onAnswer={onAnswer}
            className="counts"
            keys="as labelled"
          />
        ) : (
          <TypedCount asks={asks} drill={drill} answer={answer} onAnswer={onAnswer} />
        )
      ) : question.choices ? (
        <Options
          drill={drill}
          options={(question.choices as string[]).map((name, i) => ({
            value: name,
            label: <DeckLabel name={name} />,
            share: percent(question.odds![i]),
          }))}
          answer={answer}
          onAnswer={onAnswer}
          className="decks"
          keys="numbered"
        />
      ) : (
        <TypedDeck asks={asks} drill={drill} decks={decks} answer={answer} onAnswer={onAnswer} />
      )}
      {/* There from the start, so screen readers say it when it fills. */}
      <output className="drill-result">
        {answer !== undefined &&
          (isRight(drill, answer) ? (
            <strong className="right">Right</strong>
          ) : (
            <strong className="wrong">Wrong</strong>
          ))}
      </output>
      {answer !== undefined && (
        <div className="drill-why">
          {question.why && <p>{question.why}</p>}
          {misfit && <p>{misfit}</p>}
          {question.spread && (
            <figure>
              <figcaption className="muted small">{spreadText(drill, db)}</figcaption>
              <Spread type={type} question={question} given={Number(answer)} />
            </figure>
          )}
          {/* After the answer is explained: it doesn't rest on this (owner, 2026-12-24). */}
          {question.funFact && (
            <p className="drill-fun">
              <strong>Fun fact:</strong> {question.funFact}
            </p>
          )}
          {next}
        </div>
      )}
    </section>
  )
}

/** A card as its picture. A tap opens it big, since many fit a phone only when small. */
function CardPicture({ print, db }: { print: string; db: CardDb }) {
  const [open, setOpen] = useState(false)
  const name = db.cardOfPrint(print)?.name ?? print
  return (
    <>
      <button type="button" className="drill-card" aria-label={name} onClick={() => setOpen(true)}>
        <CardImage print={print} db={db} />
      </button>
      {open && <CloseUp print={print} db={db} onClose={() => setOpen(false)} />}
    </>
  )
}

function CloseUp({ print, db, onClose }: { print: string; db: CardDb; onClose: () => void }) {
  return (
    <Dialog
      label={db.cardOfPrint(print)?.name ?? print}
      className="drill-close-up"
      onClose={onClose}
    >
      <CardImage print={print} db={db} big />
    </Dialog>
  )
}

function CardImage({ print, db, big }: { print: string; db: CardDb; big?: true }) {
  const card = db.cardOfPrint(print)
  const image = useCardImage(card)
  const [noHigh, setNoHigh] = useState(false)
  if (!image.src)
    return (
      <span className="drill-no-image">
        {card?.name ?? 'Unknown card'} <small>{printLabel(print)}</small>
      </span>
    )
  // Big, it is the full resolution one, over the small one until it loads, or instead of it if it can't.
  const high = big && !noHigh ? highResImage(image.src) : undefined
  return (
    <img
      key={high ?? image.src}
      src={high ?? image.src}
      style={high ? { backgroundImage: `url("${image.src}")` } : undefined}
      alt={card!.name}
      onError={high ? () => setNoHigh(true) : image.onError}
    />
  )
}

/** A deck's name after its Pokémon's sprites, or alone for a deck newer than the list of them. */
function DeckLabel({ name }: { name: string }) {
  const sprites = (deckIcons as Record<string, number[]>)[name]
  return (
    <span className="drill-deck">
      {sprites && (
        <span className="drill-deck-icons">
          {sprites.map((number) => (
            <img key={number} src={`/deck-icons/${number}.png`} alt="" width={96} height={96} />
          ))}
        </span>
      )}
      {name}
    </span>
  )
}

interface Option {
  value: Answer
  label: ReactNode
  /** Shown on it once answered. */
  share?: string
  /** What a click does once answered: nothing if there is none. */
  open?: () => void
}

/** Answers to click. Once answered, the right ones and a wrong pick are marked. */
function Options({
  drill,
  options,
  answer,
  onAnswer,
  className = '',
  keys,
  children,
}: {
  drill: Drill
  options: Option[]
  answer: Answer | undefined
  onAnswer: (answer: Answer) => void
  className?: string
  /** Number keys pick them too: from 1, with the number on each, or a count by its own. */
  keys?: 'numbered' | 'as labelled'
  children?: ReactNode
}) {
  const isDone = answer !== undefined
  const keyOf = (i: number) => keys && (keys === 'numbered' ? `${i + 1}` : `${options[i].value}`)
  const press = useLatest((key: string) => {
    const at = options.findIndex((_, i) => keyOf(i) === key)
    if (at >= 0) onAnswer(options[at].value)
  })
  const hasKeys = !!keys && !isDone
  useEffect(() => {
    if (!hasKeys) return
    const onKey = (e: KeyboardEvent) => {
      if (e.repeat || e.ctrlKey || e.altKey || e.metaKey) return
      // Not while typing somewhere else, or with a card open.
      if (e.target instanceof Element && e.target.closest('input, textarea, select, dialog')) return
      press.current(e.key)
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [hasKeys, press])
  return (
    <div className={`drill-options ${className}`}>
      {options.map(({ value, label, share, open }, i) => {
        const right = isRight(drill, value)
        const shows = isDone && (right || value === answer)
        return (
          <button
            key={value}
            type="button"
            aria-keyshortcuts={keyOf(i)}
            className={shows ? (right ? 'right' : 'wrong') : undefined}
            disabled={isDone && !open}
            onClick={() => (isDone ? open?.() : onAnswer(value))}
          >
            {/* The spaces are for screen readers: the parts are apart anyway. */}
            {shows ? (
              <Mark right={right} />
            ) : (
              keys === 'numbered' && (
                <span className="drill-key" aria-hidden="true">
                  {keyOf(i)}
                </span>
              )
            )}{' '}
            {label} {isDone && share && <span className="drill-share">{share}</span>}
          </button>
        )
      })}
      {children}
    </div>
  )
}

/** A tech question's four cards. Once answered, a click opens one big. */
function CardChoices({
  drill,
  db,
  answer,
  onAnswer,
}: {
  drill: Drill
  db: CardDb
  answer: Answer | undefined
  onAnswer: (answer: Answer) => void
}) {
  const choices = drill.question.choices as { print: string; name: string }[]
  const [opened, setOpened] = useState<string>()
  return (
    <>
      <Options
        drill={drill}
        options={choices.map(({ print, name }, i) => ({
          value: name,
          label: (
            <span className="drill-choice-card">
              <CardImage print={print} db={db} />
              <span>{name}</span>
            </span>
          ),
          share: shareText(drill.question.shares![i]),
          open: () => setOpened(print),
        }))}
        answer={answer}
        onAnswer={onAnswer}
        className="cards"
        keys="numbered"
      />
      {opened && <CloseUp print={opened} db={db} onClose={() => setOpened(undefined)} />}
    </>
  )
}

/** Decks offered while typing: with a mouse, enough for every one with "mega" in its name. */
const MOST_FOUND = { mouse: 15, touch: 8 }

/** Typing narrows every archetype down to a few to pick from. */
function TypedDeck({
  asks,
  drill,
  decks: { decks },
  answer,
  onAnswer,
}: {
  /** The id of the question's words. */
  asks: string
  drill: Drill
  decks: Decks
  answer: Answer | undefined
  onAnswer: (answer: Answer) => void
}) {
  const [text, setText] = useState('')
  const words = text.toLowerCase().split(' ').filter(Boolean)
  const matching = words.length
    ? decks.filter((d) => words.every((w) => d.toLowerCase().includes(w)))
    : []
  const found = matching.slice(0, hasMouse() ? MOST_FOUND.mouse : MOST_FOUND.touch)
  const more = matching.length - found.length
  const { answers, odds } = drill.question
  const rights = answers as string[]
  const shown = answer === undefined ? found : [...new Set([...rights, String(answer)])]
  return (
    <>
      {answer === undefined && (
        <form
          onSubmit={(e) => {
            e.preventDefault()
            // The first one, which looks chosen while typing.
            if (found.length) onAnswer(found[0])
          }}
        >
          <input
            aria-label="Type a deck"
            aria-describedby={asks}
            placeholder="Deck archetype"
            className="drill-typed"
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            enterKeyHint="done"
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
        </form>
      )}
      <Options
        drill={drill}
        options={shown.map((name) => ({
          value: name,
          label: <DeckLabel name={name} />,
          share: rights.includes(name) ? percent(odds![rights.indexOf(name)]) : undefined,
        }))}
        answer={answer}
        onAnswer={onAnswer}
      >
        {answer === undefined && more > 0 && (
          <p className="drill-more muted">{more} more: keep typing</p>
        )}
      </Options>
      {answer === undefined && words.length > 0 && !found.length && (
        <p className="muted">No deck by that name</p>
      )}
    </>
  )
}

/** How much Energy: a number, since it goes well above 4. */
function TypedCount({
  asks,
  drill,
  answer,
  onAnswer,
}: {
  asks: string
  drill: Drill
  answer: Answer | undefined
  onAnswer: (answer: Answer) => void
}) {
  const [text, setText] = useState('')
  if (answer !== undefined)
    return (
      <p>
        You said {answer}. {isRight(drill, answer) ? 'What counts as right' : 'Right'}:{' '}
        <strong>{countsText(drill.question.answers as number[])}</strong>
      </p>
    )
  const isCount = /^\d{1,2}$/.test(text.trim()) && Number(text) <= 60
  return (
    <form
      className="drill-number"
      onSubmit={(e) => {
        e.preventDefault()
        if (isCount) onAnswer(Number(text))
      }}
    >
      <input
        aria-label="How many?"
        aria-describedby={asks}
        placeholder="0"
        inputMode="numeric"
        autoComplete="off"
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <button type="submit" className="primary" disabled={!isCount}>
        Answer
      </button>
    </form>
  )
}
