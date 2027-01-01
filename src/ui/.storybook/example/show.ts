import type {
  ArrangedClip,
  Axis,
  Clip,
  ClipParameter,
  Effect,
  FixturePatch,
  Group,
  PerformClip,
  Show,
  ShowMessage,
  Program,
  Track,
} from '../../src/protocol/wireTypes';
import { effectForm } from '../../src/show/effectGraph';
import { COLOR, COLOR_GRADIENT, FAN, LEVEL, PULSE } from './effects';
import { CLUB_STAGE, GROUPS_ON_STAGES, PUB_STAGE } from './stage';

const NOT_SWITCHED = { muted: false, soloed: false };
const MIX = { blend: 1, speed: 1, scale: 1 };

export const FRONT_DIM: Group = {
  id: 'front-dim',
  name: 'Front Dim',
  color: 'amber',
  ...NOT_SWITCHED,
  holds: { kind: 'grid' },
  content: { type: 'dim', mix: MIX },
};
export const BACK_DIM: Group = {
  id: 'back-dim',
  name: 'Back Dim',
  color: 'orange',
  ...NOT_SWITCHED,
  holds: { kind: 'zone', zoneId: 'back' },
  content: { type: 'dim', mix: MIX },
};
export const BACK_COLOR: Group = {
  id: 'back-color',
  name: 'Back Color',
  color: 'red',
  ...NOT_SWITCHED,
  holds: { kind: 'grid' },
  content: { type: 'color', mix: MIX },
};
export const HEADS_MOTION: Group = {
  id: 'heads-motion',
  name: 'Heads Motion',
  color: 'teal',
  ...NOT_SWITCHED,
  holds: { kind: 'grid' },
  content: { type: 'motion', motionMapping: 'realDegrees', mix: MIX },
};
export const HEADS_LOOK: Group = {
  id: 'heads-look',
  name: 'Heads Look',
  color: 'indigo',
  ...NOT_SWITCHED,
  holds: { kind: 'grid' },
  content: {
    type: 'scene',
    scenes: [
      { id: 'scene-dots', name: 'Dots' },
      { id: 'scene-open', name: 'Open' },
    ],
  },
};

function effectClip(
  id: string,
  name: string,
  length: number,
  effect: Effect,
  parameters: Record<string, ClipParameter>,
  axis: Axis = 'column',
): Clip {
  return {
    id,
    name,
    length,
    offset: 0,
    fadeIn: 0,
    fadeOut: 0,
    blendMode: 'override',
    content: {
      effect: {
        effectId: effect.id,
        // A point reads no axis.
        mode:
          effectForm(effect) === 'line'
            ? { form: 'line', x: { axis, direction: 'forward' } }
            : { form: 'point' },
        blend: { value: 1 },
        parameters,
      },
    },
  };
}

function sceneClip(id: string, name: string, length: number, sceneId: string): Clip {
  return {
    id,
    name,
    length,
    offset: 0,
    fadeIn: 0,
    fadeOut: 0,
    blendMode: 'override',
    content: { scene: { sceneId: { value: sceneId } } },
  };
}

const quarter: ClipParameter = { kind: 'noteValue', value: { numerator: 1, denominator: 4 } };
const wholeNote: ClipParameter = { kind: 'noteValue', value: { numerator: 1, denominator: 1 } };
const percent = (value: number): ClipParameter => ({ kind: 'percent', value });

const FRONT_GLOW: Clip = {
  ...effectClip('front-glow', 'Front Glow', 16, LEVEL, { 'level-level': percent(0.3) }),
  fadeIn: 8,
};

/** A clip with a curve: the pulse grows deeper until the drop. */
const PUMP: Clip = effectClip('pump', 'Pump 1/4', 32, PULSE, {
  'pulse-rate': quarter,
  'pulse-size': {
    kind: 'percent',
    curve: {
      keys: [
        { beat: 0, value: 0.2, outSegment: 'curve' },
        { beat: 16, value: 0.6, outSegment: 'linear' },
        { beat: 28, value: 1, outSegment: 'linear' },
      ],
    },
  },
  'pulse-spread': percent(0),
});

/** On a zone, which has no columns, a line runs along the stage. */
const SLOW_BREATH = effectClip(
  'slow-breath',
  'Slow Breath',
  32,
  PULSE,
  {
    'pulse-rate': wholeNote,
    'pulse-size': percent(0.85),
    'pulse-spread': percent(0.5),
  },
  'width',
);

const CYAN_TO_MAGENTA = effectClip('cyan-to-magenta', 'Cyan to Magenta', 32, COLOR_GRADIENT, {});

const DEEP_BLUE = effectClip('deep-blue', 'Deep Blue', 16, COLOR, {
  'color-hue': percent(0.64),
  'color-saturation': percent(1),
});

const FAN_DOWN = effectClip('fan-down', 'Fan Down', 48, FAN, {
  'fan-spread': percent(0.25),
  'fan-pan': percent(0.5),
  'fan-tilt': percent(0.4),
});

const at = (start: number, clip: Clip): ArrangedClip => ({ start, clip });

/** A new id, because a clip never stands in both the arrangement and a perform row. */
const pad = (clip: Clip, play: PerformClip['play'] = 'loop'): PerformClip => ({
  play,
  clip: { ...clip, id: `${clip.id}-pad` },
});

function track(
  group: Group,
  arrangementClips: ArrangedClip[],
  performClips: (PerformClip | null)[],
): Track {
  return { id: `${group.id}-track`, groupId: group.id, arrangementClips, performClips };
}

