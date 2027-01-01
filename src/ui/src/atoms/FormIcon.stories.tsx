import type { Meta, StoryObj } from '@storybook/react-vite';
import { FormIcon } from './FormIcon';

const meta = {
  title: 'Atoms/Glyphs/FormIcon',
  component: FormIcon,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <span style={{ color: 'var(--ui-ink-faint)' }}>
        <Story />
      </span>
    ),
  ],
} satisfies Meta<typeof FormIcon>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Point: Story = { args: { form: 'point' } };
export const Line: Story = { args: { form: 'line' } };
export const Area: Story = { args: { form: 'area' } };
