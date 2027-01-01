import type {
  Effect,
  PalettePin,
  PinAddress,
  PinSource,
  PinValue,
  Wire,
} from '../protocol/wireTypes';

/** The node id of the Output card, only in the UI. */
export const OUTPUT_ID = 'output';

/** Undefined for a pin with a fixed value. */
export function pinWire(pin: PinSource | undefined): Wire | undefined {
  return pin && 'wire' in pin ? pin.wire : undefined;
}

export function pinAssign(pin: PinSource | undefined): PinValue | undefined {
  return pin && 'assign' in pin ? pin.assign : undefined;
}

export function findPin(effect: Effect, nodeId: string, key: string): PinSource | undefined {
  if (nodeId === OUTPUT_ID) return effect.output[key];
  return effect.nodes.find((node) => node.id === nodeId)?.pins?.[key];
}

/** For `useSaturationHues`. `fixed` gives the value of an input without a wire. */
export function pinHues(
  inputs: readonly PalettePin[],
  fixed: (pin: PalettePin) => PinValue | undefined,
) {
  return inputs.map((pin) => {
    const value = pin.hue ? fixed(pin) : undefined;
    return { key: pin.name, hue: value && 'percent' in value ? value.percent : undefined };
  });
}

export function pinAddress(nodeId: string, key: string): PinAddress {
  return nodeId === OUTPUT_ID ? { output: { pin: key } } : { node: { nodeId, pin: key } };
}

/** `undefined` removes the pin, so it goes back to its default. */
export function writePin(effect: Effect, nodeId: string, key: string, pin: PinSource | undefined) {
  if (nodeId === OUTPUT_ID) {
    const output = { ...effect.output };
    if (pin) output[key] = pin;
    else delete output[key];
    effect.output = output;
    return;
  }
  const node = effect.nodes.find((item) => item.id === nodeId);
  if (!node) return;
  const pins = { ...(node.pins ?? {}) };
  if (pin) pins[key] = pin;
  else delete pins[key];
  node.pins = pins;
}

export function allPins(effect: Effect): { nodeId: string; key: string; pin: PinSource }[] {
  const pins: { nodeId: string; key: string; pin: PinSource }[] = [];
  for (const node of effect.nodes) {
    for (const [key, pin] of Object.entries(node.pins ?? {})) {
      pins.push({ nodeId: node.id, key, pin });
    }
  }
  for (const [key, pin] of Object.entries(effect.output)) {
    if (pin) pins.push({ nodeId: OUTPUT_ID, key, pin });
  }
  return pins;
}
