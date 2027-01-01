import type {
  Capability,
  CapabilityInstance,
  Fixture,
  FixturePart,
  FixtureType,
  Group,
  GroupsOnStage,
  Stage,
} from '../protocol/wireTypes';
import {
  heldBy,
  capabilitiesIn,
  capabilityText,
  findCapability,
  mixedInPart,
  mixedOf,
  partsOfCapabilities,
  type HeldBy,
  type PartTree,
} from './fixtureParts';
import { heldOnStage } from './showLookup';

export type FixtureDisplayKind = 'color' | 'dimmer' | 'motion' | 'fixture' | 'untyped';

/** Null for a fixture without a type. */
export function fixtureTypeOf(
  fixtureTypes: readonly FixtureType[],
  fixture: Fixture,
): FixtureType | null {
  return fixtureTypes.find((item) => item.id === fixture.fixtureTypeId) ?? null;
}

export function capabilityInstanceKind(
  fixtureType: FixtureType,
  instance: CapabilityInstance,
): HeldBy | null {
  const capability = findCapability(fixtureType, instance.capabilityId);
  return capability && heldBy(capability);
}

/** `Dim`, `Gobo 2` or `Reset`. */
export function capabilityInstanceLabel(
  fixtureType: FixtureType,
  instance: CapabilityInstance,
): string {
  const capability = findCapability(fixtureType, instance.capabilityId);
  return capability ? capabilityText(fixtureType, capability) : 'Capability';
}

/** The first that applies: no type, Motion, Color, Dim, other capabilities. */
export function fixtureDisplayKind(
  fixture: Fixture,
  fixtureType: FixtureType | null,
): FixtureDisplayKind {
  if (!fixtureType || fixture.capabilityInstances.length === 0) return 'untyped';
  const kinds = new Set(
    fixture.capabilityInstances.map((instance) => capabilityInstanceKind(fixtureType, instance)),
  );
  if (kinds.has('motion')) return 'motion';
  if (kinds.has('color')) return 'color';
  if (kinds.has('dim')) return 'dimmer';
  return 'fixture';
}

export interface FixtureLight {
  /** Null for the type itself. */
  readonly partId: string | null;
}

/**
 * The lamps in the order of the live preview: each lowest part with a Dim or a Color. Those further up only
 * act on them.
 */
export function fixtureLights(fixtureType: FixtureType): FixtureLight[] {
  const mixed = mixedOf(fixtureType);
  const lights: FixtureLight[] = [];
  const visit = (partId: string | null, parts: readonly FixturePart[]) => {
    const lit = mixedInPart(mixed, partId).some((item) => heldBy(item) !== 'motion');
    const before = lights.length;
    for (const part of parts) visit(part.id, part.parts);
    if (lit && lights.length === before) {
      lights.push({ partId });
    }
  };
  visit(null, fixtureType.parts);
  return lights;
}

/** As in a bar or a matrix. */
export function hasSeveralCells(fixtureType: FixtureType): boolean {
  return new Set(fixtureLights(fixtureType).map((light) => light.partId)).size > 1;
}

/**
 * The number of each part after that of the fixture (`101.3`). Lamps come first, then other parts with a
 * capability; empty parts have none.
 */
export function cellNumbers(fixtureType: FixtureType): Map<string, number> {
  const numbers = new Map<string, number>();
  for (const light of fixtureLights(fixtureType)) {
    if (light.partId !== null) numbers.set(light.partId, numbers.size + 1);
  }
  const carrying = new Set(fixtureType.capabilities.map((item) => item.partId));
  const visit = (tree: PartTree) => {
    for (const part of tree.parts) {
      if (carrying.has(part.id) && !numbers.has(part.id)) numbers.set(part.id, numbers.size + 1);
      visit(part);
    }
  };
  visit(fixtureType);
  return numbers;
}

/** In their grid or their zone. */
export function groupsHolding(
  groups: readonly Group[],
  groupsOnStages: readonly GroupsOnStage[],
  stage: Stage,
  capability: CapabilityInstance,
): Group[] {
  return groups.filter((group) =>
    heldOnStage(groupsOnStages, stage, group).includes(capability.id),
  );
}

export function findCapabilityInstance(
  fixtures: readonly Fixture[],
  instanceId: string,
): { fixture: Fixture; capability: CapabilityInstance } | null {
  for (const fixture of fixtures) {
    const capability = fixture.capabilityInstances.find((item) => item.id === instanceId);
    if (capability) return { fixture, capability };
  }
  return null;
}

export interface CapabilityOfFixture {
  readonly instance: CapabilityInstance;
  readonly capability: Capability;
}

/** The instances a list shows; null for all. */
export type ListedInstances = ReadonlySet<string> | null;

/** In the order of the type. Without those of nested parts. */
export function capabilitiesOfPart(
  { fixture, fixtureType }: { fixture: Fixture; fixtureType: FixtureType },
  part: PartTree,
  listed: ListedInstances,
): CapabilityOfFixture[] {
  return capabilitiesIn(fixtureType, part).flatMap((capability) =>
    fixture.capabilityInstances
      .filter(
        (instance) =>
          instance.capabilityId === capability.id && (!listed || listed.has(instance.id)),
      )
      .map((instance) => ({ instance, capability })),
  );
}

/** In the part itself or below it. */
export function showsCapabilities(
  typed: { fixture: Fixture; fixtureType: FixtureType },
  part: PartTree,
  listed: ListedInstances,
): boolean {
  return (
    capabilitiesOfPart(typed, part, listed).length > 0 ||
    part.parts.some((child) => showsCapabilities(typed, child, listed))
  );
}

/** The number of the fixture, with the cell if several parts have such a capability (`15.3`). */
export function capabilityNumber({
  fixture,
  fixtureType,
  capability,
}: {
  fixture: Fixture;
  fixtureType: FixtureType;
  capability: CapabilityInstance;
}): string {
  const label = capabilityInstanceLabel(fixtureType, capability);
  const part = partsOfCapabilities(fixtureType).get(capability.capabilityId);
  const alone =
    fixture.capabilityInstances.filter(
      (item) => capabilityInstanceLabel(fixtureType, item) === label,
    ).length === 1;
  return part && !alone
    ? `${fixture.number}.${cellNumbers(fixtureType).get(part.id) ?? ''}`
    : String(fixture.number);
}

export type FixtureTypeName = { id: string; name: string };

function fixtureTypeName(fixture: Fixture, types: readonly FixtureTypeName[]): string {
  const name = types.find((item) => item.id === fixture.fixtureTypeId)?.name.trim();
  return name || 'Fixture';
}

/** `3 RGBW PAR` */
export function fixtureLabel(fixture: Fixture, types: readonly FixtureTypeName[]): string {
  return `${fixture.number} ${fixtureTypeName(fixture, types)}`;
}

export type StageFixtures = {
  readonly fixtures: readonly Fixture[];
  readonly fixtureTypes: readonly FixtureType[];
};

/** An unknown id is returned as it is. */
export function fixtureLabelById(stageFixtures: StageFixtures, fixtureId: string): string {
  const fixture = stageFixtures.fixtures.find((item) => item.id === fixtureId);
  return fixture ? fixtureLabel(fixture, stageFixtures.fixtureTypes) : fixtureId;
}
