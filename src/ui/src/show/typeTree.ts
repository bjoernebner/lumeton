import type { Capability, FixturePart, FixtureType } from '../protocol/wireTypes';
import {
  capabilitiesIn,
  channelsOf,
  chBytes,
  chOf,
  findCapability,
  findPart,
  type PartTree,
} from './fixtureParts';

export type TypeNode =
  | { readonly kind: 'part'; readonly partId: string }
  | { readonly kind: 'capability'; readonly capabilityId: string };

/** Unique within the type. */
export function typeNodeId(node: TypeNode): string {
  return node.kind === 'part' ? node.partId : node.capabilityId;
}

export type FoundNode =
  | { readonly kind: 'part'; readonly part: FixturePart }
  | { readonly kind: 'capability'; readonly capability: Capability };

/** Null for an unknown id. */
export function findTypeNode(fixtureType: FixtureType, node: TypeNode): FoundNode | null {
  if (node.kind === 'part') {
    const part = findPart(fixtureType, node.partId);
    return part ? { kind: 'part', part } : null;
  }
  const capability = findCapability(fixtureType, node.capabilityId);
  return capability ? { kind: 'capability', capability } : null;
}

/** `level` is the depth. */
export interface TypeTreeRow {
  readonly node: TypeNode;
  readonly found: FoundNode;
  readonly level: number;
  /** `11`, `36+37` or `1-4`. */
  readonly channels: string;
  /** Null without anything below it. */
  readonly open: boolean | null;
  /** Null for the type itself. */
  readonly partId: string | null;
}

/** Null for the type itself. */
export function partIdOfNode(fixtureType: FixtureType, node: TypeNode): string | null {
  return node.kind === 'part'
    ? node.partId
    : (findCapability(fixtureType, node.capabilityId)?.partId ?? null);
}

/** Three or more neighbours become a range: `1-8, 11, 12`. */
export function numberSpan(numbers: readonly number[]): string {
  const sorted = [...numbers].sort((a, b) => a - b);
  const runs: number[][] = [];
  for (const number of sorted) {
    const run = runs.at(-1);
    if (run && run.at(-1) === number - 1) run.push(number);
    else runs.push([number]);
  }
  return runs
    .flatMap((run) => (run.length > 2 ? [`${run[0]}-${run.at(-1)}`] : run.map(String)))
    .join(', ');
}

/** One address by its bytes (`36+37`), several as in `numberSpan`. Empty for a Virtual Dimmer. */
export function capabilityChannels(capability: Capability): string {
  const ch = chOf(capability);
  return ch ? chBytes(ch).join('+') : numberSpan(channelsOf(capability));
}

function capabilityRow(capability: Capability, level: number): TypeTreeRow {
  return {
    node: { kind: 'capability', capabilityId: capability.id },
    found: { kind: 'capability', capability },
    level,
    channels: capabilityChannels(capability),
    open: null,
    partId: capability.partId ?? null,
  };
}

/** The capabilities of the type itself, then its parts. The type has no row of its own. */
export function typeRowsByPart(
  fixtureType: FixtureType,
  isOpen: (node: TypeNode) => boolean,
): TypeTreeRow[] {
  const hasRows = (part: FixturePart) =>
    part.parts.length > 0 || capabilitiesIn(fixtureType, part).length > 0;
  const inside = (tree: PartTree, level: number): TypeTreeRow[] => [
    ...capabilitiesIn(fixtureType, tree).map((item) => capabilityRow(item, level)),
    ...tree.parts.flatMap((part) => partRows(part, level)),
  ];
  const partRows = (part: FixturePart, level: number): TypeTreeRow[] => {
    const node: TypeNode = { kind: 'part', partId: part.id };
    const open = isOpen(node);
    const row: TypeTreeRow = {
      node,
      found: { kind: 'part', part },
      level,
      channels: '',
      open: hasRows(part) ? open : null,
      partId: part.id,
    };
    return row.open ? [row, ...inside(part, level + 1)] : [row];
  };
  return inside(fixtureType, 0);
}

/** Parts with a capability in them start open. */
export function holdsCapabilities(fixtureType: FixtureType, part: FixturePart): boolean {
  return (
    capabilitiesIn(fixtureType, part).length > 0 ||
    part.parts.some((child) => holdsCapabilities(fixtureType, child))
  );
}
