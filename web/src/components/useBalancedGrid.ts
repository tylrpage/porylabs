// Option grids with rows as equal as possible and a short last row centred
// (docs/ux-guidelines.md, General). The grid is a centred, wrapping flex row; this picks the
// item width.
import { useLayoutEffect, useState, type CSSProperties } from 'react'
import { flushSync } from 'react-dom'

const CARD_RATIO = 337 / 245

export interface GridLayout {
  columns: number
  rows: number
  /** Item width in px. */
  width: number
}

/**
 * The layout for `count` card-shaped items in `width` × `height` px with `gap` between them,
 * each item a card plus `label` px of text. Picks the row count that gives the biggest cards
 * fitting both ways (so 6 prizes come out 3×2 on a wide screen, 2×3 on a tall one), then
 * spreads the items evenly over those rows. If nothing fits the height at `min` px or more
 * (a long list), it ignores the height and uses as many columns as fit at `min` px.
 * `rows`, if given, limits the row counts tried (the prize question allows only 2 or 3), and
 * then nothing fitting means the one with the biggest cards regardless of height.
 */
export function balancedLayout(
  count: number,
  width: number,
  height: number,
  {
    min,
    max,
    gap,
    label,
    rows: allowed,
  }: { min: number; max: number; gap: number; label: number; rows?: number[] },
): GridLayout {
  const n = Math.max(1, count)
  const across = (cols: number) => (width - gap * (cols - 1)) / cols
  let best: GridLayout | null = null
  for (let rows = 1; rows <= n; rows++) {
    const columns = Math.ceil(n / rows)
    if (Math.ceil(n / columns) !== rows || (allowed && !allowed.includes(rows))) continue
    const tall = ((height - gap * (rows - 1)) / rows - label) / CARD_RATIO
    const w = Math.min(max, across(columns), tall)
    if (w >= min && (!best || w > best.width + 0.5)) best = { columns, rows, width: w }
  }
  if (best) return best
  if (allowed) {
    // The biggest cards regardless of height; on a tie, fewer rows to scroll.
    for (const rows of [...allowed].sort((a, b) => a - b)) {
      const columns = Math.ceil(n / rows)
      const w = Math.min(max, across(columns))
      if (rows <= n && (!best || w > best.width + 0.5)) best = { columns, rows, width: w }
    }
    if (best) return best
  }
  const fit = Math.max(1, Math.min(n, Math.floor((width + gap) / (min + gap))))
  const rows = Math.ceil(n / fit)
  const columns = Math.ceil(n / rows)
  return { columns, rows, width: Math.min(max, across(columns)) }
}

/**
 * One row of `count` card-shaped items in `width` × `height` px: as big as fits both ways, up
 * to `max`, and never under `min` (the row then scrolls sideways).
 */
export function rowLayout(
  count: number,
  width: number,
  height: number,
  { min, max, gap, label }: { min: number; max: number; gap: number; label: number },
): GridLayout {
  const n = Math.max(1, count)
  const across = (width - gap * (n - 1)) / n
  const tall = (height - label) / CARD_RATIO
  return { columns: n, rows: 1, width: Math.max(min, Math.min(max, across, tall)) }
}

/**
 * `count` card-shaped items in `width` × `height` px, all in view: the row count that gives
 * the biggest cards fitting both ways, up to `max`. Under `min`, cards stay at `min`, as many
 * across as fit, and the grid scrolls down. Unlike `balancedLayout`'s fallback, the size
 * follows the space smoothly (a jump makes the cards flicker on resize).
 */
export function fitLayout(
  count: number,
  width: number,
  height: number,
  { min, max, gap, label }: { min: number; max: number; gap: number; label: number },
): GridLayout {
  const n = Math.max(1, count)
  let best: GridLayout = { columns: n, rows: 1, width: 0 }
  for (let rows = 1; rows <= n; rows++) {
    const columns = Math.ceil(n / rows)
    if (Math.ceil(n / columns) !== rows) continue
    const across = (width - gap * (columns - 1)) / columns
    const tall = ((height - gap * (rows - 1)) / rows - label) / CARD_RATIO
    const w = Math.min(max, across, tall)
    if (w > best.width + 0.5) best = { columns, rows, width: w }
  }
  if (best.width >= min) return best
  const fit = Math.max(1, Math.min(n, Math.floor((width + gap) / (min + gap))))
  const rows = Math.ceil(n / fit)
  return { columns: Math.ceil(n / rows), rows, width: min }
}

/** The least a card in a question fold-out's row shrinks to before the row scrolls. */
const ROW_MIN = 56
/** The least a card in a grid fold-out shrinks to before the grid scrolls down: small, as
 *  all the options in view matter more there than their size (a close-up shows each). */
const GRID_MIN = 40
/** A grid fold-out's label room: three lines, as a name wraps under a card that small. */
const GRID_LABEL = 58

/** The height left for `list` in `box` (its scroll container): the box's content height less
 *  everything else in it and the list's own margins and padding. */
