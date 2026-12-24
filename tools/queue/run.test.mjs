// The whole runner on a throwaway repo, with stand-ins for `gh` (issues in a JSON file) and
// `claude` (answers the areas question, "builds" by committing a file).
// Run: node --test tools/queue/run.test.mjs
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { ensureWorktree, git } from './worktree.mjs'

const QUEUE = path.join(path.dirname(fileURLToPath(import.meta.url)), 'queue.mjs')

const FAKE_GH = `
import fs from 'node:fs'
const db = process.argv[2], args = process.argv.slice(3)
const issues = JSON.parse(fs.readFileSync(db, 'utf8'))
const save = () => fs.writeFileSync(db, JSON.stringify(issues))
const input = () => fs.readFileSync(0, 'utf8')
const [a, b, n] = args
const issue = issues.find((i) => String(i.number) === n)
if (a === 'api') console.log(JSON.stringify({ login: 'owner' }))
else if (b === 'list') console.log(JSON.stringify(issues.filter((i) => i.state === 'OPEN')))
else if (b === 'view') console.log(JSON.stringify(issue))
else if (b === 'comment') { issue.comments.push({ author: { login: 'owner' }, body: input(), createdAt: '' }); save() }
else if (b === 'edit') {
  args.forEach((x, i) => {
    if (x === '--add-label') issue.labels.push({ name: args[i + 1] })
    if (x === '--remove-label') issue.labels = issue.labels.filter((l) => l.name !== args[i + 1])
    if (x === '--body-file') issue.body = input()
  })
  save()
}
`
// The ticket's body says what the session does: "areas: x", "writes: file", "parks".
const FAKE_CLAUDE = `
import fs from 'node:fs'
import { execFileSync } from 'node:child_process'
const log = process.argv[2]
const prompt = fs.readFileSync(0, 'utf8')
if (prompt.includes('# This conflict')) {
  fs.appendFileSync(log, 'resolve\\n')
  const how = fs.readFileSync('how.txt', 'utf8').trim()
  if (how === 'keeps both') {
    fs.writeFileSync('a.txt', 'both\\n')
    execFileSync('git', ['add', 'a.txt'])
    execFileSync('git', ['rebase', '--continue'])
  }
  fs.writeFileSync(prompt.match(/Write your result JSON to: (.*)/)[1], JSON.stringify(
    { outcome: how === 'gives up' ? 'gave-up' : 'resolved', summary: 'SAID' }))
  process.exit()
}
const areas = prompt.match(/areas: (.*)/)[1]
if (prompt.includes('The areas:')) { console.log(areas); process.exit() }
if (!prompt.includes('# The issue: #')) { console.log('opus'); process.exit() }
const n = prompt.match(/# The issue: #(\\d+)/)[1]
fs.appendFileSync(log, 'start ' + n + '\\n')
await new Promise((r) => setTimeout(r, 1500))
const file = prompt.match(/writes: (.*)/)[1]
if (/^replaces/m.test(prompt)) fs.writeFileSync(file, n + '\\n')
else fs.appendFileSync(file, n + '\\n')
const parks = /^parks/m.test(prompt)
execFileSync('git', ['add', file])
execFileSync('git', ['commit', '-m', 'build ' + n + (parks ? '' : '\\n\\nFixes #' + n)])
if (/^leaves dirt/m.test(prompt)) fs.writeFileSync('dirt.txt', 'x')
fs.writeFileSync(prompt.match(/Write your result JSON to: (.*)/)[1], JSON.stringify(
  parks ? { outcome: 'parked', summary: 's', question: 'q' } : { outcome: 'built', summary: 's' }))
fs.appendFileSync(log, 'end ' + n + '\\n')
`

