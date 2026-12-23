// Run: node --test tools/queue/lanes.test.mjs
import assert from 'node:assert/strict'
import path from 'node:path'
import test from 'node:test'
import { areasFor, lanesOf, mutex, parseAreas, pick, statedAreas } from './lanes.mjs'

const AREAS = { solver: 's', engine: 'e', replay: 'r', drill: 'd' }
const ALL = Object.keys(AREAS)
const t = (number, areas, blockers = []) => ({ number, areas, blockers })
const number = (o) => pick({ lane: 'queue', running: [], ...o })?.number ?? null

test('lanes: the first is the configured worktree and shares the main target; others have their own', () => {
  const root = path.resolve('/r/main')
  const [a, b] = lanesOf({ root, worktree: { dir: '../q', branch: 'queue' }, count: 2 })
  assert.equal(a.dir, path.resolve('/r/q'))
  assert.equal(a.target, path.join(root, 'solver', 'target'))
  assert.equal(b.dir, path.resolve('/r/q-2'))
  assert.equal(b.branch, 'queue-2')
  assert.equal(b.target, path.join(b.dir, 'solver', 'target'))
})

test('areas: names from the last line that has any', () => {
  assert.deepEqual(parseAreas('It edits the solver.\n\nengine, replay', ALL), ['engine', 'replay'])
  assert.equal(parseAreas('no idea', ALL), null)
})

test('areas that cannot be told are all of them', () => {
  const fails = () => {
    throw new Error('offline')
  }
  assert.deepEqual(areasFor({ title: 't' }, AREAS, fails).areas, ALL)
  assert.deepEqual(areasFor({ title: 't' }, AREAS, () => 'hmm').areas, ALL)
  assert.deepEqual(areasFor({ title: 't' }, AREAS, () => 'drill').areas, ['drill'])
})

test("a ticket's own Areas line is used, and nobody is asked", () => {
  const never = () => assert.fail('asked')
  const of = (body) => areasFor({ title: 't', body }, AREAS, never).areas
  assert.deepEqual(of('**Blocked by:** none\n**Areas:** drill, `engine`\n\nx'), ['engine', 'drill'])
  assert.deepEqual(of('**Areas:** drill, typo'), ALL)
  assert.deepEqual(statedAreas('**Areas:** drill, typo', ALL).unknown, ['typo'])
  assert.equal(statedAreas('it names areas: drill', ALL), null)
})

test('a shared area takes as many tickets as it says, and one that changes more has it alone', () => {
  const shared = { drill: 2 }
  const drill = (lane) => ({ lane, areas: ['drill'] })
  const more = t(2, ['drill', 'solver'])
  const at = (running, candidates = [t(1, ['drill'])]) =>
    number({ lane: 'queue-3', candidates, running, shared })
  assert.equal(at([drill('queue')]), 1)
  assert.equal(at([drill('queue'), drill('queue-2')]), null)
  assert.equal(at([drill('queue')], [more]), null)
  assert.equal(at([], [more]), 2)
  assert.equal(at([{ lane: 'queue', areas: more.areas }]), null)
  // One that waits to have it alone isn't overtaken.
  assert.equal(at([drill('queue')], [more, t(3, ['drill'])]), null)
})

test("a lane's held and running work are one use of a shared area", () => {
  const o = { lane: 'queue-2', candidates: [t(1, ['drill'])], shared: { drill: 2 } }
  const held = { queue: { issues: [9], areas: ['drill'] } }
  assert.equal(number({ ...o, held }), 1)
  assert.equal(number({ ...o, held, running: [{ lane: 'queue', areas: ['drill'] }] }), 1)
})

test('a free lane takes the first ticket that shares no area with a running one', () => {
  const candidates = [t(1, ['solver', 'engine']), t(2, ['drill'])]
  assert.equal(number({ candidates }), 1)
  assert.equal(number({ candidates, running: [{ areas: ['engine'] }] }), 2)
  assert.equal(number({ candidates, running: [{ areas: ['engine'] }, { areas: ['drill'] }] }), null)
})

test('a later ticket never overtakes a waiting one in its area', () => {
  const candidates = [t(1, ALL), t(2, ['drill'])]
  assert.equal(number({ candidates, running: [{ areas: ['solver'] }] }), null)
})

test('unlanded work holds its areas against other lanes, not its own', () => {
  const held = { 'queue-2': { issues: [5], areas: ['drill'] } }
  assert.equal(number({ candidates: [t(6, ['drill'])], held }), null)
  assert.equal(number({ lane: 'queue-2', candidates: [t(6, ['drill'])], held }), 6)
})

test('a ticket goes to the lane that has its own or its blocker’s unlanded work', () => {
  const held = { 'queue-2': { issues: [5], areas: ['drill'] } }
  assert.equal(number({ candidates: [t(5, ['replay'])], held }), null)
  assert.equal(number({ candidates: [t(7, ['replay'], [5])], held }), null)
  assert.equal(number({ lane: 'queue-2', candidates: [t(7, ['replay'], [5])], held }), 7)
})

test('mutex: one at a time, and a failure does not block the next', async () => {
  const lock = mutex()
  const log = []
  const job = (n, fail) => async () => {
    log.push(`start ${n}`)
    await new Promise((r) => setTimeout(r, 5))
    log.push(`end ${n}`)
    if (fail) throw new Error('x')
  }
  await Promise.allSettled([lock(job(1, true)), lock(job(2))])
  assert.deepEqual(log, ['start 1', 'end 1', 'start 2', 'end 2'])
})
