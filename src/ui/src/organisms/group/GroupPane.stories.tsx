import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { selectedIn } from '../../../.storybook/example/selectedIn';
import { BACK_COLOR, HEADS_LOOK } from '../../../.storybook/example/show';
import { PUB_STAGE } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { ShowMessage } from '../../protocol/wireTypes';
import { GroupPane } from './GroupPane';

/** A second stage, where the group is still empty. */
const onPubStage = (message: ShowMessage): ShowMessage => ({
  ...message,
  session: { ...message.session, activeStageId: PUB_STAGE.id },
});

const meta = {
  title: 'Organisms/Assign/GroupPane',
  component: GroupPane,
  parameters: { layout: 'padded', ...ownFrame(220) },
  args: { group: BACK_COLOR },
  render: (args) => (
    <div style={{ display: 'flex', width: 640, height: 160 }}>
      <GroupPane {...args} />
    </div>
  ),
} satisfies Meta<typeof GroupPane>;
export default meta;
type Story = StoryObj<typeof meta>;

/** In the order in which an effect runs over the cells. */
export const Grid: Story = { decorators: [inExampleShow({ ui: { workspace: 'assign' } })] };

/** Delete removes the lamp from the group. */
export const CellSelected: Story = {
  decorators: [
    inExampleShow({
      ui: selectedIn('assign', { kind: 'cell', groupId: BACK_COLOR.id, cell: 1 }),
    }),
  ],
};

export const Empty: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'assign' }, show: onPubStage })],
};

/** What each capability sends for each scene. */
export const Scenes: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'assign' } })],
  args: { group: HEADS_LOOK },
};
