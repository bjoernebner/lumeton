import type { Catalog } from '../protocol/wireTypes';
import type { NodeValue } from './valueWidgets';
import { controlScalarRange, turnedWholeNumber } from './controlScalars';
import { fullHueCss, saturationCss } from './hsCss';
import {
  NOTE_VALUE_COUNT,
  formatNoteValueLabel,
  noteValueSelectOptions,
  noteValueStepIndex,
  stepNoteValue,
} from './noteValueChoices';
import {
  isSignedReading,
  readOfShare,
  readingEnds,
  readingUnit,
  shareOfRead,
  signedFigure,
  type ShareReading,
} from './readUnits';
import { temperatureCss } from './temperatureCss';
import { temperatureText, typedTemperature } from './temperatureText';
import { unitFigure } from './unitDecimals';

/** In degrees. */
const HUE_STEP = 2;

/**
 * A node value as a number field shows it, and the way back. A percent follows its `reading`, and a note
 * value is an index into the fixed list, which grows toward longer notes.
 */
export interface NodeValueNumber {
  number: number;
  toValue: (number: number) => NodeValue;
  min: number;
  max: number;
  step: number;
  unit?: string;
  swatch?: (number: number) => string;
  wrap?: boolean;
  format?: (number: number) => string;
  parse?: (text: string) => number | null;
  turn?: (start: number, steps: number) => number;
}

/** The longest note has the highest index, so dragging up lengthens the note. */
const notePlace = (index: number) => NOTE_VALUE_COUNT - 1 - index;
const LONGEST = { numerator: 16, denominator: 1 };

/** By name; a bare whole number means whole notes (`2` is `2/1`). */
function typedNotePlace(text: string): number | null {
  const spoken = text.replace(/\s/g, '').toLowerCase();
  const written = /^\d+$/.test(spoken) ? `${spoken}/1` : spoken;
  const match = noteValueSelectOptions(LONGEST).find(
    (option) => option.label.replace(/\s/g, '').toLowerCase() === written,
  );
  if (!match) return null;
  const [numerator, denominator] = match.value.split('/').map(Number);
  if (!numerator || !denominator) return null;
  return notePlace(noteValueStepIndex({ numerator, denominator }));
}

/** `ofHue` is for a saturation: the share of its hue. */
export function nodeValueNumber(
  value: NodeValue,
  catalog: Catalog,
  reading: ShareReading = 'level',
  ofHue?: number,
): NodeValueNumber {
  if ('noteValue' in value) {
    const stored = value.noteValue;
    const storedPlace = notePlace(noteValueStepIndex(stored));
    return {
      number: storedPlace,
      min: 0,
      max: NOTE_VALUE_COUNT - 1,
      step: 1,
      // A value outside the list keeps its text until it is changed.
      format: (place) =>
        place === storedPlace
          ? formatNoteValueLabel(stored, true)
          : formatNoteValueLabel(stepNoteValue(LONGEST, notePlace(place)), true),
      parse: typedNotePlace,
      toValue: (place) => ({ noteValue: stepNoteValue(LONGEST, notePlace(place)) }),
    };
  }
  if ('percent' in value) {
    const share = {
      number: readOfShare(reading, value.percent),
      ...readingEnds(reading),
      toValue: (read: number) => ({ percent: shareOfRead(reading, read) }),
    };
    if (reading === 'temperature') {
      return {
        ...share,
        step: 1,
        swatch: (read) => temperatureCss(shareOfRead(reading, read)),
        format: temperatureText,
        parse: typedTemperature,
      };
    }
    const hue = reading === 'hue';
    return {
      ...share,
      step: hue ? HUE_STEP : 1,
      unit: readingUnit(reading),
      ...(hue ? { wrap: true, swatch: fullHueCss } : {}),
      ...(ofHue === undefined ? {} : { swatch: saturationCss(ofHue) }),
      ...(isSignedReading(reading) ? { format: signedFigure } : {}),
    };
  }
  if ('milliseconds' in value) {
    const range = controlScalarRange(catalog, 'milliseconds');
    return {
      number: value.milliseconds,
      min: range.min,
      max: range.max,
      step: 1,
      unit: range.unit ?? undefined,
      turn: (start, steps) => turnedWholeNumber('milliseconds', range, start, steps),
      toValue: (milliseconds) => ({ milliseconds }),
    };
  }
  if ('step' in value) {
    const { min, max } = catalog.valueRanges.step;
    return { number: value.step, min, max, step: 1, toValue: (step) => ({ step }) };
  }
  const { min, max } = catalog.valueRanges.seed;
  return { number: value.seed, min, max, step: 1, toValue: (seed) => ({ seed }) };
}

/** For a read-only value: `40 %`, `190°`, `Warm 50 %`, `1/4 T`. */
export function nodeValueText(
  value: NodeValue,
  catalog: Catalog,
  reading: ShareReading = 'level',
): string {
  const { number, unit, format } = nodeValueNumber(value, catalog, reading);
  if (unit === undefined) return format ? format(number) : String(number);
  const figure = format ? format(number) : unitFigure(number, unit);
  return unit === '°' ? `${figure}${unit}` : `${figure} ${unit}`;
}
