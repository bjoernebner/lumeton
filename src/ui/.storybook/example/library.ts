import type { LibraryMessage } from '../../src/protocol/engineConnection';
import type { LibraryTree } from '../../src/protocol/wireTypes';

const EMPTY: LibraryTree = { folders: [], entries: [] };

/** A small library with factory entries and user entries, one effect in a folder. */
export const LIBRARY_MESSAGE: LibraryMessage = {
  type: 'library',
  factory: {
    effects: {
      folders: [],
      entries: [
        {
          id: 'factory-breathe',
          name: 'Breathe',
          kind: 'effect',
          type: 'dim',
          form: 'point',
          description: 'All lights breathe together.',
        },
        {
          id: 'factory-color-chase',
          name: 'Color Chase',
          kind: 'effect',
          type: 'color',
          form: 'line',
          description: 'One color runs over the other.',
        },
      ],
    },
    fixtureTypes: [
      {
        name: 'Robe',
        devices: [
          {
            name: 'Robin LEDBeam 100',
            modes: [
              { id: 'robe-mode-1', name: 'Mode 1', channelCount: 14 },
              { id: 'robe-mode-2', name: 'Mode 2', channelCount: 18 },
            ],
          },
        ],
      },
      {
        name: 'Stairville',
        devices: [
          {
            name: 'CLB4 Compact LED PAR',
            modes: [{ id: 'stairville-mode', name: '6-channel', channelCount: 6 }],
          },
        ],
      },
    ],
    stages: EMPTY,
    controllerProfiles: {
      folders: [],
      entries: [{ id: 'nanokontrol', name: 'Korg nanoKONTROL2', kind: 'controllerProfile' }],
    },
  },
  user: {
    effects: {
      folders: [
        {
          name: 'Ballads',
          entries: [
            {
              id: 'user-slow-wave',
              name: 'Slow Wave',
              kind: 'effect',
              type: 'dim',
              form: 'line',
              description: 'One long wave from left to right.',
            },
          ],
        },
      ],
      entries: [],
    },
    fixtureTypes: {
      folders: [],
      entries: [
        {
          id: 'user-pixel-bar',
          name: '16-Cell RGB Pixel Bar',
          kind: 'fixtureType',
          manufacturer: 'Generic',
          channelCount: 48,
        },
      ],
    },
    stages: {
      folders: [],
      entries: [
        {
          id: 'user-town-hall',
          name: 'Town Hall',
          kind: 'stage',
          fixtureCount: 41,
          universes: [1, 2],
        },
      ],
    },
    controllerProfiles: EMPTY,
  },
  brokenFiles: [],
  fileErrors: [],
  userFolders: [],
  moved: [],
};
