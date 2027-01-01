import type { ReactNode } from 'react';
import { Button } from '../atoms/Button';
import type { KeyCommand } from '../lib/keyCommands';

/** The Mute, Solo and Blind keys of a track. */
export function ChannelPad({
  pressed,
  onToggle,
  label,
  title,
  shortcut,
  disabled = false,
  children,
}: {
  pressed: boolean;
  onToggle: () => void;
  label: string;
  title?: string;
  shortcut?: KeyCommand;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <Button
      className="channel-pad"
      pressed={pressed}
      label={label}
      title={title ?? `${label} ${pressed ? 'on' : 'off'}`}
      shortcut={shortcut}
      disabled={disabled}
      onClick={onToggle}
    >
      {children}
    </Button>
  );
}
