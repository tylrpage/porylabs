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

// A ticket whose areas can't be told gets all of them, so it runs alone.
export function areasFor(ticket, areas, classify) {
  const names = Object.keys(areas ?? {})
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
// met: { number, blockers, areas }. `running` is the tickets being built now: { areas }.
// `held` is, per lane name, what sits on that lane's branch and not yet on main:
// { issues, areas }.
//
// - A ticket that has work, or a blocker's work, on a lane's branch runs only in that lane.
// - Unlanded work holds its areas against every other lane: building there again would conflict.
// - A ticket that has to wait holds its areas too, so a later one never overtakes it there and a
//   ticket that needs every area gets its turn.
export function pick({ lane, candidates, running, held = {} }) {
  const taken = running.flatMap((r) => r.areas)
  const others = Object.entries(held).filter(([name]) => name !== lane)
  const heldElsewhere = others.flatMap(([, h]) => h.areas)
  for (const c of candidates) {
    const needs = [c.number, ...(c.blockers ?? [])]
    const pinnedElsewhere = others.some(([, h]) => overlap(needs, h.issues))
    if (!pinnedElsewhere && !overlap(c.areas, taken) && !overlap(c.areas, heldElsewhere)) return c
    taken.push(...c.areas)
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
