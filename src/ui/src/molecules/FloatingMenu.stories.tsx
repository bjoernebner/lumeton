import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ownFrame } from '../../.storybook/ownFrame';
import { Button } from '../atoms/Button';
import { MenuItem } from '../atoms/MenuItem';
import { FloatingMenu } from './FloatingMenu';

const meta = {
  title: 'Molecules/Menus/FloatingMenu',
  component: FloatingMenu,
  parameters: { layout: 'fullscreen', ...ownFrame(240) },
  args: {
    x: 180,
    y: 72,
    className: 'context-menu',
    onClose: () => {},
    children: null,
  },
} satisfies Meta<typeof FloatingMenu>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Escape or a press outside closes it. */
export const Default: Story = {
  render: function Render(args) {
    const [open, setOpen] = useState(true);
    return (
      <div style={{ height: '100vh', background: 'var(--ui-panel-deep)' }}>
        <div style={{ padding: 16 }}>
          <Button look="text" title="Opens the menu again" onClick={() => setOpen(true)}>
            Open
          </Button>
        </div>
        {open ? (
          <FloatingMenu {...args} onClose={() => setOpen(false)}>
            <MenuItem onSelect={() => setOpen(false)}>Rename</MenuItem>
            <MenuItem onSelect={() => setOpen(false)}>Duplicate</MenuItem>
          </FloatingMenu>
        ) : null}
      </div>
    );
  },
};