export const DEEP_HOUSE: Program = {
  id: 'deep-house',
  name: 'Deep House',
  markers: [
    { id: 'start', beat: 0, bpm: 112, meter: { numerator: 4, denominator: 4 } },
    { id: 'intro', beat: 4, name: 'Intro' },
    { id: 'chorus', beat: 36, name: 'Chorus' },
  ],
  tracks: [
    track(FRONT_DIM, [at(4, FRONT_GLOW), at(20, PUMP)], [pad(FRONT_GLOW), pad(PUMP)]),
    track(BACK_DIM, [at(4, SLOW_BREATH)], [pad(SLOW_BREATH, 'next')]),
    track(
      BACK_COLOR,
      [at(4, DEEP_BLUE), at(20, CYAN_TO_MAGENTA)],
      [pad(DEEP_BLUE), pad(CYAN_TO_MAGENTA)],
    ),
    track(HEADS_MOTION, [at(4, FAN_DOWN)], [null, pad(FAN_DOWN, 'once')]),
    track(
      HEADS_LOOK,
      [at(4, sceneClip('look-open', 'Open', 48, 'scene-open'))],
      [null, pad(sceneClip('look-dots', 'Dots', 16, 'scene-dots'))],
    ),
  ],
  audioPath: 'audio/deep-house.mp3',
  audioOffsetMs: -27,
  cueNames: ['Calm', 'Groove'],
};

/** The track a group plays on in Deep House. */
export function trackOf(group: Group): Track {
  const found = DEEP_HOUSE.tracks.find((item) => item.groupId === group.id);
  if (!found) throw new Error(`The example program has no track for ${group.name}.`);
  return found;
}

/** The same groups with empty tracks. */
function emptyProgram(id: string, name: string, bpm: number): Program {
  return {
    id,
    name,
    markers: [{ id: `${id}-start`, beat: 0, bpm, meter: { numerator: 4, denominator: 4 } }],
    tracks: DEEP_HOUSE.tracks.map((item) => ({
      id: `${id}-${item.id}`,
      groupId: item.groupId,
      arrangementClips: [],
      performClips: [],
    })),
    audioPath: null,
    audioOffsetMs: 0,
    cueNames: [],
  };
}

/** The show of all organism stories. */
const SHOW: Show = {
  id: 'summer-tour',
  programs: [
    DEEP_HOUSE,
    { ...emptyProgram('sports-rock', 'Sports Rock', 128), audioPath: 'audio/sports-rock.mp3' },
    emptyProgram('encore', 'Encore', 90),
  ],
  effects: [LEVEL, PULSE, COLOR, COLOR_GRADIENT, FAN],
  groups: [FRONT_DIM, BACK_DIM, BACK_COLOR, HEADS_MOTION],
  sceneGroups: [HEADS_LOOK],
  zones: [
    { id: 'back', name: 'Back' },
    { id: 'center', name: 'Center' },
  ],
  stages: [CLUB_STAGE, PUB_STAGE],
  master: { masterDim: 1, speed: 1, hue: 0 },
};

/** The channels of each fixture from its start address. */
const FIXTURE_PATCHES: FixturePatch[] = CLUB_STAGE.fixtures.map((fixture) => {
  const { universe, address } = fixture.startAddress;
  const type = CLUB_STAGE.fixtureTypes.find((item) => item.id === fixture.fixtureTypeId);
  return {
    fixtureId: fixture.id,
    addresses: type ? { universe, first: address, last: address + type.defaults.length - 1 } : null,
    problem: null,
  };
});

/** The show message, including what the engine derives. One effect and one zone cannot be deleted. */
export const SHOW_MESSAGE: ShowMessage = {
  show: SHOW,
  missingPins: [],
  fixturePatches: FIXTURE_PATCHES,
  fixtureTypeWarnings: [],
  sourceFiles: [],
  sourceOfferCounts: {},
  factoryGobos: {},
  programsWithoutAudioFile: [],
  removalBlocks: [
    {
      id: PULSE.id,
      reason: {
        kind: 'playedInClips',
        clipIds: ['pump', 'slow-breath', 'pump-pad', 'slow-breath-pad'],
      },
    },
    { id: 'back', reason: { kind: 'heldByGroups', groupIds: ['back-dim'] } },
  ],
  groupsOnStages: GROUPS_ON_STAGES,
  tempoMaps: Object.fromEntries(
    SHOW.programs.map((program) => [
      program.id,
      [
        {
          beat: 0,
          seconds: 0,
          bar: 1,
          barBeat: 0,
          bpm: program.markers[0]?.bpm ?? 120,
          meterNumerator: 4,
          meterDenominator: 4,
        },
      ],
    ]),
  ),
  session: {
    path: '/home/band/Lumeton/Shows/Summer Tour.lum',
    dirty: false,
    activeProgramId: DEEP_HOUSE.id,
    activeStageId: CLUB_STAGE.id,
    beat: 0,
    playing: false,
    prefs: {
      tickHz: 40,
      lightAheadMs: 30,
      dmxOutputs: [{ output: { kind: 'enttecDmxUsbPro', serialNumber: '02191437' }, universe: 1 }],
      usbConverters: [],
      programControl: {
        input: { kind: 'port', name: 'nanoKONTROL2' },
        channels: { kind: 'omni' },
      },
      dawInput: null,
      tempo: 'markers',
      controllers: [],
      remoteAccess: false,
      tourSeen: true,
    },
    remoteCode: null,
  },
};
