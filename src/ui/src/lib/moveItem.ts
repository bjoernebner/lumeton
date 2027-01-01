/** In place. `to` is limited to the list. */
export function moveItem<T>(list: T[], from: number, to: number): void {
  const item = list[from];
  if (item === undefined) return;
  list.splice(from, 1);
  list.splice(Math.max(0, Math.min(to, list.length)), 0, item);
}
