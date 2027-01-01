import type { Meta, StoryObj } from '@storybook/react-vite';
import { FoldChevron } from './FoldChevron';

const meta = {
  title: 'Atoms/Glyphs/FoldChevron',
  component: FoldChevron,
  parameters: { layout: 'centered' },
  args: { direction: 'left' },
} satisfies Meta<typeof FoldChevron>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Left: Story = {};
export const Right: Story = { args: { direction: 'right' } };
export const Up: Story = { args: { direction: 'up' } };
export const Down: Story = { args: { direction: 'down' } };
