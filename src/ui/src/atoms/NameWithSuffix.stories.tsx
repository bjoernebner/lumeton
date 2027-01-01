import type { Meta, StoryObj } from '@storybook/react-vite';
import { NameWithSuffix } from './NameWithSuffix';

const meta = {
  title: 'Atoms/Lists/NameWithSuffix',
  component: NameWithSuffix,
  parameters: { layout: 'centered' },
  args: { name: 'Front Dim' },
} satisfies Meta<typeof NameWithSuffix>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const WithSiblingNumber: Story = {
  args: { name: 'Level', number: 2 },
};

/** One part of a value that has two. */
export const WithSuffix: Story = {
  args: { name: 'Color', suffix: 'hue' },
};

export const WithNumberAndSuffix: Story = {
  args: { name: 'Color', number: 2, suffix: 'hue' },
};

/** The name shortens, the number stays. */
export const Narrow: Story = {
  args: { name: '16-Cell RGB Pixel Bar Extended', number: 2 },
  decorators: [
    (Story) => (
      <div style={{ width: 140, display: 'flex' }}>
        <Story />
      </div>
    ),
  ],
};
