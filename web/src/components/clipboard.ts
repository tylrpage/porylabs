// Copying to the clipboard, for every Copy button. A browser can refuse it (no permission, not
// a secure page, no clipboard at all), usually without telling the user, so a refusal is always
// said on the page and the text is left selected to copy by hand (docs/ux-guidelines.md).

/** What a Copy button says when the browser refused the copy. */
export const COPY_REFUSED =
  "Your browser didn't let porylabs copy the link. It's selected, so you can copy it yourself."

/** Copies `text`; false when the browser refused. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    return false
  }
}
