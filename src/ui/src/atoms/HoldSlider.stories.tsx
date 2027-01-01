import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { HoldSlider } from './HoldSlider';

const meta = {
  title: 'Atoms/Controls/HoldSlider',
  component: HoldSlider,
  parameters: { layout: 'centered' },
  args: {
    value: null,
    max: 255,
    readout: null,
    ariaLabel: 'Test',
    onHold: () => true,
    onLetGo: () => {},
  },
  decorators: [
    (Story) => (
      <div style={{ width: 150 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [held, setHeld] = useState<number | null>(null);
    return (
      <HoldSlider
        {...args}
        value={held ?? args.value}
        readout={held === null ? null : String(held)}
        onHold={(value) => {
          setHeld(value);
          return true;
        }}
        onLetGo={() => setHeld(null)}
      />
    );
  },
} satisfies Meta<typeof HoldSlider>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Has a value only while it is held. */
export const Empty: Story = {};

/** Shows a value that goes out while another one is held. */
export const Full: Story = {
  args: { value: 255 },
};
