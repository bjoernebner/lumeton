import type { Meta, StoryObj } from '@storybook/react-vite';
import { KEY_COMMANDS } from '../lib/keyCommands';
import { TooltipPlate } from './Tooltip';

const meta = {
  title: 'Atoms/Controls/Tooltip',
  component: TooltipPlate,
  parameters: { layout: 'centered' },
  args: { text: 'Fold all tracks' },
  render: (args) => (
    <div className="tooltip" style={{ position: 'static' }}>
      <TooltipPlate {...args} />
    </div>
  ),
} satisfies Meta<typeof TooltipPlate>;
export default meta;
type Story = StoryObj<typeof meta>;

export const TextOnly: Story = {};

export const WithShortcut: Story = {
  args: { text: 'Play', shortcut: KEY_COMMANDS.playPause },
};

export const SeveralLines: Story = {
  args: {
    text: 'Reaches channels 1 to 510; 511 and 512 stay dark.\nUp to 57 frames per second, about 29 when channels above 255 change.',
  },
};
