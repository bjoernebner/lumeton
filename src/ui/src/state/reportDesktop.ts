import { appendLog } from './log';

/** The prefix that Electron adds to errors of the desktop shell. */
const SHELL_CALL = /^Error invoking remote method '[^']*': (Error: )?/;

/** Without Electron's prefix. */
export function shellReason(error: unknown): string {
  return (error instanceof Error ? error.message : String(error)).replace(SHELL_CALL, '');
}

/** Returns the `seq` of the line in the Log. */
export function reportDesktop(message: string, error?: unknown): number {
  const detail = error === undefined ? '' : `: ${shellReason(error)}`;
  return appendLog('desktop', `${message}${detail}`);
}
