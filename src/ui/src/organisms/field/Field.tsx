import { useCallback, useMemo, useRef, useState } from 'react';
import { SplitHandle } from '../../atoms/SplitHandle';
import { useElementSize } from '../../hooks/useElementSize';
import { clamp } from '../../lib/clamp';
import { SCROLLBAR_W } from '../../lib/rowGeometry';
import { FIELD_PX, shownFieldContent, type Workspace } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { CurveField } from '../curve-field/CurveField';
import { DmxMapPanel } from '../dmx/DmxMapPanel';
import { AssignField } from '../group/AssignField';
import { LogField } from '../log/LogField';
import { mixerHeight } from '../mixer/layout';
import { padsHeight } from '../performance/layout';

const KEY_STEP_PX = 30;

/** What Arrange and Perform keep when the field grows. In Perform the row for new clips counts too. */
const LEAST_GRID_ROWS = 3;
const DIVIDER_PX = 1;
/** For all other workspaces. */
const LEAST_MAIN_PX = 200;

/** In `monitor` the mixer below the stage counts too. */
function leastMainPx(workspace: Workspace, mixerFull: boolean): number {
  if (workspace === 'arrange' || workspace === 'perform')
    return padsHeight(LEAST_GRID_ROWS) + SCROLLBAR_W + mixerHeight(mixerFull);
  return workspace === 'monitor' ? LEAST_MAIN_PX + mixerHeight(mixerFull) : LEAST_MAIN_PX;
}

/**
 * The field below the main view, which shows one content at a time. Its height is the same in every
 * workspace, but never takes more than the main view can spare.
 */
export function Field() {
  const workspace = useUiStore((s) => s.workspace);
  const content = useUiStore(shownFieldContent);
  const fieldPx = useUiStore((s) => s.fieldPx);
  const setFieldPx = useUiStore((s) => s.setFieldPx);
  const mixerFull = useUiStore((s) => s.mixerFull);
  // For measuring the room of main view and field together.
  const [column, setColumn] = useState<HTMLElement | null>(null);
  const columnRef = useMemo(() => ({ current: column }), [column]);
  const columnPx = useElementSize(columnRef).height;
  const findColumn = useCallback((node: HTMLElement | null) => {
    if (node) setColumn(node.parentElement);
  }, []);
  const grip = useRef<{ y: number; px: number } | null>(null);
  if (content === null) return null;
  const mostPx = Math.max(FIELD_PX.min, columnPx - DIVIDER_PX - leastMainPx(workspace, mixerFull));
  const height = Math.min(fieldPx, mostPx);
  const resize = (px: number) => setFieldPx(clamp(px, FIELD_PX.min, mostPx));
  return (
    <>
      <SplitHandle
        value={height}
        min={FIELD_PX.min}
        max={mostPx}
        step={KEY_STEP_PX}
        ariaLabel="Height of the field"
        onResize={resize}
        onDragStart={(e) => {
          grip.current = { y: e.clientY, px: height };
        }}
        onDrag={(e) => {
          const held = grip.current;
          if (held) resize(held.px + held.y - e.clientY);
        }}
        onReset={() => setFieldPx(FIELD_PX.standard)}
      />
      <section ref={findColumn} className="field" aria-label="Field" style={{ height }}>
        {content === 'curves' && (workspace === 'arrange' || workspace === 'perform') ? (
          <CurveField view={workspace} />
        ) : content === 'dmx' && workspace === 'patch' ? (
          <DmxMapPanel />
        ) : content === 'holds' && workspace === 'assign' ? (
          <AssignField />
        ) : (
          <LogField />
        )}
      </section>
    </>
  );
}
