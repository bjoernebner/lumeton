import type { Fixture, FixtureType, Stage } from '../protocol/wireTypes';
import { countOf } from '../lib/labels';
import {
  capabilitiesOfPart,
  fixtureLights,
  fixtureTypeOf,
  showsCapabilities,
  type ListedInstances,
} from './fixtureDisplay';
import { findCapability, findPart, partIdsUnder, pathToPart } from './fixtureParts';

/**
 * Something picked on the stage or in the fixture list: a whole fixture, a part of it, or one capability. A
 * list of them is in the order of the clicks.
 */
export type Picked =
  | { readonly kind: 'fixture'; readonly fixtureId: string }
  | { readonly kind: 'part'; readonly fixtureId: string; readonly partId: string }
  | { readonly kind: 'capability'; readonly fixtureId: string; readonly instanceId: string };

export const pickedFixture = (fixtureId: string): Picked => ({ kind: 'fixture', fixtureId });
export const pickedPart = (fixtureId: string, partId: string): Picked => ({
  kind: 'part',
  fixtureId,
  partId,
});
export const pickedCapability = (fixtureId: string, instanceId: string): Picked => ({
  kind: 'capability',
  fixtureId,
  instanceId,
});

/** Equal for the same thing. Also the key of its row in the fixture list. */
export function pickKey(picked: Picked): string {
  switch (picked.kind) {
    case 'fixture':
      return picked.fixtureId;
    case 'part':
      return `${picked.fixtureId}/${picked.partId}`;
    case 'capability':
      return `${picked.fixtureId}/${picked.instanceId}`;
  }
}

/** In tree order. Empty for a type with fewer than two lamps, because its lamp is the fixture. */
function lampIdsOfType(fixtureType: FixtureType): string[] {
  const ids = [
    ...new Set(fixtureLights(fixtureType).flatMap((light) => (light.partId ? [light.partId] : []))),
  ];
  return ids.length >= 2 ? ids : [];
}

/** What lies in what on a stage. */
export interface PickTree {
  /** From the fixture down to the thing itself. Empty if the stage does not have it. */
  pathTo(picked: Picked): readonly Picked[];
  /** The listed capabilities directly in it, then the parts that hold any. */
  contentOf(picked: Picked): readonly Picked[];
  /** The lamps in it that can be picked one by one; for a capability those it acts on. */
  lampsIn(picked: Picked): readonly Picked[];
}

/** `listed` as in `capabilitiesOfPart`. */
export function pickTreeOf(stage: Stage, listed: ListedInstances = null): PickTree {
  const fixtures = new Map(stage.fixtures.map((fixture) => [fixture.id, fixture]));
  const lampIds = new Map<FixtureType, readonly string[]>();
  const typed = (fixtureId: string): { fixture: Fixture; fixtureType: FixtureType } | null => {
    const fixture = fixtures.get(fixtureId);
    const fixtureType = fixture && fixtureTypeOf(stage.fixtureTypes, fixture);
    return fixture && fixtureType ? { fixture, fixtureType } : null;
  };
  /** Null for what lies directly in the fixture, undefined if it does not exist. */
  const partIdOf = (picked: Picked): string | null | undefined => {
    if (picked.kind === 'fixture') return null;
    if (picked.kind === 'part') return picked.partId;
    const found = typed(picked.fixtureId);
    const instance = found?.fixture.capabilityInstances.find(
      (item) => item.id === picked.instanceId,
    );
    const capability =
      found && instance && findCapability(found.fixtureType, instance.capabilityId);
    return capability ? (capability.partId ?? null) : undefined;
  };
  return {
    pathTo(picked) {
      const { fixtureId } = picked;
      if (!fixtures.has(fixtureId)) return [];
      const whole = pickedFixture(fixtureId);
      if (picked.kind === 'fixture') return [whole];
      const partId = partIdOf(picked);
      const fixtureType = typed(fixtureId)?.fixtureType;
      if (partId === undefined || !fixtureType) return [];
      const parts = partId === null ? [] : pathToPart(fixtureType, partId);
      if (!parts) return [];
      return [
        whole,
        ...parts.map((part) => pickedPart(fixtureId, part.id)),
        ...(picked.kind === 'capability' ? [picked] : []),
      ];
    },
    contentOf(picked) {
      const { fixtureId } = picked;
      const found = typed(fixtureId);
      if (!found || picked.kind === 'capability') return [];
      const tree =
        picked.kind === 'fixture' ? found.fixtureType : findPart(found.fixtureType, picked.partId);
      if (!tree) return [];
      return [
        ...capabilitiesOfPart(found, tree, listed).map(({ instance }) =>
          pickedCapability(fixtureId, instance.id),
        ),
        ...tree.parts
          .filter((part) => showsCapabilities(found, part, listed))
          .map((part) => pickedPart(fixtureId, part.id)),
      ];
    },
    lampsIn(picked) {
      const { fixtureId } = picked;
      const fixtureType = typed(fixtureId)?.fixtureType;
      const partId = partIdOf(picked);
      if (!fixtureType || partId === undefined) return [];
      const all = lampIds.get(fixtureType) ?? lampIdsOfType(fixtureType);
      lampIds.set(fixtureType, all);
      const part = partId === null ? null : findPart(fixtureType, partId);
      const under = part && partIdsUnder(part);
      return all
        .filter((id) => !under || under.has(id))
        .map((lampId) => pickedPart(fixtureId, lampId));
    },
  };
}

