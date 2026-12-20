import { useEffect, type RefObject } from 'react'

/**
 * Puts the header line's cyan-to-pink cut (index.css, .site-header and .menu-bar) in the
 * gap between two parts of the page: midway from the right edge of the first element
 * `before` matches to the left edge of the first `after` matches. Kept there as the page
 * resizes; while either is missing, or they don't sit side by side, the line keeps its
 * usual split.
 */
export function useHeaderSplit(
  header: RefObject<HTMLElement | null>,
  before: string,
  after: string,
) {
  useEffect(() => {
    const bar = header.current
    if (!bar) return
    const watched = new Set<Element>()
    const place = () => {
      const a = document.querySelector(before)
      const b = document.querySelector(after)
      for (const el of [a, b]) {
        if (el && !watched.has(el)) {
          watched.add(el)
          observer?.observe(el)
        }
      }
      const left = a?.getBoundingClientRect().right
      const right = b?.getBoundingClientRect().left
      if (left === undefined || right === undefined || right < left) {
        bar.style.removeProperty('--header-split')
        return
      }
      const x = (left + right) / 2 - bar.getBoundingClientRect().left
      // The cut is at 135°, so a stop's distance along the gradient line is x / √2 (at the
      // line's top edge; the line is a few pixels tall).
      bar.style.setProperty('--header-split', `${x / Math.SQRT2}px`)
    }
    let frame = 0
    const soon = () => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(place)
    }
    // The bar, and the parts once found: the replay's log pane comes and goes with the
    // window's width, and the board beside it resizes when it does.
    // Test DOMs lack ResizeObserver; the window's resize covers most changes anyway.
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(soon)
    observer?.observe(bar)
    window.addEventListener('resize', soon)
    // The parts can mount after the bar (a Replay's board after its loading text).
    const mounts = new MutationObserver(soon)
    mounts.observe(document.body, { childList: true, subtree: true })
    place()
    return () => {
      cancelAnimationFrame(frame)
      observer?.disconnect()
      mounts.disconnect()
      window.removeEventListener('resize', soon)
    }
  }, [header, before, after])
}
