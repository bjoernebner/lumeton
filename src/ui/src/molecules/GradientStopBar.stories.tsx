import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { fn } from 'storybook/test';
import type { GradientStop } from '../protocol/wireTypes';
import { GradientStopBar } from './GradientStopBar';

const HUE_CIRCLE: GradientStop[] = [
  { position: 0, hue: 0, saturation: 1 },
  { position: 0.3333, hue: 0.3333, saturation: 1 },
  { position: 0.6667, hue: 0.6667, saturation: 1 },
  { position: 1, hue: 1, saturation: 1 },
];

const meta = {
  title: 'Molecules/Pickers/GradientStopBar',
  component: GradientStopBar,
  args: {
    stops: HUE_CIRCLE,
    selected: 1,
    onSelect: fn(),
    onMove: fn(),
    onMoveEnd: fn(),
    onRemove: fn(),
  },
  decorators: [
    (Story) => (
      <div style={{ width: 300, padding: 8 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof GradientStopBar>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The start value of a new Gradient. */
export const HueCircle: Story = {
  render: function Render(args) {
    const [stops, setStops] = useState(args.stops);
    const [selected, setSelected] = useState(args.selected);
    return (
      <GradientStopBar
        {...args}
        stops={stops}
        selected={selected}
        onSelect={setSelected}
        onMove={(share) =>
          setStops(
            stops.map((stop, index) => (index === selected ? { ...stop, position: share } : stop)),
          )
        }
      />
    );
  },
};

/** Two stops on the same spot; their flags lean apart. */
export const HardEdge: Story = {
  args: {
    stops: [
      { position: 0, hue: 0, saturation: 1 },
      { position: 0.5, hue: 0, saturation: 1 },
      { position: 0.5, hue: 0.6389, saturation: 1 },
      { position: 1, hue: 0.6389, saturation: 1 },
    ],
    selected: 2,
  },
};

/** A stop without saturation is white. */
export const ToWhite: Story = {
  args: {
    stops: [
      { position: 0, hue: 0.5139, saturation: 1 },
      { position: 0.55, hue: 0.625, saturation: 1 },
      { position: 1, hue: 0.625, saturation: 0 },
    ],
    selected: 2,
  },
};
