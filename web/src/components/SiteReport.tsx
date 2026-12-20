// The site's Report (docs/ux-guidelines.md, "Reporting is one place"): the header's Report
// button, and About's in its text, open the one Report dialog with nothing but what you write
// and the site's version. An open Replay's menu bar has its own Report, which attaches the game.
import { createContext, lazy, Suspense, useContext, useState, type ReactNode } from 'react'
import { SUPPORT_DATA_VERSION } from '../cards/db.ts'
import ReportButton from '../replay/ReportButton.tsx'

// Split off, so a page that never reports doesn't download the dialog.
const ReportDialog = lazy(() => import('../replay/ReportDialog.tsx'))

const OpenReport = createContext<(() => void) | null>(null)

export function SiteReportProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false)
  return (
    <OpenReport.Provider value={() => setOpen(true)}>
      {children}
      {open && (
        <Suspense fallback={null}>
          <ReportDialog
            from={{
              goals: [],
              open: null,
              going: null,
              db: null,
              cardSupport: String(SUPPORT_DATA_VERSION),
            }}
            onClose={() => setOpen(false)}
          />
        </Suspense>
      )}
    </OpenReport.Provider>
  )
}

/** The Report button that opens the site's Report; inside `SiteReportProvider` only. */
export function SiteReportButton({ className }: { className?: string }) {
  const open = useContext(OpenReport)
  if (!open) throw new Error('SiteReportButton outside SiteReportProvider')
  return <ReportButton onClick={open} className={className} />
}
