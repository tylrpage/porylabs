// Run: node --test tools/queue/land.test.mjs
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import test from 'node:test'
import {
  keepBothAdditions,
  land,
  notLanded,
  rebaseKeepingBoth,
  rebaseOntoMain,
  rebaseProblem,
  undoRebase,
} from './land.mjs'
import { ensureWorktree, git, headOf, isClean } from './worktree.mjs'

function setup() {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'queue-land-'))
  const root = path.join(base, 'main')
  fs.mkdirSync(root)
  git(['init', '-b', 'main'], root)
  git(['config', 'user.email', 't@example.com'], root)
  git(['config', 'user.name', 't'], root)
  for (const f of ['a.txt', 'b.txt', 'c.txt']) fs.writeFileSync(path.join(root, f), 'start\n')
  git(['add', '.'], root)
  git(['commit', '-m', 'start'], root)
  const dir = path.join(base, 'wt')
  ensureWorktree({ root, dir, branch: 'queue', base: 'main' })
  const o = { root, dir, branch: 'queue', base: 'main' }
  return o
}
const commit = (cwd, file, text, msg) => {
  fs.writeFileSync(path.join(cwd, file), text)
  git(['add', file], cwd)
  git(['commit', '-m', msg], cwd)
}
// Git may check files out with Windows line endings.
const text = (dir, f) => fs.readFileSync(path.join(dir, f), 'utf8').replace(/\r\n/g, '\n')
const merges = (root) => git(['rev-list', '--merges', 'main'], root).trim()

test('main unchanged: fast-forwards', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'queue\n', 'work\n\nFixes #1')
  const r = land(o)
  assert.equal(r.landed, true)
  assert.equal(headOf(o.root), headOf(o.dir))
  assert.equal(merges(o.root), '')
})

test('main moved, clean rebase: lands with no merge commit', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'queue\n', 'work')
  commit(o.root, 'b.txt', 'manual\n', 'manual')
  assert.equal(land(o).landed, true)
  assert.equal(headOf(o.root), headOf(o.dir))
  assert.equal(merges(o.root), '')
  assert.equal(git(['log', '--format=%s', '-3'], o.root).trim(), 'work\nmanual\nstart')
})

test('conflicting rebase: aborted, worktree clean at its previous tip, reported', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'queue\n', 'work')
  const tip = headOf(o.dir)
  commit(o.root, 'a.txt', 'manual\n', 'manual')
  const r = land(o)
  assert.equal(r.landed, false)
  assert.equal(r.reason, 'conflict')
  assert.equal(headOf(o.dir), tip)
  assert.equal(isClean(o.dir), true)
  assert.equal(git(['branch', '--show-current'], o.dir).trim(), 'queue')
})

test('both sides added lines at the same place: main’s are kept, then the ticket’s', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'start\nticket\n', 'one')
  commit(o.dir, 'a.txt', 'start\nticket\nmore\n', 'two')
  commit(o.root, 'a.txt', 'start\nmain\n', 'manual')
  assert.deepEqual(rebaseKeepingBoth(o), { ok: true, files: ['a.txt'] })
  assert.equal(text(o.dir, 'a.txt'), 'start\nmain\nticket\nmore\n')
  assert.equal(git(['log', '--format=%s', '-3'], o.dir).trim(), 'two\none\nmanual')
  assert.equal(isClean(o.dir), true)
})

test('a changed line, or a file both made, is left; the files that need no judgement are done', () => {
  for (const [file, ours, theirs] of [
    ['a.txt', 'ticket\n', 'main\n'],
    ['new.txt', 'ticket\n', 'main\n'],
  ]) {
    const o = setup()
    fs.writeFileSync(path.join(o.dir, 'b.txt'), 'start\nticket\n')
    git(['add', 'b.txt'], o.dir)
    commit(o.dir, file, ours, 'work')
    const tip = headOf(o.dir)
    fs.writeFileSync(path.join(o.root, 'b.txt'), 'start\nmain\n')
    git(['add', 'b.txt'], o.root)
    commit(o.root, file, theirs, 'manual')
    assert.deepEqual(rebaseKeepingBoth(o), { ok: false, files: ['b.txt'], left: [file] })
    assert.equal(git(['diff', '--name-only', '--diff-filter=U'], o.dir).trim(), file)
    assert.equal(text(o.dir, 'b.txt'), 'start\nmain\nticket\n')
    assert.match(rebaseProblem(o, []), /not finished/)
    undoRebase(o, tip)
    assert.equal(headOf(o.dir), tip)
    assert.equal(isClean(o.dir), true)
    assert.equal(git(['branch', '--show-current'], o.dir).trim(), 'queue')
  }
})

