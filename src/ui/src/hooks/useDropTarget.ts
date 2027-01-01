import { useState, type DragEvent } from 'react';

/**
 * A drop zone. Put `handlers` on the element; `over` is true while an accepted drag is above it. `dropEffect`
 * sets the cursor.
 */
export function useDropTarget(
  accepts: (e: DragEvent) => boolean,
  onDrop: (e: DragEvent) => void,
  dropEffect: 'copy' | 'move' = 'copy',
) {
  const [over, setOver] = useState(false);
  return {
    over,
    handlers: {
      onDragEnter: (e: DragEvent) => {
        if (!accepts(e)) return;
        e.preventDefault();
        setOver(true);
      },
      onDragOver: (e: DragEvent) => {
        if (!accepts(e)) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = dropEffect;
        setOver(true);
      },
      onDragLeave: (e: DragEvent) => {
        if (e.currentTarget.contains(e.relatedTarget as Node)) return;
        setOver(false);
      },
      onDrop: (e: DragEvent) => {
        setOver(false);
        if (!accepts(e)) return;
        e.preventDefault();
        onDrop(e);
      },
    },
  };
}
