/** A page that fails again within this time is not reloaded a second time. */
const PAGE_LIVES_MS = 10_000;
const LOADED_ANEW_AT = 'lumeton.loadedAnewAt';

/** Asks first if a reload has not helped. */
function loadBrowserPageAnew() {
  const loadedAnewAt = Number(sessionStorage.getItem(LOADED_ANEW_AT) ?? 0);
  const again = Date.now() - loadedAnewAt < PAGE_LIVES_MS;
  if (again && !window.confirm('Lumeton cannot show this page. Load it again?')) return;
  sessionStorage.setItem(LOADED_ANEW_AT, String(Date.now()));
  window.location.reload();
}

/**
 * For an error during rendering, after which React leaves the window empty. The engine goes on, so the page
 * reloads and finds the show as it was. In the desktop app the shell does it. Errors in event handlers do not
 * come here.
 */
export function pageFailed(error: unknown) {
  console.error(error);
  const reason = error instanceof Error ? (error.stack ?? error.message) : String(error);
  if (window.lumetonDesktop) window.lumetonDesktop.pageFailed(reason);
  else loadBrowserPageAnew();
}
