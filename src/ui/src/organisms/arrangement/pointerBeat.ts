/** For a lane that starts at beat 0. */
export function beatAtPointer(
  e: { clientX: number; currentTarget: HTMLElement },
  beatPx: number,
): number {
  return Math.max(0, (e.clientX - e.currentTarget.getBoundingClientRect().left) / beatPx);
}
