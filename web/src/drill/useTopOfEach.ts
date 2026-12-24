import { useLayoutEffect, useRef } from 'react'

/** For the box round a run of questions: each starts at its cards, wherever the last one's why was read.
 *  `at` changes with the question. */
export function useTopOfEach(at: unknown) {
  const top = useRef<HTMLDivElement>(null)
  const last = useRef(at)
  useLayoutEffect(() => {
    if (last.current !== at) top.current?.scrollIntoView?.({ block: 'start' })
    last.current = at
  }, [at])
  return top
}
