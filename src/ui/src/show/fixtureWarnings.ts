import type { FixtureType, FixtureTypeWarning, TypeProblem } from '../protocol/wireTypes';
import { capabilityText, findCapability, pieceText, settingsOf } from './fixtureParts';

function warningsOfType(
  warnings: readonly FixtureTypeWarning[],
  fixtureTypeId: string,
): TypeProblem[] {
  return warnings
    .filter((item) => item.fixtureTypeId === fixtureTypeId)
    .map((item) => item.problem);
}

/** Null for a warning about the type. */
export function warnedCapabilityId(problem: TypeProblem): string | null {
  return 'capabilityId' in problem ? problem.capabilityId : null;
}

/** The channel field that shows the warning. Null for a warning about anything else. */
export function warnedChannel(problem: TypeProblem): number | null {
  switch (problem.kind) {
    case 'channelShared':
    case 'channelTwice':
    case 'channelBeyondType':
      return problem.channel;
    default:
      return null;
  }
}

function warningText(fixtureType: FixtureType, problem: TypeProblem): string {
  const found = (id: string) => findCapability(fixtureType, id);
  const name = (id: string) => {
    const capability = found(id);
    return capability ? capabilityText(fixtureType, capability) : 'A capability';
  };
  const piece = (id: string, channel: number) => {
    const capability = found(id);
    return capability ? pieceText(fixtureType, capability, channel) : 'A capability';
  };
  switch (problem.kind) {
    case 'channelShared':
      return `${piece(problem.capabilityId, problem.channel)} and ${piece(problem.otherId, problem.channel)} both use channel ${problem.channel}. Neither plays until one of them moves.`;
    case 'channelTwice':
      return `${name(problem.capabilityId)} uses channel ${problem.channel} twice. It does not play until that is fixed.`;
    case 'channelBeyondType':
      return `${piece(problem.capabilityId, problem.channel)} uses channel ${problem.channel}, which the type does not have. It does not play until the type has it.`;
    case 'settingsOverlap':
      return `Two settings of ${name(problem.capabilityId)} share ${problem.dmxFrom} to ${problem.dmxTo}. It does not play until they lie apart.`;
    case 'settingBackward': {
      const capability = found(problem.capabilityId);
      const setting = capability ? settingsOf(capability)[problem.index] : undefined;
      return `${setting?.name ?? 'A setting'} of ${name(problem.capabilityId)} starts above its end. It does not play until that is turned around.`;
    }
    case 'onOffWithoutBoth':
      return `${name(problem.capabilityId)} needs a dark setting and one that is not. It does not play until it has both.`;
    case 'virtualDimmerWithoutColor':
      return `${name(problem.capabilityId)} needs a Color Mixer of its own in its part, or a Color Wheel with a dark setting. It does not play until there is one.`;
    case 'wheelWithoutColors':
      return `${name(problem.capabilityId)} has no setting with a color, so it plays none.`;
    case 'colorWithoutDim':
      return `Nothing dims ${name(problem.capabilityId)}: its light never goes out, not even in a blackout.`;
  }
}

export function capabilityWarning(
  fixtureType: FixtureType,
  warnings: readonly FixtureTypeWarning[],
  capabilityId: string,
): string | null {
  return warningLines(
    fixtureType,
    warnings,
    (problem) => warnedCapabilityId(problem) === capabilityId,
  );
}

/** One per line, only those that pass `which`. Null without any. */
export function warningLines(
  fixtureType: FixtureType,
  warnings: readonly FixtureTypeWarning[],
  which: (problem: TypeProblem) => boolean = () => true,
): string | null {
  const lines = warningsOfType(warnings, fixtureType.id)
    .filter(which)
    .map((problem) => warningText(fixtureType, problem));
  return lines.length > 0 ? lines.join('\n') : null;
}
