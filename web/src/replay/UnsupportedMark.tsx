import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import type { CardDb } from '../cards/db.ts'
import { isUnsupported, supportNote } from '../cards/support.ts'

/**
 * Marks an unsupported card on the board and in the log: a circle with a slash in the card's
 * top left corner, drawn as SVG (docs/ux-guidelines.md, Icons). The button around the card
 * says "unsupported" in its label. Which parts have no effect shows at once on hover, in our
 * own tip, and in the close-up, which touch screens and keyboards reach too. Only
 * while the Analysis tab or sheet is open (the board gets the support data only then).
 */
export default function UnsupportedMark({ db, print }: { db: CardDb; print: string | null }) {
  if (!isUnsupported(db, print)) return null
  return <UnsupportedIcon note={supportNote(db, print) ?? undefined} />
}

/**
 * The mark alone, decorative: on a card, and inline in the Analysis tab's disclaimer. With a
 * note, hovering it shows the note. Mouse only, since a tap would leave it stuck open.
 */
export function UnsupportedIcon({ note }: { note?: string }) {
  // Where the mark is on screen while its tip is open.
  const [anchor, setAnchor] = useState<DOMRect | null>(null)
  const open = anchor !== null

  // The tip is placed once, so scrolling or resizing closes it.
  useEffect(() => {
    if (!open) return
    const hide = () => setAnchor(null)
    window.addEventListener('scroll', hide, { capture: true, passive: true })
    window.addEventListener('resize', hide)
    return () => {
      window.removeEventListener('scroll', hide, { capture: true })
      window.removeEventListener('resize', hide)
    }
  }, [open])

  return (
    <span
      className="unsupported-mark"
      aria-hidden="true"
      onPointerEnter={(e) => {
        if (note && e.pointerType === 'mouse') setAnchor(e.currentTarget.getBoundingClientRect())
      }}
      onPointerLeave={() => setAnchor(null)}
      onPointerDown={() => setAnchor(null)}
    >
      <svg viewBox="0 0 16 16" focusable="false">
        <circle cx="8" cy="8" r="5.5" fill="none" stroke="currentColor" strokeWidth="2" />
        <path d="M4.2 11.8l7.6-7.6" stroke="currentColor" strokeWidth="2" />
      </svg>
      {note && anchor && createPortal(<Tip text={note} anchor={anchor} />, document.body)}
    </span>
  )
}

/** Gap between the mark and its tip, and the least gap to the window's edge. */
const GAP = 6
const EDGE = 8

/**
 * The note above the mark (below when there's no room), always inside the window. It's in the
 * page's body, so no card list or panel cuts it off, and a popover, so it shows over dialogs.
 */
function Tip({ text, anchor }: { text: string; anchor: DOMRect }) {
  const ref = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const tip = ref.current
    if (!tip) return
    // Browsers without popovers still show it, only not over a dialog.
    tip.showPopover?.()
    const { width, height } = tip.getBoundingClientRect()
    const most = document.documentElement.clientWidth - width - EDGE
    const left = anchor.left + anchor.width / 2 - width / 2
    const above = anchor.top - GAP - height
    tip.style.left = `${Math.max(EDGE, Math.min(left, most))}px`
    tip.style.top = `${above >= EDGE ? above : anchor.bottom + GAP}px`
  }, [text, anchor])
  return (
    <div
      ref={ref}
      popover="manual"
      className="hover-tip unsupported-tip cut floating"
      aria-hidden="true"
    >
      {text}
    </div>
  )
}
