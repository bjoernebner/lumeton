import type { Meta, StoryObj } from '@storybook/react-vite';
import { tabFocus } from '../../.storybook/play';
import { EDIT_KEYS } from '../lib/keyCommands';
import { MenuItem } from './MenuItem';
import { TypeSymbol } from './TypeSymbol';

const meta = {
  title: 'Atoms/Menus/MenuItem',
  component: MenuItem,
  parameters: { layout: 'centered' },
  args: { children: 'Duplicate', onSelect: () => {} },
  decorators: [
    (Story) => (
      <div className="context-menu" style={{ width: 200 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof MenuItem>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const WithShortcut: Story = {
  args: { shortcut: EDIT_KEYS.duplicate },
};

/** What a kind of Control gives. */
export const WithDetail: Story = {
  args: { children: 'beat cycle', detail: 'phase, step' },
};

export const Disabled: Story = {
  args: { disabled: true },
};

/** Keyboard focus (Tab) shows the focus ring. */
export const Focused: Story = {
  play: tabFocus,
};

export const Checked: Story = {
  args: {
    role: 'menuitemcheckbox',
    checked: true,
    children: (
      <span className="context-menu-entry">
        <TypeSymbol type="dim" decorative />
        dim
        <span className="filter-menu-check">✓</span>
      </span>
    ),
  },
};
