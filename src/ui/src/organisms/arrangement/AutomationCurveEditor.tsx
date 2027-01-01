import { useState } from 'react';
import { automationPath } from '../../lib/automationPath';
import { cx } from '../../lib/cx';
import { moveKeys } from '../../lib/curveKeys';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import type { AccentColor, AutomationKey, Clip } from '../../protocol/wireTypes';
import {
  clipLaneKeys,
  fittedLaneValue,
  laneValueText,
  type ClipCurveLane,
} from '../../show/clipCurves';
import { commands } from '../../state/commands';
import type { CurveSpot } from '../../state/uiSlices/curvesSlice';
import { useUiStore } from '../../state/uiStore';
import { accentColorCss } from '../../theme/colorPalette';
import { CurveKeyValueField } from './CurveKeyValueField';
import { curveGroundMenuItems, curveKeyMenuItems } from './curveMenuItems';
import { curvePlot, pointIn, type CurvePlot } from './curvePlot';
import { ShapeMenu } from './ShapeMenu';
import { frameBox, useCurveGesture, type BeatStretch } from './useCurveGesture';

const NO_KEYS: readonly number[] = [];

/** Square, because circles stand for lamps. */
const BREAKPOINT_PX = 8;

type CurvePopup = { kind: 'value'; keyIndex: number } | ({ kind: 'shapes' } & BeatStretch);

function curveLine(
  lane: ClipCurveLane,
  keys: readonly AutomationKey<number>[],
  { width, pointOf, yOf }: CurvePlot,
): string | null {
  const { min, max } = lane.range;
  return automationPath(
    keys,
    keys.map(pointOf),
    width,
    lane.reading === 'hue'
      ? { valueY: yOf, circle: max - min }
      : lane.logScale
        ? { valueY: yOf }
        : undefined,
  );
}

/**
 * The curve of one lane of a clip, in an unfolded clip block and in the curve field. It is drawn as the
 * engine plays it, including keys outside of the clip. For the pointer see `useCurveGesture`; a double-click
 * adds a key or edits the value of one.
 */
