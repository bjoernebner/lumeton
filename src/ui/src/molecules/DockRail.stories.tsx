import type { Meta, StoryObj } from '@storybook/react-vite';
import { DockRail } from './DockRail';

const meta = {
  title: 'Molecules/Layout/DockRail',
  component: DockRail,
  args: { side: 'left', name: 'browser', onOpen: () => {} },
  decorators: [
    (Story) => (
      <div style={{ display: 'flex', width: 28, height: 320, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof DockRail>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Browser: Story = {};

export const Inspector: Story = { args: { side: 'right', name: 'inspector' } };
