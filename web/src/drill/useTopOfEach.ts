import { useLayoutEffect, useRef } from 'react'

/** For the box round a run of questions: each starts at its cards, wherever the last one's why was read.
 *  Only ever back up to them: with the box's top in view the page stays put, since the box is as tall as the
 *  window and going to its top would be going down the page. `at` changes with the question. */
export function useTopOfEach(at: unknown) {
  const top = useRef<HTMLDivElement>(null)
  const last = useRef(at)
  useLayoutEffect(() => {
    const box = top.current
    if (last.current !== at && box && box.getBoundingClientRect().top < 0)
      box.scrollIntoView?.({ block: 'start' })
    last.current = at
  }, [at])
  return top
}
