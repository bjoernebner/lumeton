import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { DEEP_HOUSE, FRONT_DIM, trackOf } from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import { cueNameId } from '../../state/commands/perform';
import { padsHeight } from './layout';
import { PerformCues } from './PerformCues';

const ROWS = 4;

const meta = {
  title: 'Organisms/Perform/PerformCues',
  component: PerformCues,
  parameters: { layout: 'centered', ...ownFrame(260) },
  args: {
    corner: null,
    padWindow: { size: ROWS, start: 0 },
    rows: ROWS,
    cueNames: DEEP_HOUSE.cueNames,
    usedRows: 2,
    onDeleteRow: () => {},
    rowHasClip: (row) => DEEP_HOUSE.tracks.some((track) => track.performClips[row]),
    canInsertRow: () => true,
    onAddRow: () => {},
  },
  render: (args) => (
    <div style={{ display: 'flex', height: padsHeight(ROWS) }}>
      <PerformCues {...args} />
    </div>
  ),
} satisfies Meta<typeof PerformCues>;
export default meta;
type Story = StoryObj<typeof meta>;

export const AtRest: Story = { decorators: [inExampleShow({ ui: { workspace: 'perform' } })] };

export const Waiting: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'perform' },
      live: {
        playing: true,
        performs: [
          {
            trackId: trackOf(FRONT_DIM).id,
            row: 0,
            coveredRow: null,
            clipBeat: 6,
            waiting: { kind: 'launch', row: 1 },
          },
        ],
      },
    }),
  ],
};

export const Renaming: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'perform', inlineRenameId: cueNameId(1) } })],
};
