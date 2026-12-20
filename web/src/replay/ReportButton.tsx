// The Report button (docs/ux-guidelines.md, "Reporting is one place"): the menu bar's, the
// site header's, and About's in its text. Each opens the Report dialog. Just the flag, with
// what it's for in a tip on hover or keyboard focus (".hover-tip"), which screen readers get
// as its description.
import { useId } from 'react'
import Icon from './Icons.tsx'
import './report.css'

export const REPORT_TIP = 'Report a problem or share feedback'

export default function ReportButton({
  onClick,
  className,
}: {
  onClick(): void
  className?: string
}) {
  const tip = useId()
  return (
    <button
      type="button"
      className={['menu-button report-button', className].filter(Boolean).join(' ')}
      onClick={onClick}
      aria-label="Report"
      aria-describedby={tip}
    >
      <Icon name="report" />
      <span id={tip} className="hover-tip report-tip cut floating" aria-hidden="true">
        {REPORT_TIP}
      </span>
    </button>
  )
}
