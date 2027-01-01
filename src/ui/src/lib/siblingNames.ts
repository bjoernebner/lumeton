export type NamedSibling = { readonly id: string; readonly name: string };

/**
 * The number shown after a name that several siblings share: none for the first, then 2, 3 and so on. Lumeton
 * never changes a name of the user, so duplicates are possible. With `kindOf` only siblings of the same kind
 * count together, e.g. a Dim `Level` and a Generic `Level` have no number.
 */
export function siblingNumbers<Sibling extends NamedSibling>(
  siblings: readonly Sibling[],
  kindOf: (sibling: Sibling) => string = () => '',
): ReadonlyMap<string, number> {
  const seen = new Map<string, number>();
  const numbers = new Map<string, number>();
  for (const sibling of siblings) {
    const number = nextSiblingNumber(seen, `${kindOf(sibling)}\n${sibling.name}`);
    if (number !== undefined) numbers.set(sibling.id, number);
  }
  return numbers;
}

/** For effects. Groups use `byGroupType`. */
export const byType = (sibling: { readonly type: string }) => sibling.type;

/** Undefined for the first one. */
function nextSiblingNumber(seen: Map<string, number>, key: string): number | undefined {
  const count = (seen.get(key) ?? 0) + 1;
  seen.set(key, count);
  return count > 1 ? count : undefined;
}
