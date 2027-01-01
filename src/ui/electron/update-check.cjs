'use strict';

// Whether there is a newer Lumeton on GitHub. Runs only when the user asks, and downloads nothing.

const LATEST_RELEASE = 'https://api.github.com/repos/bjoernebner/lumeton/releases/latest';
const RELEASE_PAGE = 'github.com/bjoernebner/lumeton/releases/latest';
const LONGEST_WAIT_MS = 10_000;

/** `27.1.0` of `v27.1.0`, as numbers. A build that is no release has `0.0.0`. */
function numbersOf(version) {
  const numbers = /^v?(\d+)\.(\d+)\.(\d+)/.exec(version)?.slice(1).map(Number);
  if (!numbers) throw new Error(`${version} is no version of Lumeton`);
  return numbers;
}

function isNewer(version, than) {
  const [ours, theirs] = [numbersOf(than), numbersOf(version)];
  const first = ours.findIndex((number, index) => number !== theirs[index]);
  return first !== -1 && theirs[first] > ours[first];
}

/**
 * The version of the newest release, e.g. `27.2.0`, or null if `current` is as new. Rejects without an answer.
 * @param {(url: string, options: object) => Promise<Response>} fetch
 * @param {string} current
 */
async function newerRelease(fetch, current) {
  const answer = await fetch(LATEST_RELEASE, {
    headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'Lumeton' },
    signal: AbortSignal.timeout(LONGEST_WAIT_MS),
  });
  if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);
  const { tag_name: tag } = await answer.json();
  return isNewer(tag, current) ? numbersOf(tag).join('.') : null;
}

module.exports = { RELEASE_PAGE, newerRelease };
