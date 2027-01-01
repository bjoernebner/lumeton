import type { EffectType } from '../protocol/wireTypes';

/** `1 fixture` or `3 fixtures`; `many` for an irregular plural. */
export function countOf(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** An entry of a menu from words that are printed small elsewhere: `Warm White` for `warm white`. */
export function menuWords(words: string): string {
  return words.replace(/\b[a-z]/g, (letter) => letter.toUpperCase());
}

/** The engine refuses to change the program or stage while playing. */
export const STOP_FIRST = 'Stop playback first';

export const EFFECT_TYPE_LABELS: Record<EffectType, string> = {
  dim: 'Dim',
  color: 'Color',
  motion: 'Motion',
  generic: 'Generic',
};
