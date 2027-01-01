import type { Meta, StoryObj } from '@storybook/react-vite';
import { SettingMark } from './SettingMark';

const meta = {
  title: 'Atoms/Pickers/SettingMark',
  component: SettingMark,
  parameters: { layout: 'centered' },
  args: { look: { kind: 'color', css: '#ff3b2f' } },
} satisfies Meta<typeof SettingMark>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Color: Story = {};

/** Without a picture in the source file. */
export const Gobo: Story = {
  args: { look: { kind: 'image', picture: null } },
};

export const Dark: Story = {
  args: { look: { kind: 'dark' } },
};

/** A click can add a mark. */
export const None: Story = {
  args: { look: { kind: 'none' } },
};
