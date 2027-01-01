import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { PercentSlider } from '../atoms/PercentSlider';
import { rightClick } from '../../.storybook/play';
import { ResetMenu } from './ResetMenu';

const meta = {
  title: 'Molecules/Menus/ResetMenu',
  component: ResetMenu,
  parameters: { layout: 'centered' },
  args: { onReset: () => {}, atStandard: false, gesture: 'double-click', children: null },
  render: function Render(args) {
    const [value, setValue] = useState(args.atStandard ? 1 : 0.4);
    const reset = () => setValue(1);
    return (
      <div style={{ width: 180, height: 120 }}>
        <ResetMenu {...args} atStandard={value === 1} onReset={reset}>
          <PercentSlider
            value={value}
            fill="var(--ui-accent-amber)"
            onChange={setValue}
            onReset={reset}
          />
        </ResetMenu>
      </div>
    );
  },
} satisfies Meta<typeof ResetMenu>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Open: Story = {
  play: ({ canvasElement }) => rightClick(canvasElement, '[role="slider"]'),
};

/** Nothing to reset. */
export const AtStandard: Story = {
  args: { atStandard: true },
  play: ({ canvasElement }) => rightClick(canvasElement, '[role="slider"]'),
};
