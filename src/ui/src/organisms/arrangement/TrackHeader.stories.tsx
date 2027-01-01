import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { FRONT_DIM, HEADS_LOOK, trackOf } from '../../../.storybook/example/show';
import { PUB_STAGE } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import { RIGHT_COLUMN_W, UNFOLDED_ROWS } from '../../lib/rowGeometry';
import { TrackHeader } from './TrackHeader';

const meta = {
  title: 'Organisms/Arrange/TrackHeader',
  component: TrackHeader,
  parameters: { layout: 'centered', ...ownFrame(140) },
  args: {
    track: trackOf(FRONT_DIM),
    group: FRONT_DIM,
    nameNumber: undefined,
    selected: false,
    unfoldedRows: null,
    drop: null,
  },
  render: (args) => (
    <div style={{ width: RIGHT_COLUMN_W }}>
      <TrackHeader {...args} />
    </div>
  ),
} satisfies Meta<typeof TrackHeader>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Folded: Story = { decorators: [inExampleShow()] };

export const Selected: Story = { decorators: [inExampleShow()], args: { selected: true } };

export const Unfolded: Story = {
  decorators: [inExampleShow()],
  args: { unfoldedRows: UNFOLDED_ROWS.standard },
};

export const SceneTrack: Story = {
  decorators: [inExampleShow()],
  args: { track: trackOf(HEADS_LOOK), group: HEADS_LOOK },
};

/** The number that tells it from its sibling stays. */
export const LongName: Story = {
  decorators: [inExampleShow()],
  args: { group: { ...FRONT_DIM, name: 'Front of House Dim' }, nameNumber: 2 },
};

export const Renaming: Story = {
  decorators: [inExampleShow({ ui: { inlineRenameId: FRONT_DIM.id } })],
};

/** A second venue where the group is still empty. */
export const NotSetUp: Story = {
  decorators: [
    inExampleShow({
      show: (message) => ({
        ...message,
        session: { ...message.session, activeStageId: PUB_STAGE.id },
      }),
    }),
  ],
};

/** The dragged effect fits this track. */
export const TakesDrag: Story = { decorators: [inExampleShow()], args: { drop: 'takes' } };

/** The dragged effect does not fit this track. */
export const RefusesDrag: Story = { decorators: [inExampleShow()], args: { drop: 'refuses' } };
