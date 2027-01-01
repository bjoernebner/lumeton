/** The positions of the Controls in the rail. */

import type { GraphCard } from '../../show/effectGraph';
import { moveItem } from '../../lib/moveItem';

/** A card with one row. Every further parameter or result adds one, as in `ControlCard`. */
const CONTROL_H = 54;
const CONTROL_ROW_H = 20;
const CONTROL_NAME_H = 18;
const CONTROL_GAP = 8;

function controlCardHeight(card: GraphCard): number {
  const names = card.control?.parameters.length ?? 1;
  const rows = Math.max(names, card.results.length, 1);
  return CONTROL_H + (names - 1) * CONTROL_NAME_H + (rows - 1) * CONTROL_ROW_H;
}

function stackedTops(controls: readonly GraphCard[]): Map<string, number> {
  const tops = new Map<string, number>();
  let top = 0;
  for (const card of controls) {
    tops.set(card.id, top);
    top += controlCardHeight(card) + CONTROL_GAP;
  }
  return tops;
}

/** The index for a Control dragged to height `y`. */
function placeAt(controls: readonly GraphCard[], y: number): number {
  let top = 0;
  for (const [index, card] of controls.entries()) {
    const height = controlCardHeight(card);
    if (y < top + height / 2) return index;
    top += height + CONTROL_GAP;
  }
  return Math.max(0, controls.length - 1);
}

export interface RailLayout {
  /** By card id. */
  tops: ReadonlyMap<string, number>;
  height: number;
  /** Null while nothing is dragged. */
  dropPlace: number | null;
}

/** While a Control is dragged by `deltaY`, the others make room for it. */
export function railLayout(
  controls: readonly GraphCard[],
  drag: { nodeId: string; deltaY: number } | null,
): RailLayout {
  const tops = stackedTops(controls);
  const height = controls.reduce((sum, card) => sum + controlCardHeight(card) + CONTROL_GAP, 0);
  const from = controls.findIndex((card) => card.id === drag?.nodeId);
  const dragged = controls[from];
  const restingTop = dragged && tops.get(dragged.id);
  if (!drag || !dragged || restingTop === undefined) return { tops, height, dropPlace: null };
  const top = Math.max(0, restingTop + drag.deltaY);
  const dropPlace = placeAt(controls, top + controlCardHeight(dragged) / 2);
  const preview = [...controls];
  moveItem(preview, from, dropPlace);
  return { tops: stackedTops(preview).set(dragged.id, top), height, dropPlace };
}
