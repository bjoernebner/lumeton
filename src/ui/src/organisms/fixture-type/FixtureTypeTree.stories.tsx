import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { selectedIn } from '../../../.storybook/example/selectedIn';
import { SPOT } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { ChannelRange, FixtureType } from '../../protocol/wireTypes';
import { FixtureTypeTree } from './FixtureTypeTree';

const channel = (coarse: number): ChannelRange => ({ ch: { coarse }, dmxFrom: 0, dmxTo: 255 });

const CELLS = [1, 2, 3];

/** One Dim for all, and three cells with a color each. */
const PIXEL_BAR: FixtureType = {
  id: 'pixel-bar',
  manufacturer: 'Generic',
  name: '3-Cell RGB Bar',
  parts: CELLS.map((cell) => ({
    id: `cell-${cell}`,
    name: 'Cell',
    offset: { x: (cell - 2) * 0.3, y: 0, z: 0 },
    rotation: { x: 0, y: 0, z: 0 },
    parts: [],
  })),
  defaults: Array.from({ length: 1 + 3 * CELLS.length }, () => 0),
  capabilities: [
    { id: 'bar-dim', kind: 'dim', range: channel(1), settings: [] },
    ...CELLS.map((cell) => ({
      id: `cell-${cell}-color`,
      partId: `cell-${cell}`,
      kind: 'colorMixer' as const,
      colorSpace: 'rgb' as const,
      ranges: {
        red: channel(3 * cell - 1),
        green: channel(3 * cell),
        blue: channel(3 * cell + 1),
      },
    })),
  ],
};

/** A Moving Head Spot with its strobe on the channel of the color wheel by mistake. */
const STROBE_ON_THE_WHEEL: FixtureType = {
  ...SPOT,
  capabilities: SPOT.capabilities.map((capability) =>
    capability.kind === 'strobe'
      ? { ...capability, range: { ...capability.range, ch: { coarse: 7 } } }
      : capability,
  ),
};

const IN_TYPE = { workspace: 'patch', patchMode: 'type' } as const;

const meta = {
  title: 'Organisms/Patch/FixtureTypeTree',
  component: FixtureTypeTree,
  parameters: { layout: 'centered', ...ownFrame(320) },
  args: { fixtureType: SPOT, width: 300 },
  render: (args) => (
    <div style={{ display: 'flex', height: 270 }}>
      <FixtureTypeTree {...args} />
    </div>
  ),
} satisfies Meta<typeof FixtureTypeTree>;
export default meta;
type Story = StoryObj<typeof meta>;

/** With the channels they write. */
export const Capabilities: Story = { decorators: [inExampleShow({ ui: IN_TYPE })] };

export const Selected: Story = {
  decorators: [
    inExampleShow({
      ui: {
        ...IN_TYPE,
        ...selectedIn('patch', {
          kind: 'fixtureType',
          fixtureTypeId: SPOT.id,
          inside: { kind: 'capability', capabilityId: 'spot-gobo' },
        }),
      },
    }),
  ],
};

export const WithParts: Story = {
  decorators: [inExampleShow({ ui: IN_TYPE })],
  args: { fixtureType: PIXEL_BAR },
};

/** Two capabilities on one channel, so neither plays. */
export const Warning: Story = {
  decorators: [
    inExampleShow({
      ui: IN_TYPE,
      show: (message) => ({
        ...message,
        fixtureTypeWarnings: ['spot-strobe', 'spot-color'].map((capabilityId, index, both) => ({
          fixtureTypeId: SPOT.id,
          problem: {
            kind: 'channelShared',
            capabilityId,
            otherId: both[1 - index] ?? '',
            channel: 7,
          },
          stopsPlay: true,
        })),
      }),
    }),
  ],
  args: { fixtureType: STROBE_ON_THE_WHEEL },
};

/** An imported type, whose file gives three more. */
export const FromFile: Story = {
  decorators: [
    inExampleShow({
      ui: IN_TYPE,
      show: (message) => ({ ...message, sourceOfferCounts: { [SPOT.id]: 3 } }),
    }),
  ],
  args: {
    fixtureType: {
      ...SPOT,
      source: { format: 'gdtf', fileName: 'Acme@Spot.gdtf', fileHash: '0'.repeat(64), mode: '8ch' },
    },
  },
};

/** A library type. */
export const ReadOnly: Story = {
  decorators: [inExampleShow({ ui: IN_TYPE })],
  args: { readOnly: true },
};

/** A new type. */
export const Empty: Story = {
  decorators: [inExampleShow({ ui: IN_TYPE })],
  args: { fixtureType: { ...SPOT, name: 'Type', capabilities: [] } },
};
