import { NEUTRAL_SCALE, NEUTRAL_SPEED } from '../lib/mixerKnobs';
import type { Group, GroupContent, GroupHolds, HoldsKind } from '../protocol/wireTypes';
import type { HeldBy } from './fixtureParts';

/**
 * Dim, Color and Motion play effects on capabilities of that kind. Scene and Generic hold all other
 * capabilities.
 */
export type GroupType = GroupContent['type'];

export interface SceneGroup extends Group {
  content: Extract<GroupContent, { type: 'scene' }>;
}

/** Only these have a Blend fader and the knobs `speed` and `scale`. */
export interface EffectGroup extends Group {
  content: Exclude<GroupContent, { type: 'scene' }>;
}

export function isSceneGroup(group: Group): group is SceneGroup {
  return group.content.type === 'scene';
}

export function isEffectGroup(group: Group): group is EffectGroup {
  return !isSceneGroup(group);
}

/** For `siblingNumbers`. */
export const byGroupType = (group: Group): string => group.content.type;

/** In menu order. */
export const GROUP_TYPES: readonly GroupType[] = ['dim', 'color', 'motion', 'generic', 'scene'];

const GROUP_TYPE_LABELS: Record<GroupType, string> = {
  dim: 'Dim',
  color: 'Color',
  motion: 'Motion',
  scene: 'Scene',
  generic: 'Generic',
};

export function groupHeldBy(type: GroupType): HeldBy {
  return type === 'scene' || type === 'generic' ? 'fixture' : type;
}

/** Generic and Scene groups pick single capabilities, so they need a grid. */
export function groupMayHoldZone(type: GroupType): boolean {
  return groupHeldBy(type) !== 'fixture';
}

/** An empty grid, or the zone `All` (`zoneId` null). */
export function newGroupHolds(kind: HoldsKind): GroupHolds {
  return kind === 'zone' ? { kind, zoneId: null } : { kind };
}

/** A new group with a neutral mixer strip. Motion starts with real degrees, Scene without scenes. */
export function newGroup(
  id: string,
  name: string,
  type: GroupType,
  holds: HoldsKind = 'grid',
): Group {
  return {
    id,
    name,
    color: 'cyan',
    muted: false,
    soloed: false,
    holds: newGroupHolds(holds),
    content: newGroupContent(type),
  };
}

function newGroupContent(type: GroupType): GroupContent {
  const mix = { blend: 1, speed: NEUTRAL_SPEED, scale: NEUTRAL_SCALE };
  switch (type) {
    case 'motion':
      return { type, motionMapping: 'realDegrees', mix };
    case 'scene':
      return { type, scenes: [] };
    case 'dim':
    case 'color':
    case 'generic':
      return { type, mix };
  }
}

export function groupTypeLabel(type: GroupType): string {
  return GROUP_TYPE_LABELS[type];
}
