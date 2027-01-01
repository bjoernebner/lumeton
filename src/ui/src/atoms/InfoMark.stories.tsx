import type { Meta, StoryObj } from '@storybook/react-vite';
import { InfoMark } from './InfoMark';

const meta = {
  title: 'Atoms/Glyphs/InfoMark',
  component: InfoMark,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof InfoMark>;
export default meta;
type Story = StoryObj<typeof meta>;

export const OneLine: Story = { args: { text: 'Reaches channels 1 to 510.' } };

export const SeveralLines: Story = {
  args: {
    text: 'Reaches channels 1 to 510; 511 and 512 stay dark.\nUp to 57 frames per second, about 29 when channels above 255 change.',
  },
};
