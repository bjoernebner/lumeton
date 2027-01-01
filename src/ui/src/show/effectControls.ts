import { moveItem } from '../lib/moveItem';
import type { ShareReading } from '../lib/readUnits';
import type {
  Catalog,
  ControlKind,
  Parameter,
  Effect,
  EffectNode,
  PaletteControlKind,
} from '../protocol/wireTypes';

/** `reading` is undefined for a parameter that is no percent. */
export interface ControlParameter extends Parameter {
  reading: ShareReading | undefined;
}

/** A color has its hue first, then its saturation. */
function readingOfKind(kind: ControlKind, index: number): ShareReading | undefined {
  if (kind === 'color') return index === 0 ? 'hue' : 'level';
  if (kind === 'level' || kind === 'hue' || kind === 'motion' || kind === 'temperature')
    return kind;
  return undefined;
}

/** One, or two for a color. Empty for any other node. */
export function controlParameters(node: EffectNode): ControlParameter[] {
  const control = node.control;
  if (!control) return [];
  return control.parameters.map((parameter, index) => ({
    ...parameter,
    reading: readingOfKind(control.kind, index),
  }));
}

/** For `useSaturationHues`. */
export function parameterHues(parameters: readonly ControlParameter[]) {
  return parameters.map(({ id, reading, default: value }) => ({
    key: id,
    hue: reading === 'hue' && 'percent' in value ? value.percent : undefined,
  }));
}

/** In the order of the rail. */
export function effectParameters(effect: Effect): ControlParameter[] {
  return effect.nodes.flatMap(controlParameters);
}

/** `one place`, `two places`. */
function placesNeeded(count: number): string {
  if (count === 1) return 'one place';
  return count === 2 ? 'two places' : `${count} places`;
}

function placesLeft(count: number): string {
  if (count === 0) return 'none is left';
  return count === 1 ? 'one is left' : `${count} are left`;
}

/** Null while the effect has room for the parameters of this kind. */
export function noPlaceFor(
  effect: Effect,
  kind: PaletteControlKind,
  maxParameters: number,
): string | null {
  const left = Math.max(0, maxParameters - effectParameters(effect).length);
  const needed = kind.parameters.length;
  if (needed <= left) return null;
  return `${kind.label} needs ${placesNeeded(needed)}, ${placesLeft(left)}.`;
}

export function controlKindOf(catalog: Catalog, node: EffectNode): PaletteControlKind | undefined {
  const kind = node.control?.kind;
  return catalog.control.kinds.find((item) => item.kind === kind);
}

/** In lowercase: `level`, `beat cycle`. */
export function controlKindWord(kind: PaletteControlKind | undefined): string {
  return (kind?.label ?? '').toLowerCase();
}

export function updateParameter(
  effect: Effect,
  parameterId: string,
  change: (parameter: Parameter) => Parameter,
): void {
  for (const node of effect.nodes) {
    const control = node.control;
    if (!control) continue;
    control.parameters = control.parameters.map((parameter) =>
      parameter.id === parameterId ? change(parameter) : parameter,
    );
  }
}

/** The order of the Controls in the effect is that of the rail; other nodes keep their place. */
export function moveControl(effect: Effect, nodeId: string, toIndex: number): void {
  const controls = effect.nodes.filter((node) => node.control);
  moveItem(
    controls,
    controls.findIndex((node) => node.id === nodeId),
    toIndex,
  );
  effect.nodes = effect.nodes.map((node) => (node.control ? (controls.shift() ?? node) : node));
}
