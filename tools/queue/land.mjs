// Keeping the queue branch in step with main, and landing finished tickets on it. Pure
// functions of paths ({ root, dir, branch, base }), tested against throwaway repos in
// `land.test.mjs`. History stays linear: rebase, then fast-forward, never a merge commit.
import fs from 'node:fs'
import path from 'node:path'
import { git, headOf, isClean } from './worktree.mjs'

const failure = (e) => String(e.stderr || e.message).trim()

// Rebases the queue branch onto main. A conflict is aborted, which leaves the worktree clean
// at its previous tip; with `keepConflict` it is left for the owner to resolve instead.
export function rebaseOntoMain({ dir, base }, { keepConflict = false } = {}) {
  try {
    git(['rebase', base], dir)
    return { ok: true }
  } catch (e) {
    if (!keepConflict) git(['rebase', '--abort'], dir)
    return { ok: false, detail: failure(e) }
  }
}

const START = '<<<<<<< '
const BASE = '|||||||'
const MIDDLE = '======='
const END = '>>>>>>> '

// A file with diff3 conflict markers, resolved when in every conflict both sides only added lines
// at the same place: main's lines, then the ticket's. Null when a side changed or removed a line.
export function keepBothAdditions(text) {
  const out = []
  let part = null // 'main' | 'base' | 'ticket' inside a conflict
  for (const line of text.split('\n')) {
    if (part === null && line.startsWith(START)) part = 'main'
    else if (part === 'main' && line.startsWith(BASE)) part = 'base'
    else if (part === 'base' && line.trimEnd() === MIDDLE) part = 'ticket'
    else if (part === 'ticket' && line.startsWith(END)) part = null
    else if (part === 'base') return null
    else out.push(line)
  }
  return part === null ? out.join('\n') : null
}

const unmerged = (dir) =>
  git(['diff', '--name-only', '--diff-filter=U', '-z'], dir).split('\0').filter(Boolean)

const rebasing = (dir) =>
  ['rebase-merge', 'rebase-apply'].some((d) =>
    fs.existsSync(path.resolve(dir, git(['rev-parse', '--git-path', d], dir).trim())),
  )

// Resolves one conflicted file when that needs no judgement; returns whether it did. A file in
// `generated` (a path, or a folder ending in "/") takes main's version, to be generated again;
// lines added by both sides are all kept.
function resolveFile(dir, f, generated) {
  try {
    if (generated.some((g) => (g.endsWith('/') ? f.startsWith(g) : f === g))) {
      // While rebasing, "ours" is main.
      git(['checkout', '--ours', '--', f], dir)
    } else {
      // Stage 1 is the version both sides started from: without it, each made its own file.
      if (!/ 1\t/.test(git(['ls-files', '-u', '--', f], dir))) return false
      git(['checkout', '--conflict=diff3', '--', f], dir)
      const kept = keepBothAdditions(fs.readFileSync(path.join(dir, f), 'utf8'))
      if (kept === null) return false
      fs.writeFileSync(path.join(dir, f), kept)
    }
    git(['add', '--', f], dir)
    return true
  } catch {
    return false // a side deleted it
  }
}

// Rebases onto main, resolving by itself the conflicts that need no judgement (`files`). At a
// commit with any other conflict it stops, the rebase still open and those files `left`. The caller
// checks the result: two additions can still be wrong together.
export function rebaseKeepingBoth({ dir, branch, base }, { generated = [] } = {}) {
  const before = headOf(dir)
  const files = new Set()
  try {
    let done = rebaseOntoMain({ dir, base }, { keepConflict: true }).ok
    while (!done) {
      const conflicted = unmerged(dir)
      if (!conflicted.length) throw new Error('the rebase stopped without a conflict')
      const left = conflicted.filter((f) => !resolveFile(dir, f, generated))
      for (const f of conflicted) if (!left.includes(f)) files.add(f)
      if (left.length) return { ok: false, files: [...files], left }
      try {
        git(['-c', 'core.editor=true', 'rebase', '--continue'], dir)
        done = true
      } catch (e) {
        if (!unmerged(dir).length) throw e
      }
    }
    return { ok: true, files: [...files] }
  } catch (e) {
    undoRebase({ dir, branch }, before)
    return { ok: false, files: [], left: [], detail: failure(e) }
  }
}

// Puts the queue branch back at `before`, whatever state a rebase was left in. Only for a
// worktree that was clean before the rebase: everything since is thrown away.
export function undoRebase({ dir, branch }, before) {
  if (rebasing(dir)) git(['rebase', '--abort'], dir)
  if (git(['branch', '--show-current'], dir).trim() !== branch) git(['checkout', '-f', branch], dir)
  git(['reset', '--hard', before], dir)
  git(['clean', '-fd'], dir)
}

// What is wrong with a rebase someone else finished, or null: it must be over, clean, on top of
// main, and still have every ticket's commits (`issues`, from `notLanded` before it).
export function rebaseProblem(o, issues) {
  const { dir, branch, base } = o
  if (rebasing(dir)) return 'the rebase was not finished'
  if (git(['branch', '--show-current'], dir).trim() !== branch) return `it left ${branch}`
  if (!isClean(dir)) return 'it left uncommitted changes'
  try {
    git(['merge-base', '--is-ancestor', base, branch], dir)
  } catch {
    return `the branch is not on top of ${base}`
  }
  const now = notLanded(o).map((c) => c.issue)
  const lost = issues.filter((i) => !now.includes(i))
  return lost.length ? `commits were lost: ${lost.map((i) => `#${i}`).join(', ')}` : null
}

// Rebases the whole stack onto main, then fast-forwards main to it from the main folder.
// Returns { landed: true } or { landed: false, reason, detail }, reason being "conflict",
// "main-folder-branch" or "overlap". Nothing is ever lost: every failure leaves both folders
// as they were.
export function land(o, opts = {}) {
  const { root, branch, base } = o
  const current = git(['branch', '--show-current'], root).trim()
  if (current !== base) {
    return {
      landed: false,
      reason: 'main-folder-branch',
      detail: `the main folder is on "${current || 'a detached HEAD'}", not ${base}`,
    }
  }
  const rebased = rebaseOntoMain(o, opts)
  if (!rebased.ok) return { landed: false, reason: 'conflict', detail: rebased.detail }
  try {
    git(['merge', '--ff-only', branch], root)
  } catch (e) {
    const detail = failure(e)
    if (/overwritten|untracked working tree files/.test(detail)) {
      return { landed: false, reason: 'overlap', detail }
    }
    throw e
  }
  return { landed: true }
}

// Commits on the queue branch that aren't on main, oldest first, each mapped to its issue by
// the "Fixes #N" line (null when it has none).
export function notLanded({ root, branch, base }) {
  const out = git(['log', '--reverse', '--format=%H%x1f%s%x1f%b%x1e', `${base}..${branch}`], root)
  return out
    .split('\x1e')
    .map((r) => r.trim())
    .filter(Boolean)
    .map((r) => {
      const [hash, subject, body = ''] = r.split('\x1f')
      const m = body.match(/\bFixes #(\d+)/i)
      return { hash, subject, issue: m ? Number(m[1]) : null }
    })
}

export const REASONS = {
  unresolved:
    'the rebase onto main conflicted, and a session could not resolve it (put back as it was)',
  checks: 'the checks failed once it was rebased onto newer work on main',
  conflict: 'the rebase onto main conflicted (aborted; the queue worktree is clean)',
  'main-folder-branch': 'the main folder is on another branch',
  overlap: "the main folder's uncommitted edits overlap the incoming files",
}
