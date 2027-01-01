import type { Meta, StoryObj } from '@storybook/react-vite';
import { SettingHint } from './SettingHint';

const meta = {
  title: 'Atoms/Layout/SettingHint',
  component: SettingHint,
  decorators: [
    (Story) => (
      <div style={{ width: 272, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof SettingHint>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Under the address of a fixture. */
export const PatchProblem: Story = {
  args: { children: 'Shares channels from 1.12 with 2 RGBW PAR.' },
};
