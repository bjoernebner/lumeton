import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { inMixerPlace } from '../../.storybook/mixer';
import { StepKnob } from './StepKnob';

const SPEEDS = ['1/4x', '1/2x', '1x', '2x', '4x'] as const;

const meta = {
  title: 'Molecules/Hardware/StepKnob',
  component: StepKnob,
  parameters: { layout: 'centered' },
  decorators: [inMixerPlace],
  args: {
    face: { kind: 'detents', count: SPEEDS.length, index: 2 },
    valueText: '1x',
    accent: 'var(--ui-accent-cyan)',
    ariaLabel: 'speed',
    onStep: () => {},
  },
  render: function Render(args) {
    const [index, setIndex] = useState(args.face.kind === 'detents' ? args.face.index : 0);
    return (
      <StepKnob
        {...args}
        face={{ kind: 'detents', count: SPEEDS.length, index }}
        valueText={SPEEDS[index] ?? ''}
        onStep={(turn) => setIndex(Math.min(SPEEDS.length - 1, Math.max(0, index + turn)))}
        onReset={() => setIndex(2)}
      />
    );
  },
} satisfies Meta<typeof StepKnob>;
export default meta;
type Story = StoryObj<typeof meta>;

/** `speed` at `1x`, its neutral step. */
export const Detents: Story = {};

/** `4x`, the last step. */
export const LastDetent: Story = {
  args: { face: { kind: 'detents', count: SPEEDS.length, index: SPEEDS.length - 1 } },
};
