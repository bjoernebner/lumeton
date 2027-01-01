import { beatShift } from '../../lib/grid';
import { onPixel } from '../../lib/onPixel';
import { useLiveStore } from '../../state/connectedStores';

/** The playhead. A second, fainter line marks where a waiting seek will land. */
export function Playhead({ beatPx }: { beatPx: number }) {
  // Rounded like the scroll in `useFollowPlayhead`, or the line trembles while the lanes follow it.
  const left = useLiveStore((s) => onPixel(s.playhead * beatPx));
  const jumpBeat = useLiveStore((s) => s.jumpBeat);
  return (
    <>
      {jumpBeat !== null && (
        <div className="playhead-jump" style={{ transform: beatShift(jumpBeat, beatPx) }} />
      )}
      <div className="playhead" style={{ transform: `translateX(${left}px)` }} />
    </>
  );
}
