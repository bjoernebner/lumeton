import { useLayoutEffect, useRef, useState } from 'react';
import { observeSize } from '../../hooks/observeSize';
import { mapColumns } from './dmxMapLayout';

/** 0 until the grid is measured, so the map is not drawn in a single column first. */
export function useMapColumns() {
  const gridRef = useRef<HTMLDivElement>(null);
  const [columns, setColumns] = useState(0);
  useLayoutEffect(() => {
    const grid = gridRef.current;
    if (!grid) return;
    const sync = () => setColumns(mapColumns(grid.clientWidth));
    sync();
    return observeSize([grid], sync);
  }, []);
  return { gridRef, columns };
}
