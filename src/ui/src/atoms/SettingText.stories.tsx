import type { Meta, StoryObj } from '@storybook/react-vite';
import { SettingText } from './SettingText';

const meta = {
  title: 'Atoms/Layout/SettingText',
  component: SettingText,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof SettingText>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Shown: Story = { args: { children: '7 Moving Head Wash' } };

/** On the right, like the number fields. */
export const Figure: Story = { args: { children: '2-5', figure: true } };
