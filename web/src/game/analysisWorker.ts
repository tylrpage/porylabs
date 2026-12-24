// A Web Worker for the solver's odds and line tree (`analysisRunner` in analysis.ts): one
// message, a whole run, with its own copy of the WASM solver. Messages: `AnalysisMessage` in, `AnalysisReply` out.
import { replyTo, type AnalysisMessage, type AnalysisReply } from './analysis.ts'
import init from './wasm/porylabs_solver.js'

// The DOM types describe `self` as a window; a worker's is a smaller thing.
const scope = self as unknown as {
  onmessage: ((e: MessageEvent<AnalysisMessage>) => void) | null
  postMessage(reply: AnalysisReply): void
}

const ready = init()

scope.onmessage = async ({ data: m }) => {
  try {
    await ready
  } catch (e) {
    scope.postMessage({ id: m.id, error: (e as Error).message ?? String(e) })
    return
  }
  replyTo(m, (reply) => scope.postMessage(reply))
}
