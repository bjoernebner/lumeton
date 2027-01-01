import type { ValueKind } from '../../protocol/wireTypes';

/**
 * The shape of a socket by its kind of value: a circle for a percent, a square for a step, a diamond for the
 * index of a light. No triangle, because that would look like play.
 */
export type PinShape = 'circle' | 'square' | 'diamond';

export const PIN_SHAPES: Record<ValueKind, PinShape> = {
  percent: 'circle',
  noteValue: 'square',
  milliseconds: 'square',
  lightIndex: 'diamond',
  step: 'square',
  seed: 'square',
};

const VALUE_KIND_LABELS: Record<ValueKind, string> = {
  percent: 'Percent',
  lightIndex: 'Light index',
  noteValue: 'Note value',
  milliseconds: 'Milliseconds',
  step: 'Step',
  seed: 'Seed',
};

/** In lowercase: `percent`, `note value`. */
export function kindWord(kind: ValueKind): string {
  return VALUE_KIND_LABELS[kind].toLowerCase();
}
