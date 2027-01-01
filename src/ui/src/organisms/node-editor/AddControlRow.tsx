import { useRef, type RefObject } from 'react';
import { Button } from '../../atoms/Button';
import { CycleGlyph } from '../../atoms/CycleGlyph';
import { KnobGlyph } from '../../atoms/KnobGlyph';
import { ContextMenu } from '../../molecules/ContextMenu';
import type { PaletteControlKind } from '../../protocol/wireTypes';
import { kindWord } from '../../show/catalog/pins';
import { isCycleKind } from '../../show/effectGraph';
import type { Point } from './nodeEditorGeometry';

/** In px. */
const MENU_GAP = 6;

/** `percent` or `phase, step` */
function kindGives(kind: PaletteControlKind): string {
  const [only] = kind.results;
  if (kind.results.length === 1 && only) return kindWord(only.kind);
  return kind.results.map((result) => result.label).join(', ');
}

/**
 * The row `+ control` with its menu of kinds. A kind for which the effect has no room is disabled and says
 * why.
 */
export function AddControlRow({
  kinds,
  blockedBy,
  railRef,
  menu,
  onMenu: setMenu,
  onAdd,
}: {
  kinds: readonly PaletteControlKind[];
  /** The reason, or null if it fits. */
  blockedBy: (kind: PaletteControlKind) => string | null;
  railRef: RefObject<HTMLDivElement | null>;
  /** Null while closed. */
  menu: Point | null;
  onMenu: (menu: Point | null) => void;
  onAdd: (kind: PaletteControlKind) => void;
}) {
  const rowRef = useRef<HTMLDivElement>(null);
  const reasons = kinds.map(blockedBy);
  const noneFits = reasons.every((reason) => reason !== null);
  return (
    <div className="graph-rail-add" ref={rowRef}>
      <Button
        className="graph-rail-add-row"
        title={noneFits ? (reasons[0] ?? undefined) : undefined}
        expanded={menu !== null}
        disabled={noneFits}
        onClick={() => {
          if (menu) {
            setMenu(null);
            return;
          }
          const row = rowRef.current?.getBoundingClientRect();
          const rail = railRef.current?.getBoundingClientRect();
          if (row && rail) setMenu({ x: rail.right + MENU_GAP, y: row.top });
        }}
      >
        + control
      </Button>
      {menu ? (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          items={kinds.map((kind, index) => {
            const reason = reasons[index] ?? null;
            return {
              label: kind.label,
              icon: isCycleKind(kind.kind) ? <CycleGlyph /> : <KnobGlyph />,
              detail: kindGives(kind),
              title: reason ?? kind.description,
              disabled: reason !== null,
              onSelect: () => onAdd(kind),
            };
          })}
          onClose={() => setMenu(null)}
        />
      ) : null}
    </div>
  );
}
