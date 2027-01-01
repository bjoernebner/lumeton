/**
 * The engine sends the whole show after every edit, and parsing makes every object new. Without this every
 * component that reads the show would render again.
 */

type JsonRecord = Readonly<Record<string, unknown>>;

function isRecord(value: unknown): value is JsonRecord {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * Returns `next` with every unchanged part replaced by that of `previous`. Items of a list are matched by
 * their `id`. Only for plain JSON data.
 */
export function keepUnchanged<T>(previous: T, next: T): T {
  return keep(previous, next) as T;
}

function keep(previous: unknown, next: unknown): unknown {
  if (previous === next) return previous;
  if (Array.isArray(previous) && Array.isArray(next)) return keepList(previous, next);
  if (isRecord(previous) && isRecord(next)) return keepRecord(previous, next);
  return next;
}

function keepList(previous: readonly unknown[], next: readonly unknown[]): readonly unknown[] {
  // Only needed when an item is not where it was.
  let byId: Map<unknown, unknown> | null = null;
  let same = previous.length === next.length;
  const kept = next.map((item, index) => {
    let before = previous[index];
    if (isRecord(item) && 'id' in item && !(isRecord(before) && before.id === item.id)) {
      byId ??= new Map(previous.flatMap((old) => (isRecord(old) ? [[old.id, old]] : [])));
      before = byId.get(item.id);
    }
    const result = keep(before, item);
    if (result !== previous[index]) same = false;
    return result;
  });
  return same ? previous : kept;
}

function keepRecord(previous: JsonRecord, next: JsonRecord): JsonRecord {
  const keys = Object.keys(next);
  let same = keys.length === Object.keys(previous).length;
  const kept: Record<string, unknown> = {};
  for (const key of keys) {
    const before = Object.hasOwn(previous, key) ? previous[key] : undefined;
    const result = keep(before, next[key]);
    kept[key] = result;
    if (result !== before || !Object.hasOwn(previous, key)) same = false;
  }
  return same ? previous : kept;
}
