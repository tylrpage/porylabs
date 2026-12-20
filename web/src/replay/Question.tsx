// An import question (docs/live-import.md, Question screen): the banner that replaces the
// toolbar, and the panel that folds down from it over the board for options that aren't cards
// on the board (a print).
import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from 'react'
import { flushSync } from 'react-dom'
import { useBalancedGrid } from '../components/useBalancedGrid.ts'
import type { Pick } from '../game/types/Pick'
import type { PrintsQuestion } from '../game/types/PrintsQuestion'
import type { Question } from '../game/types/Question'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import { cardName } from './steps.ts'

const cls = (...names: (string | false | undefined)[]) => names.filter(Boolean).join(' ')
/** The least the options reach below the banner, so a row of cards always shows. */
const MIN_BELOW = 176

/** One step of an import (the prize question or a card question), as the banner shows it. */
export interface BannerStep {
  prompt: string
  /** The line under the prompt: the Live log line it comes from, or a hint. */
  line?: ReactNode
  /** 0-based. */
  index: number
  count: number
  /** Something is confirmed (or nothing needs to be): Next is enabled and highlighted. */
  ready: boolean
  back(): void
  next(): void
  /** Picks the first options that fit the game and moves on; absent where nothing needs
   *  picking. */
  skip?(): void
  /** A skip is still finding options that fit. */
  skipping?: boolean
}

/** A card question: what it asks and the pick so far. */
export interface Asking {
  question: Question
  /** The confirmed pick, if any. */
  picked: Pick | null
  confirm(pick: Pick): void
}

/** A question answered off the board: its options fold out of the banner over the board,
 *  like the note bar: a tap on the banner unfolds them, a tap anywhere else folds them. */
export interface BannerOptions {
  open: boolean
  onOpen(open: boolean): void
  content: ReactNode
  /** The options as a grid reaching down to the middle of your Bench, so they all show without
   *  scrolling sideways (the prize question: the board isn't what it asks about). */
  grid?: boolean
}

/** Back to the question's place on the board, from wherever the timeline was moved. */
export interface ToQuestion {
  /** The board is at the question already. */
  here: boolean
  go(): void
}

export function QuestionBanner({
  step,
  toQuestion,
  options,
}: {
  step: BannerStep
  toQuestion?: ToQuestion
  options?: BannerOptions
}) {
  const last = step.index === step.count - 1
  const banner = useRef<HTMLElement>(null)
  const open = options?.open ?? false
  const grid = options?.grid ?? false
  const place = useOptionsPlace(banner, open, grid)
  const onOpen = options?.onOpen
  // A tap anywhere but the banner and its options folds them (not in a dialog: a close-up
  // opened from an option, or Report).
  useEffect(() => {
    if (!open || !onOpen) return
    const away = (e: PointerEvent) => {
      const t = e.target
      if (!(t instanceof Element) || banner.current?.contains(t) || t.closest('dialog')) return
      onOpen(false)
    }
    document.addEventListener('pointerdown', away)
    return () => document.removeEventListener('pointerdown', away)
  }, [open, onOpen])
  const tip = useId()
  const goTip = useId()
  return (
    <section
      ref={banner}
      className={cls('question-banner cut', options && 'folds', open && 'open')}
      aria-label="Import question"
    >
      {/* The whole banner, behind its buttons and text: a tap on it unfolds the options (or
          folds them). */}
      {options && (
        <button
          type="button"
          className="banner-fold"
          aria-expanded={open}
          aria-label={open ? 'Fold the options' : 'Show the options'}
          onClick={() => options.onOpen(!open)}
        />
      )}
      {/* On the first question, Back returns to the intro. */}
      <button type="button" onClick={step.back}>
        Back
      </button>
      <div className="question-text">
        <strong>{step.prompt}</strong>
        {step.line && <span className="question-line">{step.line}</span>}
      </div>
      <span className="question-count">
        {step.index + 1} of {step.count}
      </span>
      {/* Only away from the question. */}
      {toQuestion && !toQuestion.here && (
        <span className="banner-tip-wrap">
          <button
            type="button"
            aria-describedby={goTip}
            onClick={toQuestion.go}
            onKeyDown={(e) => {
              if (e.key === 'Escape') e.currentTarget.blur()
            }}
          >
            Return to question
          </button>
          <span role="tooltip" id={goTip} className="banner-tip cut floating">
            Takes you back to the point in the game this question is about.
          </span>
        </span>
      )}
      {step.skip && (
        <span className="banner-tip-wrap">
          <button
            type="button"
            aria-describedby={tip}
            disabled={step.skipping}
            onClick={step.skip}
            onKeyDown={(e) => {
              if (e.key === 'Escape') e.currentTarget.blur()
            }}
          >
            {step.skipping ? 'Skipping…' : 'Skip'}
          </button>
          <span role="tooltip" id={tip} className="banner-tip cut floating">
            Picks the first options that make a valid game, and moves on. Use it if you don&apos;t
            care about recreating the game perfectly.
          </span>
        </span>
      )}
      <button
        type="button"
        className={step.ready ? 'primary' : undefined}
        disabled={!step.ready}
        onClick={step.next}
      >
        {last ? 'Finish' : 'Next'}
      </button>
      {options && (
        <span className="banner-chevron" aria-hidden="true">
          {open ? '▴' : '▾'}
        </span>
      )}
      {/* The banner and its options are one box: the options' box starts at the banner's top,
          behind it, as the note bar's does. */}
      {open && options && (
        <div className={cls('question-fold-panel cut', grid && 'grid')} style={place ?? undefined}>
          {options.content}
        </div>
      )}
    </section>
  )
}

