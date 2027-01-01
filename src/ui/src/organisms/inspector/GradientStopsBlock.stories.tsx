import type { Meta, StoryObj } from '@storybook/react-vite';
import { COLOR_GRADIENT } from '../../../.storybook/example/effects';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { GradientStopsBlock } from './GradientStopsBlock';

const meta = {
  title: 'Organisms/Inspector/GradientStopsBlock',
  component: GradientStopsBlock,
  parameters: { layout: 'centered', ...ownFrame(220) },
  args: {
    effectId: COLOR_GRADIENT.id,
    nodeId: 'gradient',
    stops: COLOR_GRADIENT.nodes.find((node) => node.id === 'gradient')?.stops ?? [],
  },
  render: (args) => (
    <div style={{ width: 272 }}>
      <GradientStopsBlock {...args} />
    </div>
  ),
} satisfies Meta<typeof GradientStopsBlock>;
export default meta;
type Story = StoryObj<typeof meta>;

export const ThreeStops: Story = { decorators: [inExampleShow()] };

/** A gradient needs at least two stops. */
export const FewestStops: Story = {
  decorators: [inExampleShow()],
  args: {
    stops: [
      { position: 0, hue: 0, saturation: 1 },
      { position: 1, hue: 0.667, saturation: 1 },
    ],
  },
};