function heightLeft(list: HTMLElement, box: HTMLElement): number {
  const px = (v: string) => parseFloat(v) || 0
  const outer = (el: Element) => {
    const st = getComputedStyle(el)
    return el.getBoundingClientRect().height + px(st.marginTop) + px(st.marginBottom)
  }
  const bs = getComputedStyle(box)
  const ls = getComputedStyle(list)
  const others = [...box.children].filter((c) => c !== list).reduce((h, c) => h + outer(c), 0)
  return (
    box.clientHeight -
    px(bs.paddingTop) -
    px(bs.paddingBottom) -
    others -
    px(ls.marginTop) -
    px(ls.marginBottom) -
    px(ls.paddingTop) -
    px(ls.paddingBottom)
  )
}

/**
 * Lays out a list of `count` options in a dialog. Give the returned `ref` and `listStyle` to
 * the list and `itemStyle` to each item. The height available is what's left of the window below the
 * list's top inside its dialog, so the whole grid fits without scrolling when it can. In a
 * question's fold-out (`.question-fold-panel`) the options are always one row, scaled to fit
 * the fold-out's height (ignoring `rows`): a grid there re-wrapped as the width changed. A
 * grid fold-out (`.question-fold-panel.grid`, the prize question) is tall enough for a grid:
 * the balanced layout in the fold-out's height, any row count (ignoring `rows`), shrinking
 * cards to `GRID_MIN` before it scrolls (down, never sideways).
 */
export function useBalancedGrid<T extends HTMLElement>(
  count: number,
  opts: { min?: number; max?: number; gap?: number; label?: number; rows?: number[] } = {},
) {
  const { min = 112, max = 200, gap = 10, label = 36 } = opts
  // A fresh array each render would re-run the effect; key it by its contents.
  const rowsKey = opts.rows?.join(',') ?? ''
  // A callback ref, so a list that appears later (or a new one in its place) is measured too.
  const [el, ref] = useState<T | null>(null)
  const [layout, setLayout] = useState<GridLayout | null>(null)
  const [listWidth, setListWidth] = useState(0)

  useLayoutEffect(() => {
    if (!el) return
    const measure = () => {
      const width = el.clientWidth
      if (width === 0) return
      const fold = el.closest('.question-fold-panel')
      const box = fold && el.parentElement
      if (box && fold.classList.contains('grid')) {
        const next = fitLayout(count, width, heightLeft(el, box), {
          min: GRID_MIN,
          max,
          gap,
          label: Math.max(label, GRID_LABEL),
        })
        setListWidth(width)
        setLayout((old) =>
          old &&
          old.columns === next.columns &&
          old.rows === next.rows &&
          Math.abs(old.width - next.width) < 0.5
            ? old
            : next,
        )
        return
      }
      if (box) {
        const next = rowLayout(count, width, heightLeft(el, box), {
          min: ROW_MIN,
          max,
          gap,
          label,
        })
        setListWidth(width)
        setLayout((old) =>
          old &&
          old.rows === 1 &&
          old.columns === next.columns &&
          Math.abs(old.width - next.width) < 0.5
            ? old
            : next,
        )
        return
      }
      const dialog = el.closest('dialog')
      // The dialog may be at most the window less 2rem; keep its padding below the list.
      const above = dialog
        ? el.getBoundingClientRect().top - dialog.getBoundingClientRect().top + dialog.scrollTop
        : el.getBoundingClientRect().top
      const height = window.innerHeight - 32 - above - 20
      const rows = rowsKey ? rowsKey.split(',').map(Number) : undefined
      const next = balancedLayout(count, width, height, { min, max, gap, label, rows })
      setListWidth(width)
      setLayout((old) =>
        old &&
        old.columns === next.columns &&
        old.rows === next.rows &&
        Math.abs(old.width - next.width) < 0.5
          ? old
          : next,
      )
    }
    measure()
    // On a resize, the new sizes reach the page before it's painted: rendered later, a
    // narrower window painted the old, too-wide row for a frame, wrapped into extra rows.
    const resized = () => flushSync(measure)
    // jsdom (tests) has no ResizeObserver; the window's resize covers most changes anyway.
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(resized)
    observer?.observe(el)
    // In a fold-out, its height too (the list's own size doesn't follow it).
    if (el.closest('.question-fold-panel') && el.parentElement) observer?.observe(el.parentElement)
    window.addEventListener('resize', resized)
    return () => {
      observer?.disconnect()
      window.removeEventListener('resize', resized)
    }
  }, [el, count, min, max, gap, label, rowsKey])

  const itemStyle: CSSProperties | undefined = layout
    ? { width: `${Math.floor(layout.width)}px` }
    : undefined
  // Cards shrunk to fit the height would leave room for more per row than the layout's
  // columns, so the wrap would go 4 + 1 instead of 3 + 2. Padding (inside clientWidth, so the
  // measured width stays put) narrows the row to exactly `columns` cards.
  const used = layout ? layout.columns * Math.floor(layout.width) + (layout.columns - 1) * gap : 0
  const listStyle: CSSProperties | undefined = layout
    ? { paddingInline: `${Math.max(0, Math.floor((listWidth - used) / 2) - 1)}px` }
    : undefined
  return { ref, layout, itemStyle, listStyle, gap }
}
