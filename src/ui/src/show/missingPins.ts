import type { Catalog, Effect, MissingPin } from '../protocol/wireTypes';
import { graphCard } from './effectGraph';
import { OUTPUT_ID } from './effectPins';

/** `cardId:pin`, the key of an input in the graph. */
export function missingPinKey(missing: MissingPin): string {
  return 'output' in missing.pin
    ? `${OUTPUT_ID}:${missing.pin.output.pin}`
    : `${missing.pin.node.nodeId}:${missing.pin.node.pin}`;
}

export function missingCardId(missing: MissingPin): string {
  return 'output' in missing.pin ? OUTPUT_ID : missing.pin.node.nodeId;
}

/** `Output has no wire: the effect gives no light`, or `<node>: <input> needs a wire`. */
export function missingText(effect: Effect, missing: MissingPin, catalog: Catalog): string {
  if ('output' in missing.pin) return 'Output has no wire: the effect gives no light';
  const { nodeId, pin } = missing.pin.node;
  const card = graphCard(effect, nodeId, catalog);
  const input = card?.inputs.find((item) => item.name === pin);
  return `${card?.label ?? card?.typeLabel ?? nodeId}: ${input?.label ?? pin} needs a wire`;
}
