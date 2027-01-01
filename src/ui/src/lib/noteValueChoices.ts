import type { NoteValue } from '../protocol/wireTypes';

/**
 * The note values the UI offers. A triplet such as 1/4 T is stored as its fraction, 1/6. There is no 1/64 T,
 * because the engine takes no denominator above 64.
 */
interface NoteValueChoice {
  id: string;
  label: string;
  /** For curve keys. */
  shortLabel: string;
  numerator: number;
  denominator: number;
}

const NOTE_VALUE_CHOICES: readonly NoteValueChoice[] = [
  { id: '16/1', label: '16/1', shortLabel: '16/1', numerator: 16, denominator: 1 },
  { id: '8/1', label: '8/1', shortLabel: '8/1', numerator: 8, denominator: 1 },
  { id: '4/1', label: '4/1', shortLabel: '4/1', numerator: 4, denominator: 1 },
  { id: '2/1', label: '2/1', shortLabel: '2/1', numerator: 2, denominator: 1 },
  { id: '1/1', label: '1/1', shortLabel: '1/1', numerator: 1, denominator: 1 },
  { id: '1/2', label: '1/2', shortLabel: '1/2', numerator: 1, denominator: 2 },
  { id: '1/3', label: '1/2 T', shortLabel: '1/2T', numerator: 1, denominator: 3 },
  { id: '1/4', label: '1/4', shortLabel: '1/4', numerator: 1, denominator: 4 },
  { id: '1/6', label: '1/4 T', shortLabel: '1/4T', numerator: 1, denominator: 6 },
  { id: '1/8', label: '1/8', shortLabel: '1/8', numerator: 1, denominator: 8 },
  { id: '1/12', label: '1/8 T', shortLabel: '1/8T', numerator: 1, denominator: 12 },
  { id: '1/16', label: '1/16', shortLabel: '1/16', numerator: 1, denominator: 16 },
  { id: '1/24', label: '1/16 T', shortLabel: '1/16T', numerator: 1, denominator: 24 },
  { id: '1/32', label: '1/32', shortLabel: '1/32', numerator: 1, denominator: 32 },
  { id: '1/48', label: '1/32 T', shortLabel: '1/32T', numerator: 1, denominator: 48 },
  { id: '1/64', label: '1/64', shortLabel: '1/64', numerator: 1, denominator: 64 },
];

export const NOTE_VALUE_COUNT = NOTE_VALUE_CHOICES.length;

function reduceFraction(num: number, den: number): { numerator: number; denominator: number } {
  let a = Math.round(num);
  let b = Math.round(den);
  while (b !== 0) {
    const next = a % b;
    a = b;
    b = next;
  }
  const g = a === 0 ? 1 : Math.abs(a);
  return { numerator: Math.round(num) / g, denominator: Math.round(den) / g };
}

export function noteValueChoiceId(value: NoteValue): string {
  const reduced = reduceFraction(value.numerator, value.denominator);
  return `${reduced.numerator}/${reduced.denominator}`;
}

export function formatNoteValueLabel(value: NoteValue, compact = false): string {
  const id = noteValueChoiceId(value);
  const known = NOTE_VALUE_CHOICES.find((item) => item.id === id);
  if (known) return compact ? known.shortLabel : known.label;
  const reduced = reduceFraction(value.numerator, value.denominator);
  return `${reduced.numerator}/${reduced.denominator}`;
}

export function noteValueFromChoiceId(id: string): NoteValue | undefined {
  const known = NOTE_VALUE_CHOICES.find((item) => item.id === id);
  if (!known) return undefined;
  return { numerator: known.numerator, denominator: known.denominator };
}

type NoteValueOption = { value: string; label: string };

/** Also includes a stored value that is not in the list. */
export function noteValueSelectOptions(value: NoteValue): NoteValueOption[] {
  const id = noteValueChoiceId(value);
  const options: NoteValueOption[] = NOTE_VALUE_CHOICES.map((item) => ({
    value: item.id,
    label: item.label,
  }));
  if (!NOTE_VALUE_CHOICES.some((item) => item.id === id)) {
    options.unshift({ value: id, label: formatNoteValueLabel(value) });
  }
  return options;
}

/** The index from the longest. A value outside the list counts as the nearest one. */
export function noteValueStepIndex(value: NoteValue): number {
  const length = Math.log(value.numerator / value.denominator);
  const distance = (item: NoteValueChoice) =>
    Math.abs(Math.log(item.numerator / item.denominator) - length);
  const nearest = NOTE_VALUE_CHOICES.reduce((best, item) =>
    distance(item) < distance(best) ? item : best,
  );
  return NOTE_VALUE_CHOICES.indexOf(nearest);
}

/** Positive `steps` go to shorter notes, limited to the list. */
export function stepNoteValue(value: NoteValue, steps: number): NoteValue {
  const index = Math.min(
    NOTE_VALUE_CHOICES.length - 1,
    Math.max(0, noteValueStepIndex(value) + steps),
  );
  const next = NOTE_VALUE_CHOICES[index];
  if (!next) return value;
  return { numerator: next.numerator, denominator: next.denominator };
}

const isPowerOfTwo = (n: number) => n >= 1 && Number.isInteger(Math.log2(n));

/** Neither a triplet nor a value outside the list. */
export function isStraightNoteValue(value: NoteValue): boolean {
  const { numerator, denominator } = reduceFraction(value.numerator, value.denominator);
  return (
    (numerator === 1 && isPowerOfTwo(denominator)) || (denominator === 1 && isPowerOfTwo(numerator))
  );
}

/** In whole notes, for sorting. */
const wholeNotes = (value: NoteValue) => value.numerator / value.denominator;

/** The steps of a curve, longest first: the fixed list and every other value in `used`. */
export function noteValueScale(used: readonly NoteValue[]): NoteValue[] {
  const scale = new Map<string, NoteValue>(
    NOTE_VALUE_CHOICES.map((item) => [
      item.id,
      { numerator: item.numerator, denominator: item.denominator },
    ]),
  );
  for (const value of used) {
    const id = noteValueChoiceId(value);
    if (!scale.has(id)) scale.set(id, reduceFraction(value.numerator, value.denominator));
  }
  return [...scale.values()].sort((a, b) => wholeNotes(b) - wholeNotes(a));
}

/** -1 when it is not in `scale`. */
export function noteValueScaleIndex(scale: readonly NoteValue[], value: NoteValue): number {
  const id = noteValueChoiceId(value);
  return scale.findIndex((item) => noteValueChoiceId(item) === id);
}

/** From the live value, which is a length in beats. */
export function noteValueOfBeats(beats: number): NoteValue | undefined {
  for (let denominator = 1; denominator <= 64; denominator += 1) {
    const numerator = Math.round((beats * denominator) / 4);
    if (numerator >= 1 && numerator <= 64 && (4 * numerator) / denominator === beats) {
      return reduceFraction(numerator, denominator);
    }
  }
  return undefined;
}
