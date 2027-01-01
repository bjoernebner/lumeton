import type { Effect, PalettePin, PinValue } from '../../protocol/wireTypes';
import type { GraphCard } from '../../show/effectGraph';
import { findPin, pinAssign, pinWire } from '../../show/effectPins';

export interface InputState {
  wired: boolean;
  value?: PinValue;
  /** The effect gives no light until this input has a value. */
  missing: boolean;
}

/** The default if nothing is set. */
export function inputValue(effect: Effect, card: GraphCard, pin: PalettePin): PinValue | undefined {
  const source = findPin(effect, card.id, pin.name);
  return source ? pinAssign(source) : pin.assign;
}

/** Keyed `cardId:pin`. `missing` comes from the engine (`missingPinKey`). */
export function graphInputStates(
  effect: Effect,
  cards: readonly GraphCard[],
  missing: ReadonlySet<string>,
): Map<string, InputState> {
  const states = new Map<string, InputState>();
  for (const card of cards) {
    for (const pin of card.inputs) {
      const key = `${card.id}:${pin.name}`;
      const value = inputValue(effect, card, pin);
      states.set(key, {
        wired: pinWire(findPin(effect, card.id, pin.name)) !== undefined,
        ...(value ? { value } : {}),
        missing: missing.has(key),
      });
    }
  }
  return states;
}
