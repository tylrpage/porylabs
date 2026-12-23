// Running several tickets at once: which ticket a free lane takes. A lane is one worktree on
// its own branch. Each ticket is given the areas of the repo it may edit (the config's
// `areas`), and two tickets run at once only when they share none. Pure functions: no git,
// no GitHub.
import path from 'node:path'

// The lanes: the first is the config's worktree, the rest are numbered copies of it
// (../porytools-queue-2 on queue-2). Only the first shares the main folder's cargo target:
// two folders building the same crate into one target overwrite each other's outputs.
export function lanesOf({ root, worktree = {}, count = 1 }) {
  const dir = path.resolve(root, worktree.dir ?? '../porytools-queue')
  const branch = worktree.branch ?? 'queue'
  return Array.from({ length: count }, (_, i) => {
    const suffix = i === 0 ? '' : `-${i + 1}`
    const at = `${dir}${suffix}`
    return {
      name: `${branch}${suffix}`,
      dir: at,
      branch: `${branch}${suffix}`,
      target: path.join(i === 0 ? root : at, 'solver', 'target'),
    }
  })
}

export function areasPrompt({ title, body }, areas) {
  const list = Object.entries(areas).map(([name, what]) => `- ${name}: ${what}`)
  return [
    'Several unattended coding sessions build tickets in one repo at the same time. Two may run together only when they edit different areas.',
    `The areas:\n${list.join('\n')}`,
    'List the areas whose files this ticket has to change to meet its acceptance criteria. Most tickets change one or two. An area it only uses, reads, checks against or mentions is not one it changes; tests and docs belong to the area they are about. Add an area you are unsure of only when a criterion could not be met without changing it.',
    'Answer with only the area names, separated by commas.',
    `Ticket title: ${title}\n\n${body ?? ''}`,
  ].join('\n\n')
}

// The areas in the answer's last line that names any; null when none does.
export function parseAreas(answer, names) {
  const lines = (answer ?? '').toLowerCase().split('\n').reverse()
  for (const line of lines) {
    const words = line.match(/[a-z0-9-]+/g) ?? []
    const found = names.filter((n) => words.includes(n))
    if (found.length) return found
  }
  return null
}

// "**Areas:** words" in the body: the ticket says its areas itself. Null without the line.
// `unknown` are names the config doesn't have.
export function statedAreas(body, names) {
  const line = (body ?? '').match(/^\*\*Areas:\*\*(.*)$/m)
  if (!line) return null
  const words = line[1].toLowerCase().match(/[a-z0-9-]+/g) ?? []
  return {
    areas: names.filter((n) => words.includes(n)),
    unknown: words.filter((w) => !names.includes(w)),
  }
}

// The ticket's own line, else what the classifier reads from it. A ticket whose areas can't be
// told gets all of them, so it runs alone.
export function areasFor(ticket, areas, classify) {
  const names = Object.keys(areas ?? {})
  const stated = statedAreas(ticket.body, names)
  if (stated?.areas.length && !stated.unknown.length)
    return { areas: stated.areas, why: 'stated in the ticket' }
  if (stated) return { areas: names, why: 'its Areas line names no known area, so it runs alone' }
  try {
    const found = parseAreas(classify(areasPrompt(ticket, areas)), names)
    if (found) return { areas: found, why: 'read from the ticket' }
  } catch {
    // classifier unavailable or timed out
  }
  return { areas: names, why: "couldn't be told, so it runs alone" }
}

const overlap = (a, b) => a.some((x) => b.includes(x))

// The first ticket `lane` may start, or null. `candidates` are in queue order, their blockers
// met: { number, blockers, areas }. `running` is the tickets being built now: { lane, areas }.
// `held` is, per lane name, what sits on that lane's branch and not yet on main:
// { issues, areas }. `shared` is the areas several tickets may change at once, with how many.
//
// - A shared area is shared only between tickets that change nothing else: one that changes
//   another area too reworks what the others build on, so it has the shared one to itself.
// - A ticket that has work, or a blocker's work, on a lane's branch runs only in that lane.
// - Unlanded work holds its areas against every other lane: building there again would conflict.
// - A ticket that has to wait holds its areas too, so a later one never overtakes it there and a
//   ticket that needs every area gets its turn.
export function pick({ lane, candidates, running, held = {}, shared = {} }) {
  const others = Object.entries(held).filter(([name]) => name !== lane)
  const limit = (area) => shared[area] ?? 1
  const share = (areas, area) => (areas.length === 1 ? 1 : limit(area))
  const used = {}
  const take = (areas) => {
    for (const a of areas) used[a] = (used[a] ?? 0) + share(areas, a)
  }
  const fits = (areas) => areas.every((a) => (used[a] ?? 0) + share(areas, a) <= limit(a))
  // A lane's running ticket and the work held on its branch are one use of an area, not two.
  for (const r of running) take([...new Set([...r.areas, ...(held[r.lane]?.areas ?? [])])])
  for (const [name, h] of others) if (!running.some((r) => r.lane === name)) take(h.areas)
  for (const c of candidates) {
    const needs = [c.number, ...(c.blockers ?? [])]
    const pinnedElsewhere = others.some(([, h]) => overlap(needs, h.issues))
    if (!pinnedElsewhere && fits(c.areas)) return c
    take(c.areas)
  }
  return null
}

// One at a time, in order: landings share main and the main folder.
export function mutex() {
  let last = Promise.resolve()
  return (fn) => {
    const next = last.then(fn)
    last = next.catch(() => {})
    return next
  }
}
