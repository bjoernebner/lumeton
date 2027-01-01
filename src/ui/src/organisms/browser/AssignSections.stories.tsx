import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { BACK_DIM } from '../../../.storybook/example/show';
import { PUB_STAGE } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import { AssignSections } from './AssignSections';

const meta = {
  title: 'Organisms/Browser/AssignSections',
  component: AssignSections,
  parameters: { layout: 'centered', ...ownFrame(300) },
  args: { search: '' },
  decorators: [
    (Story) => (
      <div style={{ width: 216 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof AssignSections>;
export default meta;
type Story = StoryObj<typeof meta>;

/** A zone shows the colors of the groups that hold it. */
export const GroupsAndZones: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'assign', openGroupId: BACK_DIM.id } })],
};

/** On this stage every group is still empty and warns. */
export const NextStage: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'assign' },
      show: (message) => ({
        ...message,
        session: { ...message.session, activeStageId: PUB_STAGE.id },
      }),
    }),
  ],
};

export const Searched: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'assign' } })],
  args: { search: 'back' },
};
