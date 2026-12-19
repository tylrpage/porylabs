import logo from '../assets/wordmark-p.svg?raw'

// The p's own size comes from CSS (index.css), not the file's.
const svg = logo.replace(/width="[^"]*"\s+height="[^"]*"/, 'preserveAspectRatio="none"')

/** The site's name as its wordmark: the logo's p stands in for the name's p. */
export default function Wordmark() {
  return (
    <>
      <span className="visually-hidden">p</span>
      <span className="brand-logo" aria-hidden="true" dangerouslySetInnerHTML={{ __html: svg }} />
      orylabs
    </>
  )
}
