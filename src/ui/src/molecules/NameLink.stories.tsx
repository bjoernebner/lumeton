import type { Meta, StoryObj } from '@storybook/react-vite';
import { SettingRow } from '../atoms/SettingRow';
import { TypeSymbol } from '../atoms/TypeSymbol';
import { NameLink } from './NameLink';

const meta = {
  title: 'Molecules/Controls/NameLink',
  component: NameLink,
  decorators: [
    (Story) => (
      <div style={{ width: 272, background: 'var(--ui-panel)' }}>
        <SettingRow label="plays">
          <TypeSymbol type="dim" />
          <Story />
        </SettingRow>
      </div>
    ),
  ],
  args: { name: 'Wave', title: 'Open Wave in effect', onOpen: () => {} },
} satisfies Meta<typeof NameLink>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The effect of a clip. */
export const Default: Story = {};

export const WithNumber: Story = {
  args: { name: 'Back Dim', number: 2, title: 'Open Back Dim in assign' },
};
