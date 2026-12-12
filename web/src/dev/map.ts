// The map page's runs (docs/solver.md, "The map of ways"): the map's answer through the WASM
// `map_answer` (the `map-page` feature, on in every WASM build). A run goes to a Web Worker
// (mapWorker.ts), so a map that builds for a long time can be cancelled; where there are no
// Workers (tests under jsdom), on the main thread.
import type { OddsJob } from '../game/analysis.ts'
import * as wasm from '../game/wasm/porytools_solver.js'

/** The map's answer, as `wasm::map_answer` writes it. */
export type MapResult =
  | {
      kind: 'answer'
      floor: number
      ceiling: number
      stop: 'Explored' | 'NotJudged' | 'Width' | 'Budget'
      /** `ways`: open ways not followed yet, the line ending in the way; `unlisted`: the
       *  chance of reaching its groups not listed yet (part of `chance`). */
      leftOut: { line: string; groups: number; ways: number; unlisted: number; chance: number }[]
      positions: number
      /** Of `positions`, those for the groups' own ceilings. */
      ceilingPositions: number
      /** Of `positions`, the draw groups listed (one each). */
      listingPositions: number
      alreadyTrue: boolean
      line: string[]
      noWay: string | null
      notJudged: string[]
      dump: string
    }
  | { kind: 'notAnsweredYet' }
  | { kind: 'tooBig' }

/** A map run: the site's run job, and where the range stops (`width` 0 to 1, `max`
 *  positions; none: the map's default width, no budget). */
export interface MapJob extends OddsJob {
  width?: number
  max?: number
}

export type MapMessage = MapJob & { id: number }
export type MapReply = { id: number; json: string } | { id: number; error: string }

type MapAnswerFn = (
  record: string,
  node: number | undefined,
  goal: string,
  horizon: string,
  cards: string,
  going: string | undefined,
  thinning: string | undefined,
  width: number | undefined,
  max: number | undefined,
) => string

/** The map's answer as JSON, with the WASM loaded. Throws when the WASM is the site's build. */
export function answerMapMessage(m: MapJob): string {
  const mapAnswer = (wasm as unknown as { map_answer?: MapAnswerFn }).map_answer
  if (!mapAnswer) throw new Error('This WASM was built without the map: run `npm run wasm`.')
  return mapAnswer(
    m.record,
    m.node,
    m.goal,
    m.horizon,
    m.cards,
    m.going,
    m.thinning,
    m.width,
    m.max,
  )
}

/** Runs `job`: the answer or the error, unless cancelled first. Returns the Cancel. */
export function runMap(
  job: MapJob,
  onDone: (result: MapResult) => void,
  onError: (message: string) => void,
): () => void {
  let live = true
  const reply = (data: MapReply) => {
    if (!live) return
    live = false
    if ('json' in data) onDone(JSON.parse(data.json) as MapResult)
    else onError(data.error)
  }
  if (typeof Worker === 'undefined') {
    setTimeout(() => {
      if (!live) return
      try {
        reply({ id: 0, json: answerMapMessage(job) })
      } catch (e) {
        reply({ id: 0, error: (e as Error).message ?? String(e) })
      }
    })
    return () => {
      live = false
    }
  }
  const worker = new Worker(new URL('./mapWorker.ts', import.meta.url), { type: 'module' })
  worker.onmessage = ({ data }: MessageEvent<MapReply>) => {
    reply(data)
    worker.terminate()
  }
  worker.onerror = (e) => {
    reply({ id: 0, error: e.message || 'The map run failed' })
    worker.terminate()
  }
  worker.postMessage({ ...job, id: 0 } satisfies MapMessage)
  return () => {
    live = false
    worker.terminate()
  }
}
