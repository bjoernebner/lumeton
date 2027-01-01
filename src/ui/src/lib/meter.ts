import type { ProgramRules } from '../protocol/wireTypes';

/** A beat is a quarter note. */

export function beatsPerBar(meterNum: number, meterDen: number): number {
  return meterNum * (4 / meterDen);
}

/** Each counted from 0. For a program position see `show/tempoMap.ts`. */
function barBeatQuarter(quarters: number, barBeats: number): [number, number, number] {
  const perBar = Math.round(barBeats * 4);
  const inBar = quarters % perBar;
  return [Math.floor(quarters / perBar), Math.floor(inBar / 4), inBar % 4];
}

/** `15.0.3` is 15 bars and 3 quarter beats. */
export function formatBarLength(beats: number, barBeats: number): string {
  return barBeatQuarter(Math.round(beats * 4), barBeats).join('.');
}

const BAR_LENGTH = /^\s*(\d+)(?:[.,](\d+))?(?:[.,](\d+))?\s*$/;

/** Reads `bar.beat.quarter`; beat and quarter are optional. */
export function parseBarLength(text: string, barBeats: number): number | null {
  const match = BAR_LENGTH.exec(text);
  if (!match) return null;
  return Number(match[1]) * barBeats + Number(match[2] ?? 0) + Number(match[3] ?? 0) / 4;
}

/** Null for a valid length. */
export function barLengthError(text: string, barBeats: number, shortest: number): string | null {
  const match = BAR_LENGTH.exec(text);
  if (!match) return 'write bar.beat.quarter, like 4.0.0.';
  const beats = Number(match[2] ?? 0);
  const quarters = Number(match[3] ?? 0);
  if (quarters > 3) return 'the quarter beat runs from 0 to 3.';
  if (beats + quarters / 4 >= barBeats) return `a bar holds ${barBeats} beats; count more as bars.`;
  const length = parseBarLength(text, barBeats) ?? 0;
  if (length < shortest) return `the clip is at least ${formatBarLength(shortest, barBeats)} long.`;
  return null;
}

/** Null unless it reads like `7/8`. */
export function parseMeter(text: string): { num: number; den: number } | null {
  const match = /^\s*(\d+)\s*\/\s*(\d+)\s*$/.exec(text);
  return match ? { num: Number(match[1]), den: Number(match[2]) } : null;
}

/** Null for a valid meter. */
export function meterError(text: string, rules: ProgramRules): string | null {
  const meter = parseMeter(text);
  if (!meter) return 'write numerator/denominator, like 7/8.';
  if (meter.num < rules.minMeterNumerator || meter.num > rules.maxMeterNumerator) {
    return `the numerator runs from ${rules.minMeterNumerator} to ${rules.maxMeterNumerator}.`;
  }
  if (!rules.meterDenominators.includes(meter.den)) {
    return `the denominator is one of ${rules.meterDenominators.join(', ')}.`;
  }
  return null;
}
