import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { BACK_COLOR, FRONT_DIM, HEADS_LOOK, trackOf } from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import { mixerHeight } from './layout';
import { MixerStrip } from './MixerStrip';

const meta = {
  title: 'Organisms/Mixer/MixerStrip',
  component: MixerStrip,
  parameters: { layout: 'centered', ...ownFrame(400) },
  args: {
    track: trackOf(FRONT_DIM),
    group: FRONT_DIM,
    selected: false,
    firstScene: false,
    nameNumber: undefined,
    view: 'arrange',
    width: 143,
    full: true,
    dragType: null,
  },
  render: (args) => (
    <div style={{ display: 'flex', height: mixerHeight(args.full) }}>
      <MixerStrip {...args} />
    </div>
  ),
} satisfies Meta<typeof MixerStrip>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Full: Story = { decorators: [inExampleShow()] };

export const Turned: Story = {
  decorators: [inExampleShow()],
  args: {
    group: {
      ...FRONT_DIM,
      content: { type: 'dim', mix: { blend: 0.6, speed: 2, scale: 1.25 } },
      muted: true,
    },
  },
};

/** No Blend, speed or scale. */
export const SceneTrack: Story = {
  decorators: [inExampleShow()],
  args: { track: trackOf(HEADS_LOOK), group: HEADS_LOOK },
};

/** It plays a pad, so `stop` is lit. */
export const InPerform: Story = {
  decorators: [
    inExampleShow({
      live: {
        playing: true,
        performs: [
          {
            trackId: trackOf(FRONT_DIM).id,
            row: 1,
            coveredRow: null,
            clipBeat: 12,
            waiting: null,
          },
        ],
      },
    }),
  ],
  args: { view: 'perform' },
};

export const Blind: Story = {
  decorators: [inExampleShow({ live: { blindGroupIds: [FRONT_DIM.id] } })],
};

export const Compact: Story = { decorators: [inExampleShow()], args: { full: false } };

export const CompactTurned: Story = {
  decorators: [inExampleShow()],
  args: {
    full: false,
    group: { ...FRONT_DIM, content: { type: 'dim', mix: { blend: 0.6, speed: 0.5, scale: 1.25 } } },
  },
};

/** An effect of another kind is dragged. */
export const RefusesDrag: Story = {
  decorators: [inExampleShow()],
  args: { track: trackOf(BACK_COLOR), group: BACK_COLOR, dragType: 'dim' },
};
