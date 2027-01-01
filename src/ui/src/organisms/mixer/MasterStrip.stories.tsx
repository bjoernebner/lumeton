import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { FRONT_DIM, trackOf } from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import { RIGHT_COLUMN_W } from '../../lib/rowGeometry';
import { mixerHeight } from './layout';
import { MasterStrip } from './MasterStrip';

const meta = {
  title: 'Organisms/Mixer/MasterStrip',
  component: MasterStrip,
  parameters: { layout: 'centered', ...ownFrame(400) },
  args: { full: true },
  render: (args) => (
    <div style={{ display: 'flex', width: RIGHT_COLUMN_W, height: mixerHeight(args.full) }}>
      <MasterStrip {...args} />
    </div>
  ),
} satisfies Meta<typeof MasterStrip>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Full: Story = { decorators: [inExampleShow()] };

/** A pad plays, so `stop perform` is enabled. */
export const Turned: Story = {
  decorators: [
    inExampleShow({
      live: {
        playing: true,
        performs: [
          {
            trackId: trackOf(FRONT_DIM).id,
            row: 0,
            coveredRow: null,
            clipBeat: 4,
            waiting: null,
          },
        ],
        mixer: { master: { masterDim: 0.7, speed: 0.5, hue: 0.25 }, groups: [] },
      },
    }),
  ],
};

export const Compact: Story = { decorators: [inExampleShow()], args: { full: false } };
