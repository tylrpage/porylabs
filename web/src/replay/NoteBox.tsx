// Notes (docs/replay-viewer.md, "Goals and notes"): a plain text box saved as you type, in the
// note bar at the top of the board (a node's note) and at the bottom of a goal card.
import { useEffect, useId, useLayoutEffect, useRef, useState, type RefObject } from 'react'
import Icon from './Icons.tsx'
import { MAX_NOTE } from './replay.ts'

/** A note's text box: saved as you type; emptied (or only spaces), the note is gone (null). */
export function NoteText({
  initial,
  onChange,
  rows,
  box,
  placeholder,
  onEscape,
  onBlur,
}: {
  initial: string
  onChange(text: string | null): void
  rows: number
  box?: RefObject<HTMLTextAreaElement | null>
  placeholder?: string
  /** Esc in the box. */
  onEscape?: () => void
  onBlur?: () => void
}) {
  // Kept here so spaces typed at the end stay while the note saves without them mattering.
  const [text, setText] = useState(initial)
  const id = useId()
  return (
    <div className="note-text">
      <label htmlFor={id} className="visually-hidden">
        Note
      </label>
      <textarea
        id={id}
        ref={box}
        value={text}
        maxLength={MAX_NOTE}
        rows={rows}
        placeholder={placeholder}
        onBlur={onBlur}
        onChange={(e) => {
          const t = e.target.value
          setText(t)
          onChange(t.trim() === '' ? null : t)
        }}
        onKeyDown={(e) => {
          if (e.key !== 'Escape' || !onEscape) return
          e.preventDefault()
          onEscape()
        }}
      />
      <span className="note-count muted small">
        {text.length}/{MAX_NOTE}
      </span>
    </div>
  )
}

/**
 * The note bar: the only place a node's note is read or written. One text box: folded, a
 * single line at the top of the board (the note's first line, with "…" when there's more, or
 * "Add a note"); unfolded, the same box reaches down over the opponent's area to the middle
 * of their Bench, so their Active, the caption and your side stay in view. It folds when it
 * loses focus, or on Esc. Sits first inside `.board-wrap`, which holds the board.
 */
export function NoteBar({
  node,
  text,
  open,
  onOpen,
  onChange,
}: {
  /** The node shown (keys the text box, so each node's note is its own). */
  node: string
  /** The node's note, or null. */
  text: string | null
  open: boolean
  onOpen(open: boolean): void
  onChange(text: string | null): void
}) {
  const bar = useRef<HTMLElement>(null)
  const box = useRef<HTMLTextAreaElement>(null)
  const strip = useRef<HTMLButtonElement>(null)
  const [reach, setReach] = useState<number | null>(null)
  // Unfolded by a tap (or the log's Note button): ready to carry on writing, the cursor at the
  // end and the end in view.
  useEffect(() => {
    const el = box.current
    if (!open || !el) return
    el.focus()
    el.setSelectionRange(el.value.length, el.value.length)
    el.scrollTop = el.scrollHeight
  }, [open])
  // How far down the box reaches: to the middle of the top player's Bench row, measured,
  // since the mat sits in whatever height is spare. Unmeasured (no layout), a fixed height.
  useLayoutEffect(() => {
    const el = bar.current
    const wrap = el?.parentElement
    if (!open || !el || !wrap) return
    const measure = () => {
      const bench = wrap.querySelector('.area.top .bench-row')
      if (!bench) return setReach(null)
      const b = bench.getBoundingClientRect()
      const middle = b.top + b.height / 2 - el.getBoundingClientRect().top
      setReach(middle > 0 ? middle : null)
    }
    measure()
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(measure)
    observer.observe(wrap)
    return () => observer.disconnect()
  }, [open])
  /** Chevron or Esc: folded, with the focus on the folded line. */
  const fold = () => {
    onOpen(false)
    strip.current?.focus()
  }
  const lines = (text ?? '').split('\n').filter((l) => l.trim() !== '')
  const first = lines.length > 0 ? lines[0].trim() : null
  return (
    <section ref={bar} className={`note-bar${open ? ' open' : ''}`} aria-label="Note">
      <Icon name="note" />
      {/* Folded: the box's first line. Kept in place while unfolded, so the board never moves. */}
      <button
        ref={strip}
        type="button"
        className="note-strip"
        aria-expanded={open}
        aria-label={first === null ? 'Add a note' : `Note: ${first}`}
        onClick={() => onOpen(true)}
      >
        {first === null ? (
          <span className="note-first muted">Add a note</span>
        ) : (
          <span className="note-first">
            {first}
            {lines.length > 1 && '…'}
          </span>
        )}
        <span className="note-chevron" aria-hidden="true">
          ▾
        </span>
      </button>
      {open && (
        <div className="note-panel cut" style={reach === null ? undefined : { height: reach }}>
          <NoteText
            key={node}
            initial={text ?? ''}
            onChange={onChange}
            rows={4}
            box={box}
            placeholder="Add a note"
            onEscape={fold}
            onBlur={() => {
              // Switching to another window keeps it open.
              if (document.hasFocus()) onOpen(false)
            }}
          />
          <button
            type="button"
            className="note-chevron"
            aria-label="Fold the note"
            // Keeps the focus in the box until the click folds it.
            onMouseDown={(e) => e.preventDefault()}
            onClick={fold}
          >
            ▴
          </button>
        </div>
      )}
    </section>
  )
}
