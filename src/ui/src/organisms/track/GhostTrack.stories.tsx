import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { pressFirstButton } from '../../../.storybook/play';
import { RIGHT_COLUMN_W, ROW_H } from '../../lib/rowGeometry';
import { GhostTrack } from './GhostTrack';

const meta = {
  title: 'Organisms/Arrange/GhostTrack',
  component: GhostTrack,
  parameters: { layout: 'centered', ...ownFrame(260) },
  args: { className: '', style: { display: 'flex', height: ROW_H } },
  render: (args) => (
    <div style={{ width: RIGHT_COLUMN_W }}>
      <GhostTrack {...args} />
    </div>
  ),
} satisfies Meta<typeof GhostTrack>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = { decorators: [inExampleShow()] };

export const Open: Story = { decorators: [inExampleShow()], play: pressFirstButton };
