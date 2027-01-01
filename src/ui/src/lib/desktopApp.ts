/**
 * False in a browser with remote access. There is no menu then, and file dialogs are disabled, because they
 * would open on the computer that runs Lumeton.
 */
export const isDesktopApp = window.lumetonDesktop !== undefined;

/** The reason why such an action is disabled; undefined in the desktop app. */
export const desktopOnly: string | undefined = isDesktopApp
  ? undefined
  : 'Only in the Lumeton desktop app';
