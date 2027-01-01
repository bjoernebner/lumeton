import type { Meta, StoryObj } from '@storybook/react-vite';
import { SegmentedControl } from '../atoms/SegmentedControl';
import { WorkspaceBarTitle } from '../atoms/WorkspaceBarTitle';
import { WorkspaceBar } from './WorkspaceBar';

const meta = {
  title: 'Molecules/Layout/WorkspaceBar',
  component: WorkspaceBar,
  decorators: [
    (Story) => (
      <div style={{ width: 272, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
  args: { children: <WorkspaceBarTitle name="effects" /> },
} satisfies Meta<typeof WorkspaceBar>;
export default meta;
type Story = StoryObj<typeof meta>;

const choice = (options: readonly string[], selected: string) => (
  <SegmentedControl
    ariaLabel="Mode"
    options={options.map((value) => ({ value, label: value }))}
    selected={selected}
    onSelect={() => {}}
  />
);

export const BrowserDock: Story = {
  args: {
    dock: { side: 'left', label: 'browser', onFold: () => {} },
    children: <WorkspaceBarTitle name="browse" />,
    end: choice(['factory', 'user', 'show'], 'show'),
  },
};

export const InspectorDock: Story = {
  args: {
    children: <WorkspaceBarTitle kind="clip" />,
    dock: { side: 'right', label: 'inspector', onFold: () => {} },
  },
};

export const Graph: Story = {
  args: { children: <WorkspaceBarTitle kind="effect" name="Color Chase" /> },
};
