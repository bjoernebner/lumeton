import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { hoverFirstButton, tabFocus } from '../../.storybook/play';
import { KEY_COMMANDS } from '../lib/keyCommands';
import { Button } from './Button';
import { CurveGlyph } from './CurveGlyph';

const PLAY = (
  <svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
    <path d="M3 1.5v11l9-5.5L3 1.5z" />
  </svg>
);

const PAUSE = (
  <svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
    <rect x="2" y="2" width="3.5" height="10" rx="0.5" />
    <rect x="8.5" y="2" width="3.5" height="10" rx="0.5" />
  </svg>
);

const meta = {
  title: 'Atoms/Controls/Button',
  component: Button,
  parameters: { layout: 'centered' },
  args: {
    look: 'text',
    title: 'Fit the graph to the view',
    onClick: () => {},
    children: 'fit',
  },
} satisfies Meta<typeof Button>;
export default meta;
type Story = StoryObj<typeof meta>;

/** An action as a small word. */
export const Text: Story = {};

/** Stays pressed. */
export const TextLatched: Story = {
  render: function Render() {
    const [held, setHeld] = useState(true);
    return (
      <Button
        look="text"
        title="Holds channel 6 at 255"
        pressed={held}
        onClick={() => setHeld((on) => !on)}
      >
        6
      </Button>
    );
  },
};

/** A key of the transport. */
export const Icon: Story = {
  args: { look: 'icon', title: 'Play', children: PLAY },
};

/** Pressed. */
export const IconLatched: Story = {
  args: { look: 'icon', title: 'Pause', pressed: true, children: PAUSE },
};

/** In the head of a list or a section. */
export const Tiny: Story = {
  args: { look: 'tiny', title: 'New effect', children: '+' },
};

/** At the right end of the field it acts on. */
export const FieldKey: Story = {
  args: { look: 'field', title: 'Follow a curve', children: <CurveGlyph /> },
};

export const FieldKeyOn: Story = {
  args: { look: 'field', title: 'Hold one value', pressed: true, children: <CurveGlyph /> },
};

/** The tooltip says why. */
export const Disabled: Story = {
  args: { disabled: true, title: 'Stop playback first', children: 'Import to Show' },
};

/** With the shortcut in the tooltip. */
export const WithTooltip: Story = {
  args: { look: 'icon', title: 'Play', shortcut: KEY_COMMANDS.playPause, children: PLAY },
  play: hoverFirstButton,
};

/** Keyboard focus (Tab) shows the focus ring. */
export const Focused: Story = {
  play: tabFocus,
};
