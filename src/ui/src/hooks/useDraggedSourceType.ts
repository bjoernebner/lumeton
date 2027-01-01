import { useEffect, useState } from 'react';
import { draggedSourceType } from '../lib/clipContentDrag';

/**
 * The type of the effect being dragged anywhere in the app, or null, so every track can show whether it takes
 * it.
 */
export function useDraggedSourceType(): ReturnType<typeof draggedSourceType> {
  const [type, setType] = useState<ReturnType<typeof draggedSourceType>>(null);
  useEffect(() => {
    // The window gets the event after the source has set its data.
    const start = (e: DragEvent) => {
      if (e.dataTransfer) setType(draggedSourceType({ dataTransfer: e.dataTransfer }));
    };
    const end = () => setType(null);
    window.addEventListener('dragstart', start);
    window.addEventListener('dragend', end);
    window.addEventListener('drop', end);
    return () => {
      window.removeEventListener('dragstart', start);
      window.removeEventListener('dragend', end);
      window.removeEventListener('drop', end);
    };
  }, []);
  return type;
}
