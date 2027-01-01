/** What the host says to a code. It takes one per second. */
export type RemoteCodeAnswer = 'right' | 'wrong' | 'tooSoon' | 'unreachable';

/** `482 913`, easier to read out and to type than six digits in a row. */
export function formatRemoteCode(code: string): string {
  return `${code.slice(0, 3)} ${code.slice(3)}`;
}
