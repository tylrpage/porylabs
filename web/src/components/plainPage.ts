// A page under /replay/ that ends up showing no Replay (an unknown id, a share link that
// can't be loaded) asks the layout for the plain page: the site header and the home page's
// width, so it looks exactly like Your Replays on the home page.
import { createContext, useContext, useLayoutEffect } from 'react'

export const PlainPageContext = createContext<(plain: boolean) => void>(() => {})

/** While the calling component is shown, the layout is the plain page's. */
export function usePlainPage() {
  const setPlain = useContext(PlainPageContext)
  useLayoutEffect(() => {
    setPlain(true)
    return () => setPlain(false)
  }, [setPlain])
}
