import type { PointerEvent } from 'react';
import { useHeldDraft } from '../../state/useHeldDraft';
import { holdsCommandKey } from '../../lib/commandKey';
import { draggedFade, FADE_GRIP_PX, withFittedFades, type FadeSide } from '../../lib/clipFade';
import { DRAG_THRESHOLD_PX } from '../../lib/dragThreshold';
import { QUARTER_BEAT } from '../../lib/grid';
import type { ArrangedClip } from '../../protocol/wireTypes';
import { uuid } from '../../show/blank';
import { timelineSnap, type TempoMap } from '../../show/tempoMap';
import { clipEnd } from '../../show/trackClips';
import { commands } from '../../state/commands';
import { lockStopsDrag } from '../../state/lock';

/** The place, an edge or a fade. */
export type ClipDragPart = 'body' | 'start' | 'end' | FadeSide;

interface ClipDrag {
  pointerId: number;
  part: ClipDragPart;
  originX: number;
  stored: ArrangedClip;
  draft: ArrangedClip;
  moved: boolean;
  /** With Ctrl the clip stays and a copy lands at the draft. */
  copies: boolean;
  /** The dragged fade and the place of its readout. */
  fade: { side: FadeSide; readoutAt: DOMRect } | null;
}

/**
 * The clip after dragging `part` by `delta` beats, with the edge snapped by `snap`. An edge stops at the
 * start of the program and at a quarter beat of length; the fades shrink with the clip. The content stays at
 * its beat of the program, also when the clip then starts before it.
 */
function draggedClip(
  stored: ArrangedClip,
  part: ClipDragPart,
  delta: number,
  snap: (beat: number) => number,
): ArrangedClip {
  const { clip } = stored;
  const end = clipEnd(stored);
  switch (part) {
    case 'body':
      return { ...stored, start: Math.max(0, snap(stored.start + delta)) };
    case 'fadeIn':
    case 'fadeOut':
      return { ...stored, clip: draggedFade(clip, part, delta) };
    case 'end': {
      const length = Math.max(QUARTER_BEAT, snap(end + delta) - stored.start);
      return { ...stored, clip: withFittedFades({ ...clip, length }, 'fadeOut') };
    }
    case 'start': {
      const start = Math.max(0, Math.min(end - QUARTER_BEAT, snap(stored.start + delta)));
      const offset = clip.offset + start - stored.start;
      const trimmed = withFittedFades({ ...clip, length: end - start }, 'fadeIn');
      return { start, clip: { ...trimmed, offset } };
    }
  }
}

const isChanged = (a: ArrangedClip, b: ArrangedClip) =>
  a.start !== b.start ||
  a.clip.length !== b.clip.length ||
  a.clip.fadeIn !== b.clip.fadeIn ||
  a.clip.fadeOut !== b.clip.fadeOut;

/**
 * Dragging a clip: the body moves it, an edge trims it, a grip changes the fade. It snaps to the finest
 * visible grid line, with Alt to the quarter beat; Ctrl copies the clip. Nothing is sent before the release.
 */
export function useClipDrag({
  trackId,
  beatPx,
  map,
  selectClip,
}: {
  trackId: string;
  beatPx: number;
  map: TempoMap;
  selectClip: (clipId: string) => void;
}) {
  const { draft: drag, held, setDraft: setDrag, hold } = useHeldDraft<ClipDrag>();

  const begin = (e: PointerEvent<HTMLElement>, stored: ArrangedClip, part: ClipDragPart) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    selectClip(stored.clip.id);
    setDrag({
      pointerId: e.pointerId,
      part,
      originX: e.clientX,
      stored,
      draft: stored,
      moved: false,
      copies: false,
      fade: null,
    });
  };

  /** Null while the pointer has not moved far enough. */
  const draftAt = (current: ClipDrag, e: PointerEvent<HTMLElement>): ArrangedClip | null => {
    const dx = e.clientX - current.originX;
    if (!current.moved && Math.abs(dx) < DRAG_THRESHOLD_PX) return null;
    const snap = timelineSnap(map, beatPx, e.altKey);
    return draggedClip(current.stored, current.part, dx / beatPx, snap);
  };

  const move = (e: PointerEvent<HTMLElement>) => {
    if (held || drag?.pointerId !== e.pointerId) return;
    const draft = draftAt(drag, e);
    if (!draft) return;
    // While locked nothing moves, because it would jump back on release.
    if (!drag.moved && lockStopsDrag()) {
      setDrag(null);
      return;
    }
    const { part } = drag;
    const { top, height } = e.currentTarget.getBoundingClientRect();
    const readoutAt = new DOMRect(e.clientX - FADE_GRIP_PX / 2, top, FADE_GRIP_PX, height);
    setDrag({
      ...drag,
      draft,
      moved: true,
      copies: part === 'body' && holdsCommandKey(e),
      fade: part === 'fadeIn' || part === 'fadeOut' ? { side: part, readoutAt } : null,
    });
  };

  // Computed again, because the last move may not have rendered.
  const end = (e: PointerEvent<HTMLElement>) => {
    if (held || drag?.pointerId !== e.pointerId) return;
    const { stored, part } = drag;
    const draft = draftAt(drag, e) ?? stored;
    if (!isChanged(draft, stored)) {
      setDrag(null);
      return;
    }
    const copies = part === 'body' && holdsCommandKey(e);
    const drop = hold({ ...drag, draft, copies, fade: null });
    if (copies) {
      const copy = { ...structuredClone(draft.clip), id: uuid() };
      commands.placeClip(trackId, { start: draft.start, clip: copy }, drop);
      selectClip(copy.id);
    } else {
      commands.placeClip(trackId, draft, drop);
    }
  };

  return {
    drag,
    begin,
    handlers: { onPointerMove: move, onPointerUp: end, onPointerCancel: end },
  };
}
