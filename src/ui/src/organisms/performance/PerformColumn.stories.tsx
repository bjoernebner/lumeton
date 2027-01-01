import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { FRONT_DIM, HEADS_LOOK, trackOf } from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import { padsHeight } from './layout';
import { PerformColumn } from './PerformColumn';

const ROWS = 4;
const COLUMN_W = 143;

const meta = {
  title: 'Organisms/Perform/PerformColumn',
  component: PerformColumn,
  parameters: { layout: 'centered', ...ownFrame(260) },
  args: {
    track: trackOf(FRONT_DIM),
    group: FRONT_DIM,
    firstScene: false,
    nameNumber: undefined,
    width: COLUMN_W,
    rows: ROWS,
    padWindow: { size: ROWS, start: 0 },
    createRow: true,
    selected: false,
    silenced: false,
    selectedClipId: null,
    dragType: null,
    onPadLaunch: () => {},
    onPadRelease: () => {},
    onPadSelect: () => {},
    onEmptyOpen: () => {},
  },
  render: (args) => (
    <div style={{ display: 'flex', height: padsHeight(ROWS) }}>
      <PerformColumn {...args} />
    </div>
  ),
} satisfies Meta<typeof PerformColumn>;
export default meta;
type Story = StoryObj<typeof meta>;

export const AtRest: Story = { decorators: [inExampleShow({ ui: { workspace: 'perform' } })] };

/** The second clip waits for the beat. */
export const Playing: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'perform' },
      live: {
        playing: true,
        beat: 6.6,
        performs: [
          {
            trackId: trackOf(FRONT_DIM).id,
            row: 0,
            coveredRow: null,
            clipBeat: 6.6,
            waiting: { kind: 'launch', row: 1 },
          },
        ],
      },
    }),
  ],
};

export const Selected: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'perform' } })],
  args: { selected: true, selectedClipId: 'pump-pad' },
};

/** The track is muted. */
export const Silenced: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'perform' } })],
  args: { silenced: true },
};

export const SceneTrack: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'perform' } })],
  args: { track: trackOf(HEADS_LOOK), group: HEADS_LOOK },
};
