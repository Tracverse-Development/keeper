/** The browser's words, pure (tested by `browser-view.test.ts`). */

/** "https://mail.google.com/mail/u/0/" → "mail.google.com"; anything unreadable → "". */
export function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return '';
  }
}

/**
 * What covers the Stage: a dialog or sheet (Settings, Studio, What's new…) or the Memory drawer.
 * The page is a native layer drawn above the window's own content, so while one of these is
 * showing the page is hidden, or it would cover it (FIX-0068).
 */
export const COVERS_THE_PAGE = '[role="dialog"], .drawer';

/** The part of an element this needs (a DOM Element has it). */
type Placed = { closest(selector: string): unknown };

/**
 * True when one of the overlays is showing. Settings and the drawer stay in the page while
 * closed, marked `aria-hidden`, so those do not count: counting them kept the page hidden for good.
 */
export function pageIsCovered(overlays: Iterable<Placed>): boolean {
  for (const overlay of overlays) {
    if (overlay.closest('[aria-hidden="true"]') === null) return true;
  }
  return false;
}
