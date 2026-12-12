// A Web Worker for one map run of the dev-only map page (`runMap` in map.ts), with its own
// copy of the WASM solver.
import init from '../game/wasm/porytools_solver.js'
import { answerMapMessage, type MapMessage, type MapReply } from './map.ts'

// The DOM types describe `self` as a window; a worker's is a smaller thing.
const scope = self as unknown as {
  onmessage: ((e: MessageEvent<MapMessage>) => void) | null
  postMessage(reply: MapReply): void
}

const ready = init()

scope.onmessage = async ({ data: m }) => {
  try {
    await ready
    scope.postMessage({ id: m.id, json: answerMapMessage(m) })
  } catch (e) {
    scope.postMessage({ id: m.id, error: (e as Error).message ?? String(e) })
  }
}
