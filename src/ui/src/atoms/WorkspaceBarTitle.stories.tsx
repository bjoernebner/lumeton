import type { Meta, StoryObj } from '@storybook/react-vite';
import { TypeSymbol } from './TypeSymbol';
import { WorkspaceBarTitle } from './WorkspaceBarTitle';

const meta = {
  title: 'Atoms/Layout/WorkspaceBarTitle',
  component: WorkspaceBarTitle,
  args: { kind: 'effect', name: 'Color Chase' },
  decorators: [
    (Story) => (
      <div style={{ width: 200, padding: 8, background: 'var(--ui-panel)', display: 'flex' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof WorkspaceBarTitle>;
export default meta;
type Story = StoryObj<typeof meta>;

export const KindAndName: Story = {};

export const LongName: Story = { args: { name: 'Color Chase over the whole stage' } };

export const NameOnly: Story = { args: { kind: undefined, name: 'log' } };

/** The name leads to `assign`. */
export const NameLink: Story = {
  args: {
    kind: 'group',
    name: 'Back Dim',
    nameLink: { title: 'Open Back Dim in assign', onOpen: () => {} },
  },
};

/** With the number that tells it from an effect of the same name. */
export const SymbolAndNumber: Story = {
  args: { name: 'Pulse', number: 2, symbol: <TypeSymbol type="dim" /> },
};
