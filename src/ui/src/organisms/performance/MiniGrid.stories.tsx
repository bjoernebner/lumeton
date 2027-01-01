import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import {
  BACK_COLOR,
  DEEP_HOUSE,
  FRONT_DIM,
  SHOW_MESSAGE,
  trackOf,
} from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import { COLUMN_MIN_W, RIGHT_COLUMN_W, TOP_ROW_H } from '../../lib/rowGeometry';
import { allGroups } from '../../show/showLookup';
import { MiniGrid } from './MiniGrid';
import { trackWindow } from './performGeometry';

const TRACKS = DEEP_HOUSE.tracks;

const meta = {
  title: 'Organisms/Perform/MiniGrid',
  component: MiniGrid,
  parameters: { layout: 'centered', ...ownFrame(120) },
  args: {
    tracks: TRACKS,
    groups: allGroups(SHOW_MESSAGE.show),
    rows: 6,
    columns: trackWindow(0, 4 * COLUMN_MIN_W, TRACKS.length),
    pads: { size: 4, start: 0 },
    bank: null,
    cueNames: DEEP_HOUSE.cueNames,
  },
  render: (args) => (
    <div style={{ position: 'relative', width: RIGHT_COLUMN_W, height: TOP_ROW_H }}>
      <MiniGrid {...args} />
    </div>
  ),
} satisfies Meta<typeof MiniGrid>;
export default meta;
type Story = StoryObj<typeof meta>;

export const PadsInView: Story = { decorators: [inExampleShow()] };

export const Playing: Story = {
  decorators: [
    inExampleShow({
      live: {
        playing: true,
        performs: [FRONT_DIM, BACK_COLOR].map((group) => ({
          trackId: trackOf(group).id,
          row: 1,
          coveredRow: null,
          clipBeat: 2,
          waiting: null,
        })),
      },
    }),
  ],
};

/** The frame shows the bank of the controller. */
export const WithController: Story = {
  decorators: [inExampleShow()],
  args: { bank: { column: 1, row: 1, columns: 3, rows: 3 } },
};
