import { useState, type DragEvent } from 'react';

/** The new index of a row dropped into `gap`. Gaps are counted before the move. */
export function indexAfterMove(from: number, gap: number): number {
  return from >= 0 && from < gap ? gap - 1 : gap;
}

/**
 * Sorting a list by dragging. Put `list` on the list, `row(index)` on each row and `handle(...)` on its grip.
 * The gap under the pointer is marked with `drop-before` on the row below, or `drop-after` on the last row.
 */
export function useSortableList({
  count,
  accepts,
  onDrop,
}: {
  count: number;
  /** The drop effect for a drag with these data types, or null to ignore it. */
  accepts: (types: readonly string[]) => 'move' | 'copy' | null;
  onDrop: (e: DragEvent, gap: number) => void;
}) {
  const [gap, setGap] = useState<number | null>(null);
  const clear = () => setGap(null);

  /** Returns whether the list accepts the drag. */
  const take = (e: DragEvent): boolean => {
    const effect = accepts(Array.from(e.dataTransfer.types));
    if (!effect) return false;
    e.preventDefault();
    e.dataTransfer.dropEffect = effect;
    return true;
  };
  const gapAt = (e: DragEvent, index: number) => {
    const rect = e.currentTarget.getBoundingClientRect();
    return e.clientY > rect.top + rect.height / 2 ? index + 1 : index;
  };

  return {
    rowClass: (index: number) => {
      if (gap === index) return 'drop-before';
      if (gap === count && index === count - 1) return 'drop-after';
      return null;
    },
    row: (index: number) => ({
      onDragOver: (e: DragEvent) => {
        if (take(e)) setGap(gapAt(e, index));
      },
      onDrop: (e: DragEvent) => {
        if (!take(e)) return;
        e.stopPropagation();
        clear();
        onDrop(e, gapAt(e, index));
      },
    }),
    list: {
      onDragOver: (e: DragEvent) => {
        if (take(e) && count === 0) setGap(0);
      },
      onDragLeave: (e: DragEvent) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node)) clear();
      },
      onDrop: (e: DragEvent) => {
        if (!take(e)) return;
        clear();
        onDrop(e, gap ?? count);
      },
    },
    /** `setData` fills the payload of the drag. */
    handle: (setData: (data: DataTransfer) => void) => ({
      draggable: true,
      onDragStart: (e: DragEvent) => {
        setData(e.dataTransfer);
        e.dataTransfer.effectAllowed = 'move';
      },
      onDragEnd: clear,
    }),
  };
}