/** False for none. */
export const allIn = (picks: readonly Picked[], isIn: (picked: Picked) => boolean): boolean =>
  picks.length > 0 && picks.every(isIn);

/**
 * Whether something belongs to the picks: it is picked itself or lies in something picked. A fixture also
 * belongs to them if all of its lamps do.
 */
export function belongsTo(tree: PickTree, picks: readonly Picked[]): (picked: Picked) => boolean {
  const keys = new Set(picks.map(pickKey));
  const isIn = (picked: Picked) => tree.pathTo(picked).some((step) => keys.has(pickKey(step)));
  return (picked) =>
    isIn(picked) || (picked.kind === 'fixture' && allIn(tree.lampsIn(picked), isIn));
}

/** New ones come last. What lies in a new one goes, because that holds it now. */
export function addedPicks(
  tree: PickTree,
  before: readonly Picked[],
  reached: readonly Picked[],
): Picked[] {
  const wasIn = belongsTo(tree, before);
  const added = reached.filter((picked) => !wasIn(picked));
  const isInAdded = belongsTo(tree, added);
  return [...before.filter((picked) => !isInAdded(picked)), ...added];
}

/** What held one of them leaves the rest of its content. */
function picksWithout(
  tree: PickTree,
  before: readonly Picked[],
  gone: readonly Picked[],
): Picked[] {
  const keys = new Set(gone.map(pickKey));
  const above = new Set(gone.flatMap((picked) => tree.pathTo(picked).map(pickKey)));
  // A capability beside a part acts on that part too, so it goes with it.
  const keepsCapabilities = gone.every((picked) => picked.kind === 'capability');
  const left = (picked: Picked): Picked[] => {
    if (tree.pathTo(picked).some((step) => keys.has(pickKey(step)))) return [];
    if (!above.has(pickKey(picked))) return [picked];
    return tree
      .contentOf(picked)
      .filter((item) => item.kind === 'part' || keepsCapabilities)
      .flatMap(left);
  };
  return before.flatMap(left);
}

/** For Ctrl with a click or a frame: adds them, or takes them out if all of them are picked already. */
export function toggledPicks(
  tree: PickTree,
  before: readonly Picked[],
  reached: readonly Picked[],
): Picked[] {
  return reached.every(belongsTo(tree, before))
    ? picksWithout(tree, before, reached)
    : addedPicks(tree, before, reached);
}

/**
 * Each thing once, without what the stage does not have. All lamps of a fixture become the fixture, so the
 * order of the clicks on them is lost.
 */
export function normalizedPicks(tree: PickTree, picks: readonly Picked[]): Picked[] {
  const isIn = belongsTo(tree, picks);
  const outermost = new Map<string, Picked>();
  for (const picked of picks) {
    const top = tree.pathTo(picked).find(isIn);
    if (top) outermost.set(pickKey(top), top);
  }
  return [...outermost.values()];
}

export const wholeFixtureIdsIn = (picks: readonly Picked[]): string[] =>
  picks.flatMap((picked) => (picked.kind === 'fixture' ? [picked.fixtureId] : []));

export const pickedWhole = (picks: readonly Picked[], fixtureId: string): boolean =>
  picks.some((picked) => picked.kind === 'fixture' && picked.fixtureId === fixtureId);

export const pickedPartIds = (picks: readonly Picked[], fixtureId: string): string[] =>
  picks.flatMap((picked) =>
    picked.kind === 'part' && picked.fixtureId === fixtureId ? [picked.partId] : [],
  );

/** `2 fixtures, 8 lamps`. A part counts as its lamps. */
export function pickedText(tree: PickTree, picks: readonly Picked[]): string {
  const count = { fixture: 0, lamp: 0, part: 0, capability: 0 };
  for (const picked of normalizedPicks(tree, picks)) {
    const lamps = picked.kind === 'part' ? tree.lampsIn(picked).length : 0;
    if (lamps > 0) count.lamp += lamps;
    else count[picked.kind] += 1;
  }
  return [
    count.fixture > 0 ? countOf(count.fixture, 'fixture') : null,
    count.lamp > 0 ? countOf(count.lamp, 'lamp') : null,
    count.part > 0 ? countOf(count.part, 'part') : null,
    count.capability > 0 ? countOf(count.capability, 'capability', 'capabilities') : null,
  ]
    .filter((text) => text !== null)
    .join(', ');
}
