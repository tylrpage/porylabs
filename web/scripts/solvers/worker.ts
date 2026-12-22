// A thread for one question to one solver (`both-solvers.ts`), with its own copy of the WASM, as
// the page's Web Worker has. It says 'started' once the WASM is loaded, then its `Answer`.
import { readFileSync } from 'node:fs'
import { parentPort, workerData } from 'node:worker_threads'
import { initSync } from '../../src/game/wasm/porylabs_solver.js'
import { ask, type Job } from './ask.ts'

const wasm = new URL('../../src/game/wasm/porylabs_solver_bg.wasm', import.meta.url)
initSync({ module: readFileSync(wasm) })
parentPort!.postMessage('started')
parentPort!.postMessage(ask(workerData as Job))
