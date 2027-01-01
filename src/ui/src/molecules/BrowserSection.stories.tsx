import type { Meta, StoryObj } from '@storybook/react-vite';
import { TypeSymbol } from '../atoms/TypeSymbol';
import { BrowserRow } from './BrowserRow';
import { BrowserSection } from './BrowserSection';

const rows = (...names: string[]) => (
  <ul className="tree-list">
    {names.map((name) => (
      <li key={name}>
        <BrowserRow label={name} onSelect={() => {}} />
      </li>
    ))}
  </ul>
);

const meta = {
  title: 'Molecules/Lists/BrowserSection',
  component: BrowserSection,
  parameters: { layout: 'padded' },
  decorators: [
    (Story) => (
      <div style={{ width: 216 }}>
        <Story />
      </div>
    ),
  ],
  args: {
    name: 'stages',
    open: true,
    onToggle: () => {},
    children: rows('Club Stage', 'Pub Stage'),
  },
} satisfies Meta<typeof BrowserSection>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Where nothing can be added. */
export const WithoutAdd: Story = {};

export const WithAdd: Story = {
  args: {
    name: 'effects',
    children: rows('Color Chase', 'Pulse', 'Wave'),
    add: {
      title: 'New effect',
      action: {
        items: [
          { label: 'Dim', icon: <TypeSymbol type="dim" />, onSelect: () => {} },
          { label: 'Color', icon: <TypeSymbol type="color" />, onSelect: () => {} },
        ],
      },
    },
  },
};

/** The tooltip says why. */
export const AddBlocked: Story = {
  args: {
    name: 'groups',
    children: rows('Front Dim', 'Back Dim', 'Back Color'),
    add: {
      title: 'New group',
      action: { add: () => {} },
      blockedBy: 'A show has at most 64 groups',
    },
  },
};

export const Folded: Story = { args: { open: false } };
