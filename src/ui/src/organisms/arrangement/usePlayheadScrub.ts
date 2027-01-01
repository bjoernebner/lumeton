import { useState, type PointerEvent, type RefObject } from 'react';
import { snapToGrid } from '../../lib/grid';
import { commands } from '../../state/commands';
import { lockStopsDrag } from '../../state/lock';

/**
 * Moves the playhead by dragging. Only starts on the ruler (`data-seek`), and never while locked, because the
 * playhead changes the light.
 */
export function usePlayheadScrub(scrollRef: RefObject<HTMLDivElement | null>, beatPx: number) {
  const [scrubbing, setScrubbing] = useState(false);
  const scrubTo = (clientX: number) => {
    const el = scrollRef.current;
    if (!el) return;
    const x = clientX - el.getBoundingClientRect().left + el.scrollLeft;
    commands.setPlayhead(snapToGrid(Math.max(0, x / beatPx)));
  };
  const end = () => setScrubbing(false);
  return {
    scrubbing,
    handlers: {
      onPointerDown: (e: PointerEvent<HTMLElement>) => {
        // The middle button and touch pan the view.
        if (e.button !== 0) return;
        if (!(e.target as HTMLElement).closest('[data-seek]')) return;
        if (lockStopsDrag()) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        setScrubbing(true);
        scrubTo(e.clientX);
      },
      onPointerMove: (e: PointerEvent<HTMLElement>) => {
        if (scrubbing && e.currentTarget.hasPointerCapture(e.pointerId)) scrubTo(e.clientX);
      },
      onPointerUp: end,
      onPointerCancel: end,
    },
  };
}
