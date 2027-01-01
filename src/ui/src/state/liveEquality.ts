/** Comparisons that let the store keep unchanged references. */
import type {
  ParameterSample,
  FixturePreview,
  FxChainView,
  LightPreview,
  LiveMixer,
} from '../protocol/wireTypes';

export function sameLiveMixer(a: LiveMixer, b: LiveMixer): boolean {
  return (
    a.master.masterDim === b.master.masterDim &&
    a.master.speed === b.master.speed &&
    a.master.hue === b.master.hue &&
    a.groups.length === b.groups.length &&
    a.groups.every((group, i) => {
      const other = b.groups[i];
      return (
        other !== undefined &&
        group.groupId === other.groupId &&
        group.blend === other.blend &&
        group.speed === other.speed &&
        group.scale === other.scale
      );
    })
  );
}

export function sameTexts(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((text, i) => text === b[i]);
}

export function samePreviews(a: readonly FixturePreview[], b: readonly FixturePreview[]): boolean {
  return a.length === b.length && a.every((left, i) => samePreview(left, b[i]));
}

function samePreview(a: FixturePreview | undefined, b: FixturePreview | undefined): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return (
    a.fixtureId === b.fixtureId &&
    a.pan === b.pan &&
    a.tilt === b.tilt &&
    a.lights.length === b.lights.length &&
    a.lights.every((light, i) => sameLight(light, b.lights[i]))
  );
}

function sameLight(a: LightPreview, b: LightPreview | undefined): boolean {
  return (
    b !== undefined &&
    a.color.r === b.color.r &&
    a.color.g === b.color.g &&
    a.color.b === b.color.b &&
    a.zoom === b.zoom &&
    a.gobo?.place === b.gobo?.place &&
    a.gobo?.capabilityId === b.gobo?.capabilityId &&
    a.frost === b.frost &&
    a.iris === b.iris &&
    a.prism === b.prism &&
    a.strobe === b.strobe
  );
}

function sameSample(a: ParameterSample, b: ParameterSample): boolean {
  return sameFields(a, b);
}

/** Reuses unchanged samples, and the whole array if nothing changed. */
export function keepLiveControls(
  previous: readonly ParameterSample[],
  next: readonly ParameterSample[],
): readonly ParameterSample[] {
  const kept = next.map((sample, i) => {
    const before = previous[i];
    return before && sameSample(before, sample) ? before : sample;
  });
  return kept.length === previous.length && kept.every((sample, i) => sample === previous[i])
    ? previous
    : kept;
}

/** Compares deeply. */
export function sameFxChain(a: FxChainView | null, b: FxChainView | null): boolean {
  return sameDeep(a, b);
}

function sameDeep(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const left = Object.entries(a);
  const right: Readonly<Record<string, unknown>> = { ...b };
  return (
    left.length === Object.keys(right).length &&
    left.every(([key, value]) => key in right && sameDeep(value, right[key]))
  );
}

/** Compares all fields, so new ones are covered too. */
function sameFields(a: object, b: object): boolean {
  const left = Object.entries(a);
  const right: Readonly<Record<string, unknown>> = { ...b };
  return (
    left.length === Object.keys(right).length &&
    left.every(([key, value]) => key in right && right[key] === value)
  );
}
