import { useEffect, useState } from 'react'

type FileState<T> =
  { status: 'loading' } | { status: 'ready'; file: T } | { status: 'error'; message: string }

/** The files of questions, and what writes each. Only the dev server has them (vite.config.ts). */
const FILES = { dailies: 'drill-dailies', 'drill-set': 'drill-set' }

async function load<T>(name: keyof typeof FILES): Promise<T> {
  const res = await fetch(`/dev-data/${name}.json`)
  if (!res.ok) throw new Error(`None are written yet. Run: npm run ${FILES[name]}`)
  return (await res.json()) as T
}

/** One of the files, and `retry` for when it couldn't be loaded. */
export function useDrillFile<T>(name: keyof typeof FILES): FileState<T> & { retry: () => void } {
  const [state, setState] = useState<FileState<T>>({ status: 'loading' })
  const [tries, setTries] = useState(0)
  useEffect(() => {
    let live = true
    load<T>(name).then(
      (file) => live && setState({ status: 'ready', file }),
      (e: unknown) => live && setState({ status: 'error', message: (e as Error).message }),
    )
    return () => {
      live = false
    }
  }, [name, tries])
  const retry = () => {
    setState({ status: 'loading' })
    setTries((n) => n + 1)
  }
  return { ...state, retry }
}
