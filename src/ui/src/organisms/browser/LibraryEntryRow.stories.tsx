import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { rightClick } from '../../../.storybook/play';
import type { LibraryEntry } from '../../protocol/wireTypes';
import { LibraryEntryRow } from './LibraryEntryRow';

const SLOW_WAVE: LibraryEntry = {
  id: 'user-slow-wave',
  name: 'Slow Wave',
  kind: 'effect',
  type: 'dim',
  form: 'line',
  description: 'One long wave from left to right.',
};

const meta = {
  title: 'Organisms/Browser/LibraryEntryRow',
  component: LibraryEntryRow,
  parameters: { layout: 'centered', ...ownFrame(200) },
  args: { entry: SLOW_WAVE, kind: 'effect', source: 'user' },
  decorators: [
    (Story) => (
      <div style={{ width: 216 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof LibraryEntryRow>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Effect: Story = { decorators: [inExampleShow()] };

/** With its folder at the end. */
export const FoundInFolder: Story = {
  decorators: [inExampleShow()],
  args: { folder: 'Ballads' },
};

export const Picked: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'effect', pickedLibraryEntryId: SLOW_WAVE.id } })],
};

export const WithMenu: Story = {
  decorators: [inExampleShow()],
  play: ({ canvasElement }) => rightClick(canvasElement, 'button'),
};

export const FactoryMode: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'patch' } })],
  args: {
    entry: {
      id: 'robe-mode-1',
      name: 'Robin LEDBeam 100',
      kind: 'fixtureType',
      manufacturer: 'Robe',
      channelCount: 14,
    },
    label: 'Mode 1',
    kind: 'fixtureType',
    source: 'factory',
  },
};

export const Stage: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'patch' } })],
  args: {
    entry: {
      id: 'user-town-hall',
      name: 'Town Hall',
      kind: 'stage',
      fixtureCount: 41,
      universes: [1, 2],
    },
    kind: 'stage',
    source: 'user',
  },
};