export function AutomationCurveEditor({
  lane,
  trackId,
  clip,
  trackColor,
  beatPx,
  height,
  pad,
  selected,
  overridden,
}: {
  lane: ClipCurveLane;
  trackId: string;
  clip: Clip;
  trackColor: AccentColor;
  beatPx: number;
  height: number;
  /** Room above and below the range, so keys at its ends are not cut off. */
  pad: number;
  selected: boolean;
  /** A perform clip plays on the track instead. */
  overridden: boolean;
}) {
  const spot: CurveSpot = { trackId, clipId: clip.id, laneId: lane.id };
  const isHere = (other: CurveSpot | null) =>
    other?.trackId === trackId && other.clipId === clip.id && other.laneId === lane.id;
  const pickedKeys = useUiStore((s) =>
    s.selectedKeys && isHere(s.selectedKeys) ? s.selectedKeys.indexes : NO_KEYS,
  );
  const markBeat = useUiStore((s) =>
    s.pasteMark && isHere(s.pasteMark) ? s.pasteMark.clipBeat : null,
  );
  const selectKeys = useUiStore((s) => s.selectKeys);
  const setPasteMark = useUiStore((s) => s.setPasteMark);
  const [popup, setPopup] = useState<CurvePopup | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; items: ContextMenuItem[] } | null>(null);
  const [hoverIndex, setHoverIndex] = useState<number | null>(null);

  const plot = curvePlot(lane, clip, { beatPx, height, pad });
  const { width, pointOf } = plot;
  const keys = clipLaneKeys(clip, lane);
  /** The keys between the offset and the end of the clip. */
  const shownKeys = keys
    .map((key, index) => ({ ...key, index }))
    .filter((key) => key.beat >= clip.offset && key.beat <= clip.offset + clip.length);
  const { gesture, moves, pressGround, pressKey, handlers } = useCurveGesture({
    spot,
    lane,
    plot,
    keys,
    shownKeys,
    pickedKeys,
    onStretch: (stretch) => setPopup({ kind: 'shapes', ...stretch }),
  });

  const editValue = (keyIndex: number) => {
    selectKeys({ ...spot, indexes: [keyIndex] });
    setPopup({ kind: 'value', keyIndex });
  };

  const drawnKeys = moves.length > 0 ? moveKeys(keys, moves).keys : keys;
  const line = curveLine(lane, drawnKeys, plot);
  const active = lane.active && drawnKeys.length > 0;
  const stroke = active && !overridden ? accentColorCss(trackColor) : 'var(--ui-ink-faint)';
  const stretch = gesture?.kind === 'stretch' ? gesture : popup?.kind === 'shapes' ? popup : null;
  const frame = gesture?.kind === 'frame' && gesture.moving ? gesture : null;
  const valueKey = popup?.kind === 'value' ? keys[popup.keyIndex] : undefined;
  const tipKey =
    gesture?.kind === 'move'
      ? moves.find((move) => move.index === gesture.keyIndex)
      : hoverIndex === null
        ? undefined
        : keys[hoverIndex];

  return (
    <div
      className={cx('automation-lane', selected && 'selected', !lane.active && 'disabled')}
      style={{ left: 0, width, height }}
      onContextMenu={(e) => {
        // Must not reach the timeline, where it would delete the clip.
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      <svg
        className="automation-lane-hit"
        width={width}
        height={height}
        {...handlers}
        onPointerDown={(e) => {
          if (e.button === 0) setPopup(null);
          pressGround(e);
        }}
        onContextMenu={(e) => {
          const clipBeat = plot.clipBeatAt(pointIn(e.currentTarget, e).x);
          setPasteMark({ ...spot, clipBeat });
          setMenu({ x: e.clientX, y: e.clientY, items: curveGroundMenuItems(spot, clipBeat) });
        }}
        onDoubleClick={(e) => {
          if (e.shiftKey || popup?.kind === 'value') return;
          e.stopPropagation();
          const { beat, value } = plot.keyAt(pointIn(e.currentTarget, e));
          // The keys of a stepped lane hold.
          const segment = lane.stepped ? 'hold' : 'linear';
          commands.addAutomationKeyframe(trackId, clip.id, lane.id, beat, value, segment);
        }}
      >
        <rect
          x={0}
          y={0}
          width={width}
          height={height}
          fill="color-mix(in srgb, var(--ui-panel-deep) 18%, transparent)"
        />
        {stretch && (
          <rect
            x={plot.xOf(Math.min(stretch.a, stretch.b))}
            y={0}
            width={Math.abs(stretch.b - stretch.a) * beatPx}
            height={height}
            fill="color-mix(in srgb, var(--ui-ink) 22%, transparent)"
          />
        )}
        {line && (
          // Its own picture, because it cuts off the keys outside of the clip.
          <svg x={0} width={width} height={height} pointerEvents="none">
            <path d={line} fill="none" stroke={stroke} strokeWidth={2.25} />
          </svg>
        )}
        {markBeat !== null && (
          <line
            className="automation-paste-mark"
            x1={markBeat * beatPx}
            y1={0}
            x2={markBeat * beatPx}
            y2={height}
          />
        )}
        {frame && <rect className="automation-frame" {...frameBox(frame.from, frame.to)} />}
        {shownKeys.map((key) => {
          // The index stays that of the stored keys, even while a drag draws them in another order.
          const keyIndex = key.index;
          const at = pointOf(moves.find((move) => move.index === keyIndex) ?? key);
          const picked = pickedKeys.includes(keyIndex);
          return (
            <rect
              key={keyIndex}
              x={at.x - BREAKPOINT_PX / 2}
              y={at.y - BREAKPOINT_PX / 2}
              width={BREAKPOINT_PX}
              height={BREAKPOINT_PX}
              fill={picked ? stroke : 'var(--ui-ink)'}
              stroke={picked ? 'var(--ui-ink)' : 'none'}
              strokeWidth={1}
              style={{ cursor: 'grab' }}
              onPointerEnter={() => setHoverIndex(keyIndex)}
              onPointerLeave={() => setHoverIndex((now) => (now === keyIndex ? null : now))}
              onContextMenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                if (!picked) selectKeys({ ...spot, indexes: [keyIndex] });
                if (popup?.kind === 'value') setPopup(null);
                const items = curveKeyMenuItems({
                  spot,
                  keyIndex,
                  outSegment: key.outSegment,
                  stepped: lane.stepped,
                  pickedKeys: picked ? pickedKeys : [keyIndex],
                  editValue: () => editValue(keyIndex),
                });
                setMenu({ x: e.clientX, y: e.clientY, items });
              }}
              onDoubleClick={(e) => {
                e.preventDefault();
                e.stopPropagation();
                editValue(keyIndex);
              }}
              onPointerDown={(e) => {
                // While a value is being typed, the press goes to the background, which closes the field.
                if (e.button !== 0 || e.shiftKey || popup?.kind === 'value') return;
                e.stopPropagation();
                e.preventDefault();
                setPopup(null);
                pressKey(e, keyIndex);
              }}
            />
          );
        })}
      </svg>
      {tipKey && !valueKey && (
        <div
          className="automation-key-value-tip mono"
          style={{ left: plot.xOf(tipKey.beat), top: Math.max(2, plot.yOf(tipKey.value) - 18) }}
        >
          {laneValueText(lane, tipKey.value)}
        </div>
      )}
      {popup?.kind === 'value' && valueKey && (
        <CurveKeyValueField
          lane={lane}
          value={valueKey.value}
          at={pointOf(valueKey)}
          onChange={(value) =>
            commands.moveAutomationKeys(trackId, clip.id, lane.id, [
              { index: popup.keyIndex, beat: valueKey.beat, value: fittedLaneValue(lane, value) },
            ])
          }
          onClose={() => setPopup(null)}
        />
      )}
      {popup?.kind === 'shapes' && !lane.stepped && (
        <ShapeMenu
          left={plot.xOf((popup.a + popup.b) / 2)}
          onInsert={(shape) =>
            commands.insertAutomationShape(trackId, clip.id, lane, popup.a, popup.b, shape)
          }
          onClose={() => setPopup(null)}
        />
      )}
      {menu && (
        <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => setMenu(null)} />
      )}
    </div>
  );
}
