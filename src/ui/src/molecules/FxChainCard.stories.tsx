import type { Meta, StoryObj } from '@storybook/react-vite';
import { chainValue } from '../lib/fxChainLabels';
import { FxChainCard } from './FxChainCard';

const meta = {
  title: 'Molecules/Layout/FxChainCard',
  component: FxChainCard,
  parameters: { layout: 'centered' },
  // As wide as in the Inspector.
  decorators: [
    (Story) => (
      <div style={{ width: 256 }}>
        <Story />
      </div>
    ),
  ],
  args: {
    kind: 'track',
    name: 'Heads Dim',
    accent: '#60a7ff',
    sub: 'Heads Low',
    rows: [
      {
        kind: 'pairs',
        left: { key: 'mode', value: 'override', moved: true, word: true },
      },
      {
        kind: 'pairs',
        left: { key: 'speed', value: '2x', moved: true },
        right: { key: 'scale', value: '125%', moved: true },
      },
      { kind: 'pairs', left: { key: 'blend', value: '100%', moved: false } },
    ],
    value: chainValue({ kind: 'dim', dim: 0.45 }),
    gauge: { kind: 'dim', dim: 0.45 },
    title: 'Select clip Heads Low',
    onClick: () => {},
  },
} satisfies Meta<typeof FxChainCard>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Values that are not neutral stand out. */
export const Track: Story = { args: { tag: 'pad' } };

/** With the value the effect gives before the value after the blend. */
export const Fading: Story = {
  args: {
    name: 'Front Dim',
    accent: '#f3a504',
    sub: 'Pump 1/4',
    rows: [
      { kind: 'pairs', left: { key: 'mode', value: 'override', moved: true, word: true } },
      {
        kind: 'pairs',
        left: { key: 'speed', value: '1x', moved: false },
        right: { key: 'scale', value: '100%', moved: false },
      },
      { kind: 'pairNote', left: { key: 'blend', value: '50%', moved: true }, note: 'fade in' },
    ],
    value: chainValue({ kind: 'dim', dim: 0.26 }),
    before: '52%',
    gauge: { kind: 'dim', dim: 0.26 },
  },
};

/** In percent of red, green and blue. */
export const Color: Story = {
  args: {
    name: 'Back Color',
    accent: '#ff7f73',
    sub: 'Cyan over Magenta',
    value: chainValue({ kind: 'color', r: 0.96, g: 0, b: 1 }),
    gauge: { kind: 'color', r: 0.96, g: 0, b: 1 },
  },
};

/** Pan and tilt in percent; the dot stops at the edge. */
export const Motion: Story = {
  args: {
    name: 'Heads Motion',
    accent: '#06ead2',
    sub: 'Sweep',
    value: chainValue({ kind: 'motion', pan: 0.5, tilt: 1.2 }),
    gauge: { kind: 'motion', pan: 0.5, tilt: 1.2 },
  },
};

/** With the DMX byte and the scene, without knobs or fader. */
export const Scene: Story = {
  args: {
    name: 'Heads Look',
    accent: '#fe74c1',
    sub: 'Beam',
    rows: [
      { kind: 'pairs', left: { key: 'scene', value: 'Beam 2', moved: true, word: true } },
      { kind: 'empty' },
      { kind: 'empty' },
    ],
    value: chainValue({ kind: 'channel', value: 14 / 255 }),
    gauge: { kind: 'channel', value: 14 / 255 },
  },
};

/** A track that adds nothing, with the reason. */
export const Off: Story = {
  args: { kind: 'off', name: 'Center Spot', accent: '#e2c804', sub: 'no clip at this point' },
};

/** The start value of a Dim. */
export const Base: Story = {
  args: {
    kind: 'base',
    name: 'start',
    accent: undefined,
    rows: undefined,
    value: chainValue({ kind: 'dim', dim: 0 }),
    gauge: { kind: 'dim', dim: 0 },
    onClick: undefined,
  },
};

export const Master: Story = {
  args: {
    kind: 'master',
    name: 'master',
    accent: undefined,
    sub: undefined,
    rows: [
      { kind: 'empty' },
      {
        kind: 'pairs',
        left: { key: 'speed', value: '2x', moved: true },
        right: { key: 'hue', value: '0°', moved: false },
      },
      { kind: 'keyEnd', pair: { key: 'master dim', value: '67%', moved: true } },
    ],
    value: chainValue({ kind: 'dim', dim: 0.3 }),
    gauge: { kind: 'dim', dim: 0.3 },
    onClick: undefined,
  },
};

/** The end of the chain with its channels and bytes. */
export const Output: Story = {
  args: {
    kind: 'output',
    name: 'output',
    accent: undefined,
    sub: 'ch 409',
    rows: [
      { kind: 'line', content: 'held by the check', tone: 'note' },
      { kind: 'empty' },
      {
        kind: 'line',
        content: (
          <span className="fx-chain-byte">
            <span className="fx-chain-byte-label">DMX</span>163
          </span>
        ),
        tone: 'bytes',
      },
    ],
    value: chainValue({ kind: 'dim', dim: 0.64 }),
    gauge: { kind: 'dim', dim: 0.64 },
    title: 'What goes out on DMX',
    onClick: undefined,
  },
};
