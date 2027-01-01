import { useRef } from 'react';
import { clamp } from '../../lib/clamp';
import { ROW_H, UNFOLDED_ROWS } from '../../lib/rowGeometry';
import { useUiStore } from '../../state/uiStore';

/**
 * The lower edge of an unfolded track. Dragging changes the height in whole rows, a double-click resets it.
 */
export function TrackHeightGrip({ trackId, rows }: { trackId: string; rows: number }) {
  const setRows = useUiStore((s) => s.setUnfoldedTrackRows);
  const grip = useRef<{ y: number; rows: number } | null>(null);
  const resize = (next: number) => setRows(trackId, next === UNFOLDED_ROWS.standard ? null : next);
  return (
    <div
      className="track-height-grip"
      role="separator"
      aria-orientation="horizontal"
      aria-label="Track height in rows"
      aria-valuenow={rows}
      aria-valuemin={UNFOLDED_ROWS.min}
      aria-valuemax={UNFOLDED_ROWS.max}
      // Without this the press would start the drag of the track head.
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        e.currentTarget.setPointerCapture(e.pointerId);
        grip.current = { y: e.clientY, rows };
      }}
      onPointerMove={(e) => {
        const held = grip.current;
        if (!held || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
        const next = clamp(
          held.rows + Math.round((e.clientY - held.y) / ROW_H),
          UNFOLDED_ROWS.min,
          UNFOLDED_ROWS.max,
        );
        if (next !== rows) resize(next);
      }}
      onPointerUp={() => {
        grip.current = null;
      }}
      onPointerCancel={() => {
        grip.current = null;
      }}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => {
        e.stopPropagation();
        resize(UNFOLDED_ROWS.standard);
      }}
    />
  );
}
