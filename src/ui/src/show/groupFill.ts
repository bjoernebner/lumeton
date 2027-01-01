import type { Fixture, Group, Stage } from '../protocol/wireTypes';
import {
  capabilityInstanceKind,
  capabilityInstanceLabel,
  cellNumbers,
  fixtureLights,
  fixtureTypeOf,
} from './fixtureDisplay';
import { findPart, partIdsUnder, partsOfCapabilities } from './fixtureParts';
import { groupHeldBy } from './groupTypes';
import {
  allIn,
  belongsTo,
  normalizedPicks,
  pickedCapability,
  pickedFixture,
  pickedPart,
  pickTreeOf,
  type Picked,
} from './lampPick';

/** A capability instance as a member of a group. */
export interface GroupMember {
  /** The id of the instance. */
  readonly id: string;
  readonly fixture: Fixture;
  readonly capabilityId: string;
  /** Null for the type itself. */
  readonly partId: string | null;
  /** The number of the fixture, with the cell if there are several (`15.3`). */
  readonly number: string;
  readonly label: string;
}

/** The capabilities of the group's kind, in the order of the type. */
function fittingMembers(stage: Stage, group: Group, fixture: Fixture): GroupMember[] {
  const fixtureType = fixtureTypeOf(stage.fixtureTypes, fixture);
  if (!fixtureType) return [];
  const numbers = cellNumbers(fixtureType);
  const kind = groupHeldBy(group.content.type);
  const parts = partsOfCapabilities(fixtureType);
  const fitting = fixture.capabilityInstances
    .filter((instance) => capabilityInstanceKind(fixtureType, instance) === kind)
    .map((instance) => ({
      id: instance.id,
      fixture,
      capabilityId: instance.capabilityId,
      partId: parts.get(instance.capabilityId)?.id ?? null,
      // For a group it does not matter what kind of Dim it is.
      label: kind === 'dim' ? 'Dim' : capabilityInstanceLabel(fixtureType, instance),
    }));
  return fitting.map((member) => {
    const alone = fitting.filter((other) => other.label === member.label).length === 1;
    return {
      ...member,
      number:
        member.partId && !alone
          ? `${fixture.number}.${numbers.get(member.partId) ?? ''}`
          : String(fixture.number),
    };
  });
}

/** By instance id. */
export function fittingOnStage(stage: Stage, group: Group): Map<string, GroupMember> {
  return new Map(
    stage.fixtures
      .flatMap((fixture) => fittingMembers(stage, group, fixture))
      .map((member) => [member.id, member]),
  );
}

/**
 * What the picks bring into the group, each member once, in the order of the picks and within one in the
 * order of the type. A capability that acts on several lamps comes with the last of them.
 */
export function pickedMembers(stage: Stage, group: Group, picks: readonly Picked[]): GroupMember[] {
  const tree = pickTreeOf(stage);
  const waiting = new Map<string, { picks: Picked[]; members: GroupMember[] }>();
  return picks.flatMap((picked) => {
    const { fixtureId } = picked;
    const fixture = stage.fixtures.find((item) => item.id === fixtureId);
    if (!fixture) return [];
    const own = waiting.get(fixtureId) ?? {
      picks: [],
      members: fittingMembers(stage, group, fixture),
    };
    waiting.set(fixtureId, own);
    own.picks.push(picked);
    const isIn = belongsTo(tree, own.picks);
    const whole = isIn(pickedFixture(fixtureId));
    const comes = ({ id }: GroupMember) => {
      const capability = pickedCapability(fixtureId, id);
      return whole || isIn(capability) || allIn(tree.lampsIn(capability), isIn);
    };
    const coming = own.members.filter(comes);
    own.members = own.members.filter((member) => !coming.includes(member));
    return coming;
  });
}

/** `unfit` means the group can hold nothing of this light. */
export type LightFill = 'held' | 'missing' | 'unfit';

/**
 * By fixture id, one entry per light; a fixture without lights has one. A member stands for the lights of its
 * part and below. `held` comes from `heldOnStage`.
 */
export function fillOfStage(
  stage: Stage,
  group: Group | undefined,
  held: ReadonlySet<string>,
): Map<string, LightFill[]> {
  const fill = new Map<string, LightFill[]>();
  for (const fixture of stage.fixtures) {
    const fixtureType = fixtureTypeOf(stage.fixtureTypes, fixture);
    const lights = fixtureType ? fixtureLights(fixtureType) : [];
    const states: LightFill[] = Array.from({ length: Math.max(1, lights.length) }, () => 'unfit');
    fill.set(fixture.id, states);
    if (!fixtureType || !group) continue;
    for (const member of fittingMembers(stage, group, fixture)) {
      const holds = held.has(member.id);
      const part = member.partId ? findPart(fixtureType, member.partId) : null;
      const under = part ? partIdsUnder(part) : null;
      const reaches = lights.map(
        (light) => !under || (light.partId !== null && under.has(light.partId)),
      );
      const whole = !reaches.includes(true);
      states.forEach((state, index) => {
        if (!whole && !reaches[index]) return;
        if (holds) states[index] = 'held';
        else if (state === 'unfit') states[index] = 'missing';
      });
    }
  }
  return fill;
}

/**
 * The lamps the group holds, for the view in `monitor`. A fixture counts as whole if the group holds all of
 * its lamps.
 */
export function heldLamps(stage: Stage, group: Group, held: ReadonlySet<string>): Picked[] {
  const fill = fillOfStage(stage, group, held);
  const tree = pickTreeOf(stage);
  return stage.fixtures.flatMap((fixture): Picked[] => {
    const states = fill.get(fixture.id) ?? [];
    if (!states.includes('held')) return [];
    const fixtureType = fixtureTypeOf(stage.fixtureTypes, fixture);
    const lights = fixtureType ? fixtureLights(fixtureType) : [];
    const heldParts = lights.flatMap(({ partId }, index) =>
      states[index] === 'held' && partId !== null ? [pickedPart(fixture.id, partId)] : [],
    );
    const whole = pickedFixture(fixture.id);
    const isPart = tree.lampsIn(whole).length > 0 && heldParts.length > 0;
    return isPart ? normalizedPicks(tree, heldParts) : [whole];
  });
}