/**
 * The options' box: from the banner's top (its padding keeps the options below the banner's
 * own line) down over the opponent's side of the board, to the middle of their Active Spot,
 * so their Active, the caption and your side stay in view (as the note bar stops at their
 * Bench); with `grid`, to the middle of your Bench, so more options fit. Measured, since the board takes whatever
 * height is spare, and again when the banner's own height changes (its text wraps);
 * unmeasured (no layout), the CSS size.
 */
function useOptionsPlace(banner: RefObject<HTMLElement | null>, open: boolean, grid: boolean) {
  const [place, setPlace] = useState<CSSProperties | null>(null)
  useLayoutEffect(() => {
    const el = banner.current
    const page = el?.parentElement
    if (!open || !el || !page) return
    const measure = () => {
      const b = el.getBoundingClientRect()
      const stop = page.querySelector(
        grid ? '.board .area.bottom .bench-row' : '.board .area.top .active-row',
      )
      if (!stop) return setPlace({ paddingTop: b.height })
      const a = stop.getBoundingClientRect()
      const end = a.top + a.height / 2
      const below = Math.max(MIN_BELOW, end - b.bottom)
      setPlace({ paddingTop: b.height, height: b.height + below })
    }
    measure()
    if (typeof ResizeObserver === 'undefined') return
    // Before the page is painted, as the options' grid is (useBalancedGrid).
    const observer = new ResizeObserver(() => flushSync(measure))
    observer.observe(page)
    observer.observe(el)
    return () => observer.disconnect()
  }, [banner, open, grid])
  return place
}

/** Before the first question (docs/live-import.md, Question screen, "The intro"): what a log
 *  leaves out and how many questions are left. The menu bar above it leads home; there is no
 *  Back. */
export function ImportIntro({
  count,
  notes,
  onStart,
}: {
  /** Every question left, the prize question included. */
  count: number
  /** Problems with the import (where it stopped), as the questions show them. */
  notes?: ReactNode
  onStart(): void
}) {
  const heading = useId()
  return (
    <>
      <section className="import-intro cut" aria-labelledby={heading}>
        <h2 id={heading}>A few questions before the replay</h2>
        <p>
          A PTCG Live log leaves some details out, but we&apos;ve worked out as much about the game
          as possible.
        </p>
        <p>
          <strong>
            {count} {count === 1 ? 'question' : 'questions'}
          </strong>{' '}
          {count === 1 ? 'is' : 'are'} left for you to answer in the next screen.
        </p>
        <ul>
          <li>Every option shown is valid and fits the rest of the game.</li>
          <li>
            <span className="button-name cut">Skip</span> picks one of those valid options for you.
          </li>
          <li>An answer can settle other questions, so the question count may go down.</li>
        </ul>
        {notes}
        <div className="zone-actions">
          <button type="button" className="primary" onClick={onStart}>
            Start
          </button>
        </div>
      </section>
    </>
  )
}

