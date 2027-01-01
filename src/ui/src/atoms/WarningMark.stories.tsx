import type { Meta, StoryObj } from '@storybook/react-vite';
import { WarningMark } from './WarningMark';

const meta = {
  title: 'Atoms/Glyphs/WarningMark',
  component: WarningMark,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof WarningMark>;
export default meta;
type Story = StoryObj<typeof meta>;

export const NotSetUp: Story = { args: { title: 'Not set up on Pub Stage' } };

export const PatchCollision: Story = {
  args: { title: 'Shares channels from 1.12 with 2 RGBW PAR' },
};
