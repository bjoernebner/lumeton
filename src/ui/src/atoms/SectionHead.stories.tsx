import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button } from './Button';
import { SectionHead } from './SectionHead';

const meta = {
  title: 'Atoms/Layout/SectionHead',
  component: SectionHead,
  decorators: [
    (Story) => (
      <div style={{ width: 272, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof SectionHead>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Plain: Story = {
  args: { children: 'placement' },
};

export const WithKeys: Story = {
  args: {
    children: 'stops',
    keys: (
      <>
        <Button look="tiny" title="Remove stop" onClick={() => {}}>
          -
        </Button>
        <Button look="tiny" title="Add stop" onClick={() => {}}>
          +
        </Button>
      </>
    ),
  },
};