/** A question answered off the board, folded down from the banner: its actions on top, in reach
 *  above a long list of options. The banner already shows the question, so the title is
 *  shown only with `heading` (a step within the question). */
export function QuestionPanel({
  title,
  heading,
  actions,
  children,
}: {
  title: string
  heading?: boolean
  actions?: ReactNode
  children: ReactNode
}) {
  return (
    <section className="question-panel" aria-label={title}>
      {(heading || actions) && (
        <div className="question-panel-bar">
          {heading && <h2>{title}</h2>}
          {actions}
        </div>
      )}
      {children}
    </section>
  )
}

/** The options as card images; tapping one opens its close-up with Confirm. */
export function OptionsPanel({
  asking,
  printOf,
}: {
  asking: Asking
  /** The card an option shows. */
  printOf(pick: Pick): string | null
}) {
  const v = useViewer()
  const { question: q, picked } = asking
  const grid = useBalancedGrid<HTMLUListElement>(q.options.length)
  return (
    <QuestionPanel title={q.prompt}>
      <ul ref={grid.ref} style={grid.listStyle} className="list-cards option-cards">
        {/* Prints newest first; copies (instances) keep the importer's order. */}
        {(q.options.every((o) => typeof o === 'string')
          ? v.db.newestFirst(q.options, printOf)
          : q.options
        ).map((pick) => {
          const print = printOf(pick)
          const isPicked = picked === pick
          // With the print: options are often same-name cards (two Applin).
          const name = print
            ? `${cardName(v.db, print)} (${v.db.printLabel(print)})`
            : cardName(v.db, print)
          return (
            <li key={String(pick)} style={grid.itemStyle}>
              <button
                type="button"
                className={isPicked ? 'option picked' : 'option'}
                aria-label={`${name}${isPicked ? ', your pick' : ''}`}
                onClick={() =>
                  v.show({
                    kind: 'closeUp',
                    print,
                    confirm: { confirmed: isPicked, onConfirm: () => asking.confirm(pick) },
                  })
                }
              >
                <CardFace db={v.db} print={print} />
                <span className="list-name">{name}</span>
                {isPicked && <span className="pick-tag cut picked">Picked</span>}
              </button>
            </li>
          )
        })}
      </ul>
    </QuestionPanel>
  )
}

/** The opponent's prints question: pick one or more. Tapping an option opens its close-up,
 *  whose button adds it to the picks or removes it. */
export function PrintsPanel({
  question: q,
  picked,
  problem,
  onChange,
}: {
  question: PrintsQuestion
  picked: string[]
  /** The picks don't fit the whole game (checked as you pick). */
  problem: string | null
  onChange(picked: string[]): void
}) {
  const v = useViewer()
  const grid = useBalancedGrid<HTMLUListElement>(q.options.length)
  return (
    <QuestionPanel title={q.prompt}>
      <output className="problem error">{problem}</output>
      <ul ref={grid.ref} style={grid.listStyle} className="list-cards option-cards">
        {v.db.newestFirst(q.options).map((print) => {
          const isPicked = picked.includes(print)
          const name = `${cardName(v.db, print)} (${v.db.printLabel(print)})`
          return (
            <li key={print} style={grid.itemStyle}>
              <button
                type="button"
                className={isPicked ? 'option picked' : 'option'}
                aria-label={`${name}${isPicked ? ', picked' : ''}`}
                onClick={() =>
                  v.show({
                    kind: 'closeUp',
                    print,
                    confirm: {
                      confirmed: false,
                      label: isPicked ? 'Remove' : 'Add',
                      onConfirm: () => {
                        // In the card data's order, so the same picks are the same answer.
                        onChange(
                          q.options.filter((o) => (o === print ? !isPicked : picked.includes(o))),
                        )
                        v.closeShown()
                      },
                    },
                  })
                }
              >
                <CardFace db={v.db} print={print} />
                <span className="list-name">{name}</span>
                {isPicked && <span className="pick-tag cut picked">Picked</span>}
              </button>
            </li>
          )
        })}
      </ul>
    </QuestionPanel>
  )
}