function setup(bodies, config = {}, files = {}) {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'queue-run-'))
  const root = path.join(base, 'main')
  fs.mkdirSync(root)
  const at = (f) => path.join(base, f)
  fs.writeFileSync(at('gh.mjs'), FAKE_GH)
  fs.writeFileSync(at('claude.mjs'), FAKE_CLAUDE)
  fs.writeFileSync(at('log.txt'), '')
  const issues = Object.entries(bodies).map(([n, body]) => ({
    number: Number(n),
    title: `ticket ${n}`,
    body,
    state: 'OPEN',
    author: { login: 'owner' },
    comments: [],
    labels: [{ name: 'queued' }],
  }))
  fs.writeFileSync(at('issues.json'), JSON.stringify(issues))
  const names = ['queued', 'inProgress', 'needsOwner', 'confirmDefault', 'built', 'idea']
  const cfg = {
    repo: 'o/r',
    branch: 'main',
    worktree: { dir: '../q', branch: 'queue' },
    lanes: 2,
    areas: { a: 'a', b: 'b' },
    owners: ['owner'],
    identity: 'owner',
    marker: 'AUTO',
    model: 'opus',
    modelChoice: { classifier: 'x', models: ['opus'], rules: '' },
    timeoutMinutes: 1,
    labels: Object.fromEntries(names.map((n) => [n, { name: n }])),
    bin: {
      gh: [process.execPath, at('gh.mjs'), at('issues.json')],
      claude: [process.execPath, at('claude.mjs'), at('log.txt')],
    },
    ...config,
  }
  fs.writeFileSync(path.join(root, 'queue.config.json'), JSON.stringify(cfg))
  fs.writeFileSync(path.join(root, '.gitignore'), '.queue/\n')
  for (const [f, text] of Object.entries(files)) fs.writeFileSync(path.join(root, f), text)
  git(['init', '-b', 'main'], root)
  git(['config', 'user.email', 't@example.com'], root)
  git(['config', 'user.name', 't'], root)
  git(['add', '.'], root)
  git(['commit', '-m', 'start'], root)
  ensureWorktree({ root, dir: at('q'), branch: 'queue', base: 'main' })
  ensureWorktree({ root, dir: at('q-2'), branch: 'queue-2', base: 'main' })
  return { root, at }
}

const run = (root, env = process.env) =>
  new Promise((resolve) => {
    const child = spawn(process.execPath, [QUEUE, 'run'], { cwd: root, env })
    let out = ''
    child.stdout.on('data', (d) => (out += d))
    child.stderr.on('data', (d) => (out += d))
    child.on('close', () => resolve(out))
  })
const after = ({ root, at }) => ({
  log: fs.readFileSync(at('log.txt'), 'utf8').trim().split('\n'),
  main: git(['log', '--reverse', '--format=%s', 'main'], root).trim().split('\n').slice(1),
  merges: git(['rev-list', '--merges', 'main'], root).trim(),
  labels: Object.fromEntries(
    JSON.parse(fs.readFileSync(at('issues.json'), 'utf8')).map((i) => [
      i.number,
      i.labels.map((l) => l.name).join(),
    ]),
  ),
})

test('tickets in different areas run together and both land; one in a taken area waits', async () => {
  const s = setup({
    1: 'areas: a\nwrites: a.txt',
    2: 'areas: a\nwrites: a.txt',
    3: 'areas: b\nwrites: b.txt',
  })
  const out = await run(s.root)
  const r = after(s)
  assert.deepEqual(r.log.slice(0, 2).sort(), ['start 1', 'start 3'], out)
  assert.ok(r.log.indexOf('start 2') > r.log.indexOf('end 1'), out)
  assert.deepEqual([...r.main].sort(), ['build 1', 'build 2', 'build 3'], out)
  assert.equal(r.merges, '')
  assert.deepEqual(r.labels, { 1: 'built', 2: 'built', 3: 'built' })
})

