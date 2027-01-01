import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { DisclosureButton } from './DisclosureButton';
import { DisclosureChevron } from '../atoms/DisclosureChevron';
import { FoldChevron } from '../atoms/FoldChevron';

const meta = {
  title: 'Molecules/Controls/DisclosureButton',
  component: DisclosureButton,
  parameters: { layout: 'centered' },
  args: {
    expanded: true,
    onToggle: () => {},
    className: 'tree-node-expand',
    title: 'Collapse folder',
    children: null,
  },
  render: function Render(args) {
    const [open, setOpen] = useState(args.expanded);
    return (
      <DisclosureButton {...args} expanded={open} onToggle={() => setOpen((v) => !v)}>
        <FoldChevron direction={open ? 'down' : 'right'} />
      </DisclosureButton>
    );
  },
} satisfies Meta<typeof DisclosureButton>;
export default meta;
type Story = StoryObj<typeof meta>;

/** In the Browser. */
export const TreeRow: Story = {};

/** On a track, where it shows the curves of its clips. */
export const TrackHeaderPad: Story = {
  args: {
    className: 'track-fold',
    label: 'Fold',
    title: 'Fold track',
  },
  render: function Render(args) {
    const [open, setOpen] = useState(args.expanded);
    return (
      <DisclosureButton {...args} expanded={open} onToggle={() => setOpen((v) => !v)}>
        <DisclosureChevron open={open} />
      </DisclosureButton>
    );
  },
};
