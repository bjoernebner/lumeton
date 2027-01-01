import { memo } from 'react';
import { BeatGrid } from '../../atoms/BeatGrid';
import { SelectInput } from '../../molecules/SelectInput';
import type { Clip, Group } from '../../protocol/wireTypes';
import type { TempoMap } from '../../show/tempoMap';
import { useUiStore } from '../../state/uiStore';
import { CURVE_PAD_PX } from '../../lib/automationPath';
import { AutomationCurveEditor } from './AutomationCurveEditor';
import { useCurvedLanes } from '../track/useCurvedLanes';

/** The clip block must not react to events on the curve. */
const KEEP_POINTER = {
  onPointerDown: (e: { stopPropagation: () => void }) => e.stopPropagation(),
  onClick: (e: { stopPropagation: () => void }) => e.stopPropagation(),
  onDoubleClick: (e: { stopPropagation: () => void }) => e.stopPropagation(),
};

/**
 * The key after the name that picks the curve to show. It moves with the name, so it stays visible on a long
 * clip. Nothing if no value follows a curve.
 */
export const ClipBlockLaneKey = memo(function ClipBlockLaneKey({
  trackId,
  clip,
  group,
}: {
  trackId: string;
  clip: Clip;
  group: Group;
}) {
  const chooseLane = useUiStore((s) => s.chooseLane);
  const select = useUiStore((s) => s.select);
  const { curved, shown } = useCurvedLanes(clip, group);
  const { name } = clip;
  if (!shown) return null;
  return (
    <span className="clip-block-lane-key" {...KEEP_POINTER}>
      <SelectInput
        form="key"
        ariaLabel={`Curve shown in ${name}`}
        value={shown.id}
        options={curved.map((lane) => ({
          value: lane.id,
          label: lane.name,
          number: lane.number,
        }))}
        onChange={(laneId) => {
          chooseLane(clip.id, laneId);
          select({ kind: 'clip', trackId, clipId: clip.id });
        }}
      />
    </span>
  );
});

/** The chosen curve in an unfolded clip block, on the grid of the program. */
export const ClipBlockCurve = memo(function ClipBlockCurve({
  trackId,
  clip,
  group,
  start,
  beatPx,
  map,
  top,
  height,
  overridden,
  selected,
}: {
  trackId: string;
  clip: Clip;
  group: Group;
  /** In beats of the program. */
  start: number;
  beatPx: number;
  map: TempoMap;
  /** Below the name. */
  top: number;
  height: number;
  overridden: boolean;
  selected: boolean;
}) {
  const select = useUiStore((s) => s.select);
  const { shown } = useCurvedLanes(clip, group);
  return (
    <div
      className="clip-block-curve"
      style={{ top, height }}
      {...KEEP_POINTER}
      // Without a curve the block takes the double-click.
      onDoubleClick={shown ? KEEP_POINTER.onDoubleClick : undefined}
      onPointerDownCapture={() => select({ kind: 'clip', trackId, clipId: clip.id })}
    >
      {/* From the start of the program, so the lines match those of the lane. */}
      <BeatGrid width={clip.length * beatPx} beatPx={beatPx} map={map} startBeat={start} strong />
      {shown && (
        <AutomationCurveEditor
          lane={shown}
          trackId={trackId}
          clip={clip}
          trackColor={group.color}
          beatPx={beatPx}
          height={height}
          pad={CURVE_PAD_PX}
          selected={selected}
          overridden={overridden}
        />
      )}
    </div>
  );
});
