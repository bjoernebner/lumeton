import type { AccentColor } from '../protocol/wireTypes';

/** In picker order. The record makes TypeScript check that no color is missing. */
const NAMES: Record<AccentColor, string> = {
  red: 'Red',
  orange: 'Orange',
  amber: 'Amber',
  yellow: 'Yellow',
  lime: 'Lime',
  green: 'Green',
  teal: 'Teal',
  cyan: 'Cyan',
  blue: 'Blue',
  indigo: 'Indigo',
  violet: 'Violet',
  pink: 'Pink',
};

/** The values are in tokens.css (`--ui-accent-*`). */
export function accentColorCss(color: AccentColor): string {
  return `var(--ui-accent-${color})`;
}

/** In picker order, with the name for the tooltip. */
export const ACCENT_PALETTE: readonly { id: AccentColor; color: string; name: string }[] = (
  Object.keys(NAMES) as AccentColor[]
).map((id) => ({ id, color: accentColorCss(id), name: NAMES[id] }));
