import type { RemoteCodeAnswer } from '../lib/remoteCode';

/**
 * The host hides why it refuses a WebSocket, so a page it served asks here. The browser keeps what the code
 * is traded for as a cookie the page cannot read.
 */
const REMOTE_CODE_PATH = '/remote-code';

export type RemoteAccess = 'allowed' | 'codeNeeded' | 'unreachable';

export async function askRemoteAccess(): Promise<RemoteAccess> {
  const status = await statusOf({ method: 'GET' });
  if (status === 204) return 'allowed';
  return status === 403 ? 'codeNeeded' : 'unreachable';
}

/** The code is the six digits alone. */
export async function sendRemoteCode(code: string): Promise<RemoteCodeAnswer> {
  const status = await statusOf({ method: 'POST', body: code });
  if (status === 204) return 'right';
  if (status === 403) return 'wrong';
  return status === 429 ? 'tooSoon' : 'unreachable';
}

/** Null when the host does not answer. */
async function statusOf(request: RequestInit): Promise<number | null> {
  try {
    return (await fetch(REMOTE_CODE_PATH, { ...request, cache: 'no-store' })).status;
  } catch {
    return null;
  }
}
