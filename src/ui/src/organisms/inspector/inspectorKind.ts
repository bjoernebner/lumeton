import { heldBy, findCapability } from '../../show/fixtureParts';
import type { FixtureType } from '../../protocol/wireTypes';
import type { InspectorSubject } from './inspectorSubject';

/** The first word in the bar of the Inspector (`audio`, `clip`, `effect`). */
export function inspectorKind(subject: InspectorSubject | null): string {
  switch (subject?.kind) {
    case 'effect': {
      const [only] = subject.nodeIds;
      if (subject.nodeIds.length > 1) return 'nodes';
      if (only === undefined) return 'effect';
      // A Control is not called a node.
      return subject.effect.nodes.some((node) => node.id === only && node.control)
        ? 'control'
        : 'node';
    }
    case 'fixtureType': {
      const { inside, fixtureType } = subject;
      if (!inside) return 'type';
      return inside.kind === 'capability'
        ? capabilityWord(fixtureType, inside.capabilityId)
        : 'part';
    }
    case 'capability':
      return capabilityWord(subject.fixtureType, subject.capability.capabilityId);
    case 'group':
      return 'group';
    case 'zone':
      return 'zone';
    case 'scene':
      return 'scene';
    case 'clip':
      return 'clip';
    case 'fixture':
      return 'fixture';
    case 'lamps':
      return subject.picks.some((picked) => picked.kind !== 'fixture') ? 'lamps' : 'fixtures';
    case 'audio':
      return 'audio';
    case 'stage':
      return 'stage';
    case undefined:
      return '';
  }
}

function capabilityWord(fixtureType: FixtureType, capabilityId: string): string {
  const found = findCapability(fixtureType, capabilityId);
  const kind = found && heldBy(found);
  return !kind || kind === 'fixture' ? 'capability' : kind;
}
