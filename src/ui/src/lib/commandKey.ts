/**
 * The computer whose keyboard is used. In a browser with remote access that is the one of the browser, not
 * the one that runs Lumeton.
 */
export const isMac = /^(Mac|iP)/.test(navigator.platform);

interface Modifiers {
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
}

/** Cmd on a Mac, where Ctrl with a click is the right click, and Ctrl everywhere else. */
export function holdsCommandKey(e: Modifiers): boolean {
  return isMac ? e.metaKey : e.ctrlKey;
}

/** The command key without another modifier, only that Shift is up to the caller. */
export function holdsOnlyCommandKey(e: Modifiers & { readonly altKey: boolean }): boolean {
  return holdsCommandKey(e) && !(isMac ? e.ctrlKey : e.metaKey) && !e.altKey;
}

/** Both keys on every system, because two fingers that zoom on a touchpad arrive as a wheel with Ctrl. */
export function isZoomWheel(e: Modifiers): boolean {
  return e.ctrlKey || e.metaKey;
}

/** On a Mac, Ctrl with the left button. The menu opens by itself. */
export function isMacRightClick(e: Modifiers & { readonly button: number }): boolean {
  return isMac && e.button === 0 && e.ctrlKey;
}

/** How a key with the command key is printed: `Ctrl+C`, or `⌘C` on a Mac. */
export const commandCap = (key: string) => (isMac ? `⌘${key}` : `Ctrl+${key}`);

export const shiftCap = (key: string) => (isMac ? `⇧${key}` : `Shift+${key}`);

export const DELETE_CAP = isMac ? '⌫' : 'Del';
