import { kindWord } from './pins';
import type { Catalog, PalettePin, ValueKind } from '../../protocol/wireTypes';

/** A wire converts nothing, so the kinds must match. */
export function pinTakesWire(pin: PalettePin, kind: ValueKind): boolean {
  return pin.kind === kind;
}

/** `a step`, `milliseconds`. */
export function kindWithArticle(kind: ValueKind): string {
  return kind === 'milliseconds' ? kindWord(kind) : `a ${kindWord(kind)}`;
}

/** `A`, `A or B`, `A, B or C`. */
function orList(words: readonly string[]): string {
  if (words.length <= 1) return words.join('');
  return `${words.slice(0, -1).join(', ')} or ${words[words.length - 1]}`;
}

/** The Controls that give this kind, e.g. `a Color control` or `the step of a cycle control`. */
function controlsGiving(catalog: Catalog, kind: ValueKind): string[] {
  const ways: string[] = [];
  for (const control of catalog.control.kinds) {
    for (const result of control.results) {
      if (result.kind !== kind) continue;
      const way = control.results.every((other) => other.kind === kind)
        ? `a ${control.label} control`
        : `the ${result.label} of a cycle control`;
      if (!ways.includes(way)) ways.push(way);
    }
  }
  return ways;
}

/** What gives this kind: Controls, or else the results of the Place. */
function wayInto(catalog: Catalog, to: ValueKind): string | undefined {
  const ways = controlsGiving(catalog, to);
  if (ways.length > 0) return `Wire ${orList(ways)}.`;
  const ofPlace = new Set(
    catalog.place.forms.flatMap((form) =>
      form.results.filter((result) => result.kind === to).map((result) => result.label),
    ),
  );
  return ofPlace.size > 0 ? `Wire ${orList([...ofPlace])} of the Place.` : undefined;
}

/** Why a wire does not fit, and what would. */
export interface WireRefusal {
  reason: string;
  way?: string;
}

/** Undefined when it fits. `closesLoop`: the card of the input already feeds the wire. */
export function wireRefusal(
  catalog: Catalog,
  result: { label: string; kind: ValueKind },
  input: PalettePin,
  closesLoop: boolean,
): WireRefusal | undefined {
  if (!pinTakesWire(input, result.kind)) {
    const way = wayInto(catalog, input.kind);
    return {
      reason: `${result.label} gives ${kindWithArticle(result.kind)}. ${input.label} takes ${kindWithArticle(input.kind)}.`,
      ...(way ? { way } : {}),
    };
  }
  if (closesLoop) {
    return { reason: 'This wire would close a loop.', way: 'The card feeds the wire already.' };
  }
  return undefined;
}
