import '@testing-library/jest-dom/vitest'
import 'fake-indexeddb/auto'
import { cleanup, configure } from '@testing-library/react'
import { afterEach, vi } from 'vitest'

// The page tests load the card data, a real record or the WASM; with every file running in
// parallel that can take longer than the default 1 s wait.
configure({ asyncUtilTimeout: 5000 })

// Page tests drive one analysis worker (`FakeWorker` answers whole runs); the pool of many has
// its own tests (game/analysis.test.ts).
Object.defineProperty(navigator, 'hardwareConcurrency', { value: 1, configurable: true })

// The first-visit welcome dialog stays out of the page tests (many clear localStorage);
// its own tests unmock it.
vi.mock('./components/WelcomeDialog.tsx', () => ({ default: () => null }))

afterEach(() => {
  cleanup()
})
