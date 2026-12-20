// The Report button (docs/ux-guidelines.md, "Reporting is one place"): the menu bar's, the
// site header's, and About's in its text. Each opens the Report dialog.
import Icon from './Icons.tsx'
import './report.css'

export default function ReportButton({
  onClick,
  className,
}: {
  onClick(): void
  className?: string
}) {
  return (
    <button
      type="button"
      className={['menu-button report-button', className].filter(Boolean).join(' ')}
      onClick={onClick}
      aria-label="Report"
      title="Report a problem or share feedback"
    >
      <Icon name="report" />
    </button>
  )
}
