import type { Meta, StoryObj } from '@storybook/react-vite';
import { FoldButton } from './FoldButton';

const meta = {
  title: 'Molecules/Layout/FoldButton',
  component: FoldButton,
  parameters: { layout: 'centered' },
  args: { direction: 'left', label: 'Fold browser', onClick: () => {} },
} satisfies Meta<typeof FoldButton>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Browser: Story = {};

export const Inspector: Story = { args: { direction: 'right', label: 'Fold inspector' } };
