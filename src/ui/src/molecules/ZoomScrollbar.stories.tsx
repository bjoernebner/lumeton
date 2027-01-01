import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ZoomScrollbar } from './ZoomScrollbar';

const PROGRAM_BEATS = 256;

const meta = {
  title: 'Molecules/Layout/ZoomScrollbar',
  component: ZoomScrollbar,
  parameters: { layout: 'padded' },
  args: {
    width: 640,
    firstBeat: 64,
    shownBeats: 48,
    length: PROGRAM_BEATS,
    onScrollTo: () => {},
    onShow: () => {},
    onShowWhole: () => {},
  },
  render: function Render(args) {
    const [shown, setShown] = useState({ first: args.firstBeat, beats: args.shownBeats });
    return (
      <ZoomScrollbar
        {...args}
        firstBeat={shown.first}
        shownBeats={shown.beats}
        onScrollTo={(first) => setShown({ ...shown, first })}
        onShow={(first, last) => setShown({ first, beats: last - first })}
        onShowWhole={() => setShown({ first: 0, beats: args.length })}
      />
    );
  },
} satisfies Meta<typeof ZoomScrollbar>;
export default meta;
type Story = StoryObj<typeof meta>;

export const PartOfTheProgram: Story = {};

export const WholeProgram: Story = { args: { firstBeat: 0, shownBeats: PROGRAM_BEATS } };

/** The thumb keeps room for its two ends. */
export const ZoomedIn: Story = { args: { shownBeats: 1 } };
