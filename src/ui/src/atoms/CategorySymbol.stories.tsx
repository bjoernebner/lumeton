import type { Meta, StoryObj } from '@storybook/react-vite';
import { CategorySymbol } from './CategorySymbol';

const meta = {
  title: 'Atoms/Glyphs/CategorySymbol',
  component: CategorySymbol,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <span style={{ color: 'var(--ui-ink-muted)' }}>
        <Story />
      </span>
    ),
  ],
} satisfies Meta<typeof CategorySymbol>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Space: Story = { args: { category: 'space' } };
export const Wave: Story = { args: { category: 'wave' } };
export const MathCategory: Story = { name: 'Math', args: { category: 'math' } };
export const Color: Story = { args: { category: 'color' } };
