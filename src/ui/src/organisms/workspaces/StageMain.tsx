import { useRef, type ReactNode } from 'react';
import { SplitHandle } from '../../atoms/SplitHandle';
import { SIDE_LIST_PX } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';

/** Per press of an arrow key. */
const KEY_STEP_PX = 16;

/**
 * The layout of `monitor`, `patch` and `assign`: the bar, the list, the stage and `below` under both. All
 * share the width of the list; a double-click on its edge resets it.
 */
export function StageMain({
  label,
  bar,
  beside,
  below,
  children,
}: {
  /** For screen readers. */
  label: string;
  bar: ReactNode;
  beside?: ReactNode;
  below?: ReactNode;
  children: ReactNode;
}) {
  return (
    <main className="workspace workspace-stage" aria-label={label}>
      {bar}
      <div className="workspace-stage-body">
        {beside ? <SideList>{beside}</SideList> : null}
        <div className="workspace-stage-main">{children}</div>
      </div>
      {below}
    </main>
  );
}

function SideList({ children }: { children: ReactNode }) {
  const width = useUiStore((s) => s.sideListPx);
  const setWidth = useUiStore((s) => s.setSideListPx);
  const grip = useRef<{ x: number; px: number } | null>(null);
  return (
    <>
      <div className="side-list" style={{ flexBasis: width, width }}>
        {children}
      </div>
      <SplitHandle
        orientation="upright"
        value={width}
        min={SIDE_LIST_PX.min}
        max={SIDE_LIST_PX.max}
        step={KEY_STEP_PX}
        ariaLabel="Width of the list"
        onResize={setWidth}
        onDragStart={(e) => {
          grip.current = { x: e.clientX, px: width };
        }}
        onDrag={(e) => {
          const held = grip.current;
          if (held) setWidth(held.px + e.clientX - held.x);
        }}
        onReset={() => setWidth(SIDE_LIST_PX.standard)}
      />
    </>
  );
}
