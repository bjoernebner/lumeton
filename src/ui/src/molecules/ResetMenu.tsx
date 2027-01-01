import { useState, type ReactNode } from 'react';
import { ContextMenu } from './ContextMenu';

/**
 * Adds a right-click menu with `Reset` to a value in the Inspector. The entry shows the gesture that does the
 * same, if there is one, and is disabled while there is nothing to reset.
 */
export function ResetMenu({
  onReset,
  atStandard,
  gesture,
  children,
}: {
  onReset: () => void;
  atStandard: boolean;
  gesture?: 'double-click';
  children: ReactNode;
}) {
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  return (
    <span
      className="reset-menu"
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        setMenuAt({ x: e.clientX, y: e.clientY });
      }}
    >
      {children}
      {menuAt ? (
        <ContextMenu
          x={menuAt.x}
          y={menuAt.y}
          items={[
            {
              label: 'Reset',
              ...(gesture === 'double-click' ? { detail: 'Double-click' } : {}),
              onSelect: onReset,
              disabled: atStandard,
            },
          ]}
          onClose={() => setMenuAt(null)}
        />
      ) : null}
    </span>
  );
}
