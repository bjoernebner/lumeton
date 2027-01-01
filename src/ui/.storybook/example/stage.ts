import type {
  ChannelRange,
  Fixture,
  FixtureType,
  GroupsOnStage,
  Stage,
} from '../../src/protocol/wireTypes';
import { NO_SHOW_SETUP } from '../../src/show/blank';

/** The whole range of one 8-bit channel. */
const channel = (coarse: number): ChannelRange => ({ ch: { coarse }, dmxFrom: 0, dmxTo: 255 });

const DIMMER: FixtureType = {
  id: 'dimmer',
  manufacturer: 'Generic',
  name: 'Dimmer',
  parts: [],
  defaults: [0],
  capabilities: [{ id: 'dimmer-dim', kind: 'dim', range: channel(1), settings: [] }],
};

const PAR: FixtureType = {
  id: 'par',
  manufacturer: 'Generic',
  name: 'RGBW PAR',
  parts: [],
  defaults: [0, 0, 0, 0, 255, 0],
  capabilities: [
    { id: 'par-dim', kind: 'dim', range: channel(1), settings: [] },
    {
      id: 'par-color',
      kind: 'colorMixer',
      colorSpace: 'rgb',
      ranges: { red: channel(2), green: channel(3), blue: channel(4), white: channel(5) },
    },
    {
      id: 'par-strobe',
      kind: 'strobe',
      range: { ch: { coarse: 6 }, dmxFrom: 8, dmxTo: 255 },
      settings: [{ name: 'Open', dmxFrom: 0, dmxTo: 7 }],
    },
  ],
};

export const SPOT: FixtureType = {
  id: 'spot',
  manufacturer: 'Generic',
  name: 'Moving Head Spot',
  parts: [],
  defaults: [128, 0, 128, 0, 0, 8, 0, 0],
  capabilities: [
    {
      id: 'spot-motion',
      kind: 'motion',
      pan: {
        range: { ch: { coarse: 1, fine: 2 }, dmxFrom: 0, dmxTo: 65535 },
        fromDeg: -270,
        toDeg: 270,
      },
      tilt: {
        range: { ch: { coarse: 3, fine: 4 }, dmxFrom: 0, dmxTo: 65535 },
        fromDeg: -135,
        toDeg: 135,
      },
    },
    { id: 'spot-dim', kind: 'dim', range: channel(5), settings: [] },
    {
      id: 'spot-strobe',
      kind: 'strobe',
      range: { ch: { coarse: 6 }, dmxFrom: 16, dmxTo: 255 },
      settings: [
        { name: 'Closed', dmxFrom: 0, dmxTo: 7, dark: true },
        { name: 'Open', dmxFrom: 8, dmxTo: 15 },
      ],
    },
    {
      id: 'spot-color',
      kind: 'colorWheel',
      ch: { coarse: 7 },
      settings: [
        { name: 'White', dmxFrom: 0, dmxTo: 15, color: { hue: 0, saturation: 0 } },
        { name: 'Red', dmxFrom: 16, dmxTo: 31, color: { hue: 0, saturation: 1 } },
        { name: 'Yellow', dmxFrom: 32, dmxTo: 47, color: { hue: 0.167, saturation: 1 } },
        { name: 'Blue', dmxFrom: 48, dmxTo: 63, color: { hue: 0.667, saturation: 1 } },
      ],
    },
    {
      id: 'spot-gobo',
      kind: 'gobo',
      range: { ch: { coarse: 8 }, dmxFrom: 0, dmxTo: 63 },
      settings: [
        { name: 'Open', dmxFrom: 0, dmxTo: 15 },
        { name: 'Dots', dmxFrom: 16, dmxTo: 31, image: 'Dots' },
        { name: 'Bars', dmxFrom: 32, dmxTo: 47, image: 'Bars' },
      ],
    },
  ],
};

/** `par-1/par-color`. */
const instanceId = (fixtureId: string, capabilityId: string) => `${fixtureId}/${capabilityId}`;

function fixture(
  type: FixtureType,
  number: number,
  address: number,
  place: { x: number; y: number },
): Fixture {
  const id = `${type.id}-${number}`;
  return {
    id,
    number,
    fixtureTypeId: type.id,
    startAddress: { universe: 1, address },
    ...place,
    z: 4.5,
    rotationXDeg: 0,
    rotationYDeg: 0,
    rotationZDeg: 0,
    capabilityInstances: type.capabilities.map((capability) => ({
      id: instanceId(id, capability.id),
      capabilityId: capability.id,
    })),
  };
}

