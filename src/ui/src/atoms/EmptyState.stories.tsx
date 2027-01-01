import type { Meta, StoryObj } from '@storybook/react-vite';
import { EmptyState } from './EmptyState';

const meta = {
  title: 'Atoms/Layout/EmptyState',
  component: EmptyState,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof EmptyState>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Says how the grid is filled. */
export const EmptyGrid: Story = {
  args: { children: 'Drag fixtures here from the stage, or click them and then here' },
};

export const NothingInZone: Story = { args: { children: 'Nothing in Center on Club Stage' } };

export const LeftOut: Story = { args: { children: 'Left out on Pub Stage' } };
