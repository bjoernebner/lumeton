import type { Meta, StoryObj } from '@storybook/react-vite';
import { BankFrameOutline } from './BankFrameOutline';

const meta = {
  title: 'Atoms/Layout/BankFrameOutline',
  component: BankFrameOutline,
  parameters: { layout: 'padded' },
  render: (args) => (
    <div
      style={{
        position: 'relative',
        width: 600,
        height: 200,
        background: 'var(--ui-panel)',
      }}
    >
      <BankFrameOutline {...args} />
    </div>
  ),
} satisfies Meta<typeof BankFrameOutline>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Four columns of 144px and four rows of 32px, under a head line of 64px. */
export const OverPads: Story = { args: { left: 0, top: 64, width: 576, height: 128 } };

/** In the track scrollbar. */
export const InTheBar: Story = { args: { left: 96, top: 0, width: 384, height: 12 } };
