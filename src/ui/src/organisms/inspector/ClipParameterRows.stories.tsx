import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import {
  BACK_COLOR,
  BACK_DIM,
  FRONT_DIM,
  HEADS_LOOK,
  HEADS_MOTION,
  trackOf,
} from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { Group } from '../../protocol/wireTypes';
import { trackClips } from '../../show/trackClips';
import { ClipParameterRows } from './ClipParameterRows';

function clipOf(group: Group, clipId: string) {
  const track = trackOf(group);
  const clip = trackClips(track).find((item) => item.id === clipId);
  if (!clip) throw new Error(`The example program has no clip "${clipId}".`);
  return { trackId: track.id, clip, group };
}

const meta = {
  title: 'Organisms/Inspector/ClipParameterRows',
  component: ClipParameterRows,
  parameters: { layout: 'centered', ...ownFrame(200) },
  args: clipOf(BACK_DIM, 'slow-breath'),
  render: (args) => (
    <div style={{ width: 272 }}>
      <ClipParameterRows {...args} />
    </div>
  ),
} satisfies Meta<typeof ClipParameterRows>;
export default meta;
type Story = StoryObj<typeof meta>;

export const FixedValues: Story = { decorators: [inExampleShow()] };

/** The value follows its curve and cannot be changed. */
export const OnCurve: Story = {
  decorators: [
    inExampleShow({
      live: {
        playing: true,
        parameters: [
          {
            trackId: trackOf(FRONT_DIM).id,
            clipId: 'pump',
            parameter: { parameter: 'pulse-size' },
            value: 0.6,
          },
        ],
      },
    }),
  ],
  args: clipOf(FRONT_DIM, 'pump'),
};

/** Hue and saturation. */
export const Color: Story = {
  decorators: [inExampleShow()],
  args: clipOf(BACK_COLOR, 'deep-blue'),
};

/** In degrees around the middle. */
export const Motion: Story = {
  decorators: [inExampleShow()],
  args: clipOf(HEADS_MOTION, 'fan-down'),
};

export const Scene: Story = {
  decorators: [inExampleShow()],
  args: clipOf(HEADS_LOOK, 'look-open'),
};
