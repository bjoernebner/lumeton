import type {
  Effect,
  EffectNode,
  EffectType,
  Group,
  PalettePlace,
  Program,
  Stage,
} from '../protocol/wireTypes';

export function uuid(): string {
  return crypto.randomUUID();
}

/** With an empty track per group and a start marker at 120 bpm in 4/4. */
export function blankProgram(id: string, groups: readonly Group[]): Program {
  return {
    id,
    name: 'Program',
    markers: [{ id: uuid(), beat: 0, bpm: 120, meter: { numerator: 4, denominator: 4 } }],
    tracks: groups.map((group) => ({
      id: uuid(),
      groupId: group.id,
      arrangementClips: [],
      performClips: [],
    })),
    audioPath: null,
    audioOffsetMs: 0,
    cueNames: [],
  };
}

/** No zones drawn and no groups set up. */
export const NO_SHOW_SETUP: Stage['showSetup'] = {
  zoneBoxes: [],
  groupAssignments: [],
  groupsLeftOut: [],
};

/** 6 × 4 × 4 m with one universe and no fixtures. */
export function blankStage(id: string): Stage {
  return {
    id,
    name: 'Stage',
    width: 6,
    depth: 4,
    height: 4,
    universes: [1],
    fixtureTypes: [],
    fixtures: [],
    showSetup: NO_SHOW_SETUP,
  };
}

/** The first form of the catalog, a point. */
function blankPlace(place: PalettePlace): EffectNode | undefined {
  const first = place.forms[0];
  if (!first) return undefined;
  return {
    id: uuid(),
    type: place.type,
    place: { form: first.form },
  };
}

/** The Output has no wire, so the effect gives no light. */
export function blankEffect(
  id: string,
  name: string,
  type: EffectType,
  place: PalettePlace,
): Effect {
  const node = blankPlace(place);
  return {
    id,
    name,
    type,
    nodes: node ? [node] : [],
    output: {},
  };
}