const FIXTURES: Fixture[] = [
  fixture(DIMMER, 1, 1, { x: -2, y: -2.5 }),
  fixture(DIMMER, 2, 2, { x: 2, y: -2.5 }),
  fixture(PAR, 3, 11, { x: -3, y: 2.4 }),
  fixture(PAR, 4, 17, { x: -1, y: 2.4 }),
  fixture(PAR, 5, 23, { x: 1, y: 2.4 }),
  fixture(PAR, 6, 29, { x: 3, y: 2.4 }),
  fixture(SPOT, 7, 101, { x: -2, y: 1 }),
  fixture(SPOT, 8, 109, { x: 2, y: 1 }),
];

const instancesOf = (type: FixtureType, capabilityId: string) =>
  FIXTURES.filter((item) => item.fixtureTypeId === type.id).map((item) =>
    instanceId(item.id, capabilityId),
  );

const GOBOS = instancesOf(SPOT, 'spot-gobo');
const STROBES = instancesOf(SPOT, 'spot-strobe');

/** Two dimmers in front, four PARs at the back, two moving heads. */
export const CLUB_STAGE: Stage = {
  id: 'club-stage',
  name: 'Club Stage',
  width: 10,
  depth: 6,
  height: 5,
  universes: [1],
  fixtureTypes: [DIMMER, PAR, SPOT],
  fixtures: FIXTURES,
  showSetup: {
    zoneBoxes: [
      { zoneId: 'back', from: { x: -4.2, y: 2, z: 4 }, to: { x: 4.2, y: 2.8, z: 5 } },
      { zoneId: 'center', from: { x: -1.5, y: -3, z: 0 }, to: { x: 1.5, y: 3, z: 5 } },
    ],
    groupAssignments: [
      {
        holds: 'grid',
        groupId: 'front-dim',
        columns: 2,
        rows: 1,
        cells: instancesOf(DIMMER, 'dimmer-dim'),
      },
      {
        holds: 'grid',
        groupId: 'back-color',
        columns: 4,
        rows: 1,
        cells: instancesOf(PAR, 'par-color'),
      },
      {
        holds: 'grid',
        groupId: 'heads-motion',
        columns: 2,
        rows: 1,
        cells: instancesOf(SPOT, 'spot-motion'),
      },
      {
        holds: 'grid',
        groupId: 'heads-look',
        columns: 2,
        rows: 2,
        cells: [...GOBOS, ...STROBES],
        sceneAssignments: Object.fromEntries([
          ...GOBOS.map((id) => [id, { 'scene-dots': 20, 'scene-open': 8 }]),
          ...STROBES.map((id) => [id, { 'scene-dots': 12, 'scene-open': 12 }]),
        ]),
      },
    ],
    groupsLeftOut: [],
  },
};

/** A second venue without fixtures. */
export const PUB_STAGE: Stage = {
  id: 'pub-stage',
  name: 'Pub Stage',
  width: 6,
  depth: 4,
  height: 3,
  universes: [1],
  fixtureTypes: [],
  fixtures: [],
  showSetup: NO_SHOW_SETUP,
};

/** What the engine derives for both stages. */
export const GROUPS_ON_STAGES: GroupsOnStage[] = [
  {
    stageId: CLUB_STAGE.id,
    allBox: { from: { x: -5, y: -3, z: 0 }, to: { x: 5, y: 3, z: 5 } },
    notSetUp: [],
    zoneGroups: [{ groupId: 'back-dim', instanceIds: instancesOf(PAR, 'par-dim') }],
    zones: [
      {
        zoneId: null,
        instanceIds: FIXTURES.flatMap((item) => item.capabilityInstances.map(({ id }) => id)),
      },
      {
        zoneId: 'back',
        instanceIds: PAR.capabilities.flatMap(({ id }) => instancesOf(PAR, id)),
      },
      {
        zoneId: 'center',
        instanceIds: ['par-4', 'par-5'].flatMap((id) =>
          PAR.capabilities.map((capability) => instanceId(id, capability.id)),
        ),
      },
    ],
  },
  {
    stageId: PUB_STAGE.id,
    allBox: { from: { x: -3, y: -2, z: 0 }, to: { x: 3, y: 2, z: 3 } },
    notSetUp: ['front-dim', 'back-color', 'heads-motion', 'heads-look'],
    zoneGroups: [{ groupId: 'back-dim', instanceIds: [] }],
    zones: [
      { zoneId: null, instanceIds: [] },
      { zoneId: 'back', instanceIds: [] },
      { zoneId: 'center', instanceIds: [] },
    ],
  },
];
