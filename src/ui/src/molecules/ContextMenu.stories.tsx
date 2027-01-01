import type { AccentColor } from '../protocol/wireTypes';
import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ownFrame } from '../../.storybook/ownFrame';
import { fn } from 'storybook/test';
import { EDIT_KEYS } from '../lib/keyCommands';
import { ContextMenu } from './ContextMenu';

const items = [
  { label: 'Rename', onSelect: () => {} },
  { label: 'Duplicate', shortcut: EDIT_KEYS.duplicate, onSelect: () => {} },
  { label: 'Export to Library', disabled: true, onSelect: () => {} },
  { label: 'Delete', deletes: true, shortcut: EDIT_KEYS.delete, onSelect: () => {} },
];

const meta = {
  title: 'Molecules/Menus/ContextMenu',
  component: ContextMenu,
  parameters: { layout: 'fullscreen', ...ownFrame(380) },
  args: { x: 24, y: 24, items, onClose: fn() },
  decorators: [
    (Story) => (
      <div style={{ height: 360, background: 'var(--ui-panel-deep)' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof ContextMenu>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** The menu of a group. */
export const WithColorGrid: Story = {
  render: function Render() {
    const [color, setColor] = useState<AccentColor>('blue');
    return (
      <ContextMenu
        x={24}
        y={24}
        items={items}
        color={{ value: color, onPick: setColor }}
        onClose={fn()}
      />
    );
  },
};

/** The menu of a zone in use: Delete is disabled, with the reason below. */
export const WithNote: Story = {
  args: {
    items: [
      { label: 'Rename', onSelect: fn() },
      {
        label: 'Delete',
        deletes: true,
        disabled: true,
        title: 'Used by Back Dim',
        note: 'Used by Back Dim',
        onSelect: fn(),
      },
    ],
  },
};

export const WithChecks: Story = {
  args: {
    items: [
      { label: 'Red', checked: true, onSelect: fn() },
      { label: 'Green', checked: true, onSelect: fn() },
      { label: 'Blue', checked: true, onSelect: fn() },
      { label: 'White', checked: false, onSelect: fn() },
    ],
  },
};

/** The DMX modes of an imported file, whose names end in `…` when they are long. */
export const WithHeading: Story = {
  args: {
    heading: 'Showtec@Goliath@Initial_upload_commissioned_by_Showtec.gdtf',
    items: [
      { label: 'Mode 1 Compressed Pro', detail: '14ch', onSelect: fn() },
      {
        label: 'Mode 2 Normal with all pixels, dimmer curve and maintenance',
        detail: '23ch',
        onSelect: fn(),
      },
    ],
  },
};
