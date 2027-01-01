import type { PinEnd } from '../../show/effectGraph';
import type { PinDirection } from './nodeEditorGeometry';

/** `cardId:in:pin` or `cardId:out:pin`, for `data-pin-key` on a socket and `data-pin-row` on a row. */
export function pinKey({ nodeId, pin }: PinEnd, direction: PinDirection): string {
  return `${nodeId}:${direction}:${pin}`;
}

export function pinOfKey(key: string | undefined): (PinEnd & { direction: PinDirection }) | null {
  const [nodeId, direction, pin] = key?.split(':') ?? [];
  if (!nodeId || !pin || (direction !== 'in' && direction !== 'out')) return null;
  return { nodeId, pin, direction };
}
