import { useState, type PointerEvent } from 'react';
import { Tooltip } from '../../atoms/Tooltip';
import { draggedFade, fadeReadout, type FadeSide } from '../../lib/clipFade';
import type { Clip } from '../../protocol/wireTypes';
import { lockStopsDrag } from '../../state/lock';
import type { PlotSize } from './CurveDisplay';

/** To each side of the edge of a fade. */
const GRIP_REACH_PX = 6;
const GRIP_HALF_W = 5;
/** Its tip ends on the line of 100 %. */
const GRIP_H = 10;

interface FadeDrag {
  pointerId: number;
  side: FadeSide;
  originX: number;
  draft: Clip;
  /** Follows the pointer. */
  readoutAt: DOMRect | null;
}

/** The fades of a clip over its curve, with a grip on each. The grip reaches over the whole height. */
export function CurveFades({
  clip,
  size: { width, height, beatPx },
  pad,
  onChange,
}: {
  clip: Clip;
  size: PlotSize;
  /** The room above and below the range. */
  pad: number;
  /** After a grip was released. */
  onChange: (clip: Clip) => void;
}) {
  const [drag, setDrag] = useState<FadeDrag | null>(null);
  const shown = drag?.draft ?? clip;
  const fadeInX = shown.fadeIn * beatPx;
  const fadeOutX = width - shown.fadeOut * beatPx;

  const begin = (e: PointerEvent<HTMLElement>, side: FadeSide) => {
    // While locked nothing can be dragged.
    if (e.button !== 0 || lockStopsDrag()) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDrag({ pointerId: e.pointerId, side, originX: e.clientX, draft: clip, readoutAt: null });
  };
  const draftAt = (current: FadeDrag, e: PointerEvent<HTMLElement>) =>
    draggedFade(clip, current.side, (e.clientX - current.originX) / beatPx);
  const move = (e: PointerEvent<HTMLElement>) => {
    if (!drag || drag.pointerId !== e.pointerId) return;
    const { top } = e.currentTarget.getBoundingClientRect();
    setDrag({
      ...drag,
      draft: draftAt(drag, e),
      readoutAt: new DOMRect(e.clientX - GRIP_HALF_W, top, 2 * GRIP_HALF_W, 2 * GRIP_HALF_W),
    });
  };
  // Computed again, because the last move may not have rendered.
  const end = (e: PointerEvent<HTMLElement>) => {
    if (!drag || drag.pointerId !== e.pointerId) return;
    const draft = draftAt(drag, e);
    setDrag(null);
    if (draft.fadeIn !== clip.fadeIn || draft.fadeOut !== clip.fadeOut) onChange(draft);
  };
  const grip = (side: FadeSide, x: number) => (
    <FadeGrip
      side={side}
      x={x}
      width={width}
      onPointerDown={(e) => begin(e, side)}
      onPointerMove={move}
      onPointerUp={end}
      onPointerCancel={end}
    />
  );

  return (
    <>
      <svg className="curve-display-marks" width={width} height={height} aria-hidden>
        {shown.fadeIn > 0 ? (
          <path className="curve-display-fade" d={`M0 ${pad} H${fadeInX} L0 ${height - pad} Z`} />
        ) : null}
        {shown.fadeOut > 0 ? (
          <path
            className="curve-display-fade"
            d={`M${fadeOutX} ${pad} H${width} V${height - pad} Z`}
          />
        ) : null}
      </svg>
      {grip('fadeIn', fadeInX)}
      {grip('fadeOut', fadeOutX)}
      {drag?.readoutAt ? (
        <Tooltip anchor={drag.readoutAt} text={fadeReadout(drag.draft, drag.side)} />
      ) : null}
    </>
  );
}

/** A strip over the whole height around the edge of the fade. Without a fade it stays inside the display. */
function FadeGrip({
  side,
  x,
  width,
  ...handlers
}: {
  side: FadeSide;
  /** The edge of the fade in pixels. */
  x: number;
  width: number;
  onPointerDown: (e: PointerEvent<HTMLElement>) => void;
  onPointerMove: (e: PointerEvent<HTMLElement>) => void;
  onPointerUp: (e: PointerEvent<HTMLElement>) => void;
  onPointerCancel: (e: PointerEvent<HTMLElement>) => void;
}) {
  const left = Math.min(width - 2 * GRIP_REACH_PX, Math.max(0, x - GRIP_REACH_PX));
  const drawn = Math.min(width - GRIP_HALF_W, Math.max(GRIP_HALF_W, x)) - left;
  return (
    <div
      className="curve-display-grip"
      style={{ left, width: 2 * GRIP_REACH_PX }}
      title={side === 'fadeIn' ? 'Fade in' : 'Fade out'}
      {...handlers}
    >
      <svg width={2 * GRIP_REACH_PX} height={GRIP_H} aria-hidden>
        <path
          d={`M${drawn - GRIP_HALF_W} 0 H${drawn + GRIP_HALF_W} V4 L${drawn} ${GRIP_H} L${drawn - GRIP_HALF_W} 4 Z`}
        />
      </svg>
    </div>
  );
}
