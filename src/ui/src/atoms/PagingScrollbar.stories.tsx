import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { PagingScrollbar } from './PagingScrollbar';

const meta = {
  title: 'Atoms/Layout/PagingScrollbar',
  component: PagingScrollbar,
  parameters: { layout: 'padded' },
  render: function Render(args) {
    const [start, setStart] = useState(args.start);
    return (
      <div style={{ background: 'var(--ui-panel)', display: 'inline-block' }}>
        <PagingScrollbar {...args} start={start} onMove={setStart} />
      </div>
    );
  },
} satisfies Meta<typeof PagingScrollbar>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Pad rows 1 to 4 of 12. */
export const Rows: Story = {
  args: {
    orientation: 'upright',
    start: 0,
    size: 4,
    count: 12,
    placePx: 32,
    ariaLabel: 'Pad rows in view',
    onMove: () => {},
  },
};

/** Tracks 1 to 5 of 8. */
export const Tracks: Story = {
  args: {
    ...Rows.args,
    orientation: 'across',
    size: 5,
    count: 8,
    placePx: 144,
    ariaLabel: 'Tracks in view',
  },
};

/** Without a thumb. */
export const AllFit: Story = { args: { ...Rows.args, size: 12 } };
