import { useState } from 'react';
import { MenuItem } from '../../atoms/MenuItem';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { MenuRule } from '../../atoms/MenuRule';
import { FloatingMenu } from '../../molecules/FloatingMenu';
import type { Capability } from '../../protocol/wireTypes';
import { sceneSettings } from '../../show/sceneSettings';

const MAX_DMX = 255;

/** The values for a field of the scene table: a typed byte, `Empty`, or a setting of the capability. */
export function SceneValueMenu({
  x,
  y,
  capability,
  onPick,
  onClose,
}: {
  x: number;
  y: number;
  capability: Capability | null;
  onPick: (value: number | null) => void;
  onClose: () => void;
}) {
  const [typed, setTyped] = useState('');
  if (!capability) return null;
  const from = 0;
  const to = MAX_DMX;
  const pick = (value: number | null) => {
    onPick(value);
    onClose();
  };
  const choices = sceneSettings(capability);
  return (
    <FloatingMenu x={x} y={y} className="context-menu" ariaLabel="Values" onClose={onClose}>
      <input
        className="value-field menu-input"
        value={typed}
        placeholder={`${from} to ${to}`}
        aria-label={`DMX value, ${from} to ${to}`}
        inputMode="numeric"
        autoFocus
        onChange={(e) => setTyped(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') return;
          e.stopPropagation();
          const value = Number.parseInt(typed, 10);
          if (e.key === 'Enter' && !Number.isNaN(value)) {
            pick(Math.min(to, Math.max(from, value)));
          }
        }}
      />
      <MenuItem onSelect={() => pick(null)}>Empty</MenuItem>
      {choices.length > 0 ? <MenuRule /> : null}
      {choices.map(({ index, name, number, sends }) => (
        <MenuItem key={index} detail={String(sends)} onSelect={() => pick(sends)}>
          <NameWithSuffix name={name} number={number} />
        </MenuItem>
      ))}
    </FloatingMenu>
  );
}