test('failed checks after a rebase: built, not landed; the ticket it blocks builds in the same lane', async () => {
  const s = setup(
    {
      1: 'areas: a\nwrites: a.txt',
      2: 'areas: b\nwrites: b.txt',
      3: '**Blocked by:** #2, #1\nareas: b\nwrites: b.txt',
    },
    { landCheck: [{ dir: '.', run: 'node -e "process.exit(1)"' }] },
  )
  const out = await run(s.root)
  const r = after(s)
  // One of the two lands first; the other is rebased onto it, so it is checked, and fails.
  assert.equal(r.main.length, 1, out)
  assert.deepEqual(r.labels, { 1: 'built', 2: 'built', 3: 'built' }, out)
  assert.match(out, /takes #3/)
})

// Windows names the variable `Path` in some windows and `PATH` in others.
test(
  'the checks find their programs when the path variable is spelled Path',
  { skip: process.platform !== 'win32' },
  async () => {
    const s = setup(
      { 1: 'areas: a\nwrites: a.txt', 2: 'areas: b\nwrites: b.txt' },
      { landCheck: [{ dir: '.', run: 'node -e "process.exit(0)"' }] },
    )
    const { PATH, ...env } = { ...process.env, PATH: process.env.PATH }
    delete env.Path
    const out = await run(s.root, { ...env, Path: PATH })
    assert.deepEqual(after(s).main.sort(), ['build 1', 'build 2'], out)
  },
)

test("parked commits stay in their lane, and hold only that lane's areas", async () => {
  const s = setup({ 1: 'areas: a\nwrites: a.txt\nparks', 2: 'areas: b\nwrites: b.txt' })
  const out = await run(s.root)
  const r = after(s)
  assert.deepEqual(r.main, ['build 2'], out)
  assert.equal(r.labels[1], 'needsOwner')
  const held = JSON.parse(fs.readFileSync(path.join(s.root, '.queue', 'held.json'), 'utf8'))
  assert.deepEqual(held, { queue: { issues: [1], areas: ['a'] } })
})

test('a lane left dirty stops; the other goes on', async () => {
  const s = setup({
    1: 'areas: a\nwrites: a.txt\nleaves dirt',
    2: 'areas: b\nwrites: b.txt',
    3: 'areas: b\nwrites: b.txt',
  })
  const out = await run(s.root)
  const r = after(s)
  assert.deepEqual(r.labels, { 1: 'needsOwner', 2: 'built', 3: 'built' }, out)
  assert.deepEqual(r.main, ['build 2', 'build 3'], out)
})

const shares = { sharedAreas: { a: 2 } }
const read = (s, f) => fs.readFileSync(path.join(s.root, f), 'utf8').replace(/\r\n/g, '\n')
const comments = (s) =>
  JSON.parse(fs.readFileSync(s.at('issues.json'), 'utf8'))
    .flatMap((i) => i.comments.map((c) => c.body))
    .join('\n')

test('two tickets in a shared area add to one file: both land, with no session and no owner', async () => {
  const s = setup(
    { 1: 'areas: a\nwrites: a.txt', 2: 'areas: a\nwrites: a.txt' },
    {
      ...shares,
      conflict: { regenerate: [{ dir: '.', run: "node -e \"fs.writeFileSync('made.txt','1')\"" }] },
    },
    { 'a.txt': 'start\n' },
  )
  const out = await run(s.root)
  const r = after(s)
  assert.deepEqual(r.log.slice(0, 2).sort(), ['start 1', 'start 2'], out)
  assert.ok(!r.log.includes('resolve'), out)
  assert.deepEqual(read(s, 'a.txt').trim().split('\n').sort(), ['1', '2', 'start'], out)
  assert.equal(read(s, 'made.txt'), '1')
  assert.deepEqual(r.labels, { 1: 'built', 2: 'built' })
  assert.match(comments(s), /resolved by script/)
})

// The two tickets rewrite the same line, so the script can't do it.
const rewrites = (how, config = {}) =>
  setup(
    { 1: 'areas: a\nwrites: a.txt\nreplaces', 2: 'areas: a\nwrites: a.txt\nreplaces' },
    { ...shares, ...config },
    { 'a.txt': 'start\n', 'how.txt': how },
  )

test('a conflict that needs judgement is resolved by a session', async () => {
  const s = rewrites('keeps both')
  const out = await run(s.root)
  const r = after(s)
  assert.ok(r.log.includes('resolve'), out)
  assert.equal(read(s, 'a.txt'), 'both\n', out)
  assert.deepEqual([...r.main].sort(), ['build 1', 'build 2'], out)
  assert.match(comments(s), /resolved by a session, then checked. SAID/)
})

for (const [name, how, config] of [
  ['the session gives up', 'gives up'],
  ['the session says resolved but left the rebase open', 'lies'],
  [
    'the checks fail after it',
    'keeps both',
    { conflict: { check: [{ dir: '.', run: 'node -e "process.exit(1)"' }] } },
  ],
]) {
  test(`${name}: built, not landed, and the branch is as it was`, async () => {
    const s = rewrites(how, config)
    const out = await run(s.root)
    const r = after(s)
    assert.equal(r.main.length, 1, out)
    assert.deepEqual(r.labels, { 1: 'built', 2: 'built' }, out)
    assert.match(comments(s), /Built, not landed/)
    for (const dir of ['q', 'q-2']) {
      assert.equal(git(['status', '--porcelain'], s.at(dir)).trim(), '')
      assert.equal(git(['log', '--format=%s', '-2'], s.at(dir)).trim().split('\n')[1], 'start', out)
    }
  })
}
