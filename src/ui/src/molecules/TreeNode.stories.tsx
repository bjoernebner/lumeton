import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { BrowserRow } from './BrowserRow';
import { TreeNode } from './TreeNode';

const meta = {
  title: 'Molecules/Lists/TreeNode',
  component: TreeNode,
  args: {
    row: <BrowserRow label="Slow Wave" onSelect={() => {}} />,
  },
  decorators: [
    (Story) => (
      <div style={{ width: 220, background: 'var(--ui-panel)', padding: 4 }}>
        <ul className="tree-list">
          <Story />
        </ul>
      </div>
    ),
  ],
} satisfies Meta<typeof TreeNode>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The name lines up with those that have an arrow. */
export const Leaf: Story = {};

function ExpandableNode() {
  const [expanded, setExpanded] = useState(true);
  return (
    <TreeNode
      row={<BrowserRow label="Ballads" onSelect={() => {}} />}
      expanded={expanded}
      onToggle={() => setExpanded((open) => !open)}
      toggleLabel="folder"
    >
      <ul className="tree-list tree-list--nested">
        <TreeNode row={<BrowserRow label="Slow Wave" onSelect={() => {}} />} />
        <TreeNode row={<BrowserRow label="Warm Fade" onSelect={() => {}} />} />
      </ul>
    </TreeNode>
  );
}

/** A folder of the user library. */
export const Expandable: Story = { render: () => <ExpandableNode /> };

/** For a long list that only renders the visible rows. */
export const FlatRows: Story = {
  render: () => (
    <>
      <TreeNode
        row={<BrowserRow label="Robe" onSelect={() => {}} />}
        expanded
        onToggle={() => {}}
        toggleLabel="manufacturer"
      />
      <TreeNode
        depth={1}
        row={<BrowserRow label="Robin LEDBeam 100" onSelect={() => {}} />}
        expanded
        onToggle={() => {}}
        toggleLabel="device"
      />
      <TreeNode depth={2} row={<BrowserRow label="14ch" onSelect={() => {}} />} />
    </>
  ),
};
