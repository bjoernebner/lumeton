import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ACCENT_PALETTE } from '../theme/colorPalette';
import { PaletteGrid } from './PaletteGrid';

/** The colors of the tracks. */

const meta = {
  title: 'Atoms/Pickers/PaletteGrid',
  component: PaletteGrid,
  parameters: { layout: 'centered' },
  args: { cells: ACCENT_PALETTE, value: 'red', role: 'option', onPick: () => {} },
  decorators: [
    (Story) => (
      <div style={{ width: 220 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <PaletteGrid {...args} value={value} onPick={setValue} />;
  },
} satisfies Meta<typeof PaletteGrid>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
