import type { DropStretch } from './contentDrop';
import { CLIP_TOP } from './layout';

/** Shows the beats that the clip of a dragged effect would take. */
export function DropGhost({
  stretch,
  beatPx,
  height,
}: {
  stretch: DropStretch;
  beatPx: number;
  height: number;
}) {
  return (
    <div
      className="clip-drop-ghost"
      style={{
        left: stretch.start * beatPx,
        top: CLIP_TOP,
        width: stretch.length * beatPx,
        height,
      }}
      aria-hidden
    />
  );
}
