import type { Meta, StoryObj } from '@storybook/react-vite';
import type { TempoMapSegment } from '../protocol/wireTypes';
import type { TempoMap } from '../show/tempoMap';
import { BeatGrid } from './BeatGrid';

function segment(
  beat: number,
  bar: number,
  meterNumerator: number,
  meterDenominator = 4,
): TempoMapSegment {
  return {
    beat,
    seconds: beat / 2,
    bar,
    barBeat: beat,
    bpm: 120,
    meterNumerator,
    meterDenominator,
  };
}

const FOUR_FOUR: TempoMap = [segment(0, 1, 4)];

const meta = {
  title: 'Atoms/Layout/BeatGrid',
  component: BeatGrid,
  parameters: { layout: 'padded' },
  decorators: [
    (Story) => (
      <div
        style={{
          position: 'relative',
          height: 48,
          background: 'var(--ui-panel)',
          overflow: 'hidden',
        }}
      >
        <Story />
      </div>
    ),
  ],
  args: {
    width: 320,
    beatPx: 24,
    map: FOUR_FOUR,
  },
} satisfies Meta<typeof BeatGrid>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Bars, beats and quarter beats behind a lane, one bar stronger than its beats. */
export const Default: Story = {};

/** Zoomed out: the finest lines go. */
export const Dense: Story = {
  args: { beatPx: 12, width: 320 },
};

/** Bars of three beats. */
export const TripleMeter: Story = {
  args: { map: [segment(0, 1, 3)], width: 320 },
};

/** A 5/4 bar in 4/4 from beat 8 on, back to 4/4 at beat 13. */
export const MeterMarkers: Story = {
  args: { map: [segment(0, 1, 4), segment(8, 3, 5), segment(13, 4, 4)], width: 480 },
};

/** Bars of 3.5 beats: in every second bar the beats fall in the middle of a program beat. */
export const OddEighths: Story = {
  args: { map: [segment(0, 1, 7, 8)], width: 480 },
};

/** Behind a curve. */
export const Strong: Story = {
  args: { strong: true },
};
