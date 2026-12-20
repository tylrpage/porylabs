// An in-memory D1 from Miniflare with a database's real migrations applied, for the Pages
// Functions' tests.
import { readdirSync, readFileSync } from 'node:fs'
import { convertV4MiniflareOptions, Miniflare } from 'miniflare'

export type MemoryD1 = Awaited<ReturnType<Miniflare['getD1Database']>>

/** A Miniflare with one D1 bound as `binding`, every migration in `migrations` applied in
 *  order. Dispose the Miniflare after the test. */
export async function memoryD1(
  binding: string,
  migrations: URL,
): Promise<{ mf: Miniflare; db: MemoryD1 }> {
  const mf = new Miniflare(
    convertV4MiniflareOptions({
      modules: true,
      script: 'export default {}',
      d1Databases: [binding],
    }),
  )
  const db = await mf.getD1Database(binding)
  for (const file of readdirSync(migrations).sort()) {
    const sql = readFileSync(new URL(file, migrations), 'utf8')
    // D1's exec runs one statement per line; the migrations' statements span lines.
    for (const statement of sql
      .replace(/--.*$/gm, '')
      .split(';')
      .map((s) => s.trim())
      .filter(Boolean)) {
      await db.prepare(statement).run()
    }
  }
  return { mf, db }
}