test("a finished rebase that lost a ticket's commit is a problem", () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'x\n', 'work\n\nFixes #1')
  assert.equal(rebaseProblem(o, [1]), null)
  assert.match(rebaseProblem(o, [1, 2]), /lost: #2/)
})

test('a generated file takes main’s version', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'ticket\n', 'work')
  commit(o.root, 'a.txt', 'main\n', 'manual')
  assert.equal(rebaseKeepingBoth(o, { generated: ['a.txt'] }).ok, true)
  assert.equal(text(o.dir, 'a.txt'), 'main\n')
})

test('markers left open are not resolved', () => {
  assert.equal(keepBothAdditions('<<<<<<< a\nx\n'), null)
})

test('main folder on another branch: not landed, with the reason', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'queue\n', 'work')
  git(['checkout', '-b', 'feature'], o.root)
  const r = land(o)
  assert.equal(r.landed, false)
  assert.equal(r.reason, 'main-folder-branch')
  assert.match(r.detail, /feature/)
})

test('unrelated uncommitted edits in the main folder: still lands', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'queue\n', 'work')
  fs.writeFileSync(path.join(o.root, 'c.txt'), 'my edit\n')
  assert.equal(land(o).landed, true)
  assert.equal(fs.readFileSync(path.join(o.root, 'c.txt'), 'utf8'), 'my edit\n')
})

test('overlapping uncommitted edits: refused, reported, nothing lost', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'queue\n', 'work')
  fs.writeFileSync(path.join(o.root, 'a.txt'), 'my edit\n')
  const mainBefore = headOf(o.root)
  const r = land(o)
  assert.equal(r.landed, false)
  assert.equal(r.reason, 'overlap')
  assert.equal(headOf(o.root), mainBefore)
  assert.equal(fs.readFileSync(path.join(o.root, 'a.txt'), 'utf8'), 'my edit\n')
})

test('land over a stack of 3 commits', () => {
  const o = setup()
  commit(o.dir, 'a.txt', '1\n', 'one\n\nFixes #1')
  commit(o.dir, 'b.txt', '2\n', 'two\n\nFixes #2')
  commit(o.dir, 'c.txt', '3\n', 'three\n\nFixes #3')
  commit(o.root, 'd.txt', 'manual\n', 'manual')
  assert.equal(land(o).landed, true)
  assert.equal(Number(git(['rev-list', '--count', 'main'], o.root)) === 5, true)
  assert.equal(headOf(o.root), headOf(o.dir))
  assert.deepEqual(notLanded(o), [])
})

test('rebaseOntoMain alone: moves the branch, aborts on conflict', () => {
  const o = setup()
  commit(o.dir, 'a.txt', 'queue\n', 'work')
  commit(o.root, 'b.txt', 'manual\n', 'manual')
  assert.equal(rebaseOntoMain(o).ok, true)
  assert.equal(git(['rev-list', '--count', 'main..queue'], o.root).trim(), '1')
  commit(o.root, 'a.txt', 'clash\n', 'clash')
  assert.equal(rebaseOntoMain(o).ok, false)
  assert.equal(isClean(o.dir), true)
})

test('notLanded: commits on queue not on main, mapped to issues by Fixes #N', () => {
  const o = setup()
  commit(o.dir, 'a.txt', '1\n', 'one\n\nFixes #7')
  commit(o.dir, 'b.txt', '2\n', 'two, no ticket line')
  commit(o.dir, 'c.txt', '3\n', 'three\n\nFixes #9')
  const list = notLanded(o)
  assert.deepEqual(
    list.map((c) => [c.subject, c.issue]),
    [
      ['one', 7],
      ['two, no ticket line', null],
      ['three', 9],
    ],
  )
})
