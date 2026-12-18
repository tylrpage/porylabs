// A Web Worker for the Live log import (`importRunner` in solver.ts): the import (and what a
// log needs of a decklist) can take a while on a long log, so it runs here and the page stays
// usable. Loads its own copy of the WASM solver. Messages: `ImportJob` in, `ImportReply` out;
// arguments and results cross as the JSON the WASM functions take and give.
import init, * as wasm from './wasm/porytools_solver.js'

export interface ImportJob {
  id: number
  fn: 'importLive' | 'prizeQuestion' | 'logNeeds'
  log: string
  cards: string
  /** Unused by `logNeeds`. */
  input: string
}

export type ImportReply = { id: number; json: string } | { id: number; error: string }

// The DOM types describe `self` as a window; a worker's is a smaller thing.
const scope = self as unknown as {
  onmessage: ((e: MessageEvent<ImportJob>) => void) | null
  postMessage(reply: ImportReply): void
}

const ready = init()

scope.onmessage = async ({ data: job }) => {
  try {
    await ready
    const json =
      job.fn === 'logNeeds'
        ? wasm.log_needs(job.log, job.cards)
        : (job.fn === 'importLive' ? wasm.import_live : wasm.prize_question)(
            job.log,
            job.cards,
            job.input,
          )
    scope.postMessage({ id: job.id, json })
  } catch (e) {
    scope.postMessage({ id: job.id, error: (e as Error).message ?? String(e) })
  }
}
