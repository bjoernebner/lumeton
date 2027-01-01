import tokensCss from '../../src/styles/tokens.css?raw';

/** Every custom property of `tokens.css`, in the order of the file. */
const TOKENS: ReadonlyMap<string, string> = new Map(
  [...tokensCss.matchAll(/^\s*(--[\w-]+):\s*([^;]+);/gm)].map(([, name = '', value = '']) => [
    name,
    value,
  ]),
);

/** Resolves tokens that refer to other tokens. */
export function tokenValue(name: string): string {
  const value = TOKENS.get(name);
  if (value === undefined) throw new Error(`tokens.css has no ${name}.`);
  const other = /^var\((--[\w-]+)\)$/.exec(value)?.[1];
  return other === undefined ? value : tokenValue(other);
}

/** The tokens that begin with `prefix`, e.g. `--ui-space-`. */
export function tokenNames(prefix: string): string[] {
  return [...TOKENS.keys()].filter((name) => name.startsWith(prefix));
}
