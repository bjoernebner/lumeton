import { useRef } from 'react';
import { useElementSize } from '../../hooks/useElementSize';
import { Arrangement } from '../arrangement/Arrangement';
import { Mixer } from '../mixer/Mixer';
import { Performance } from '../performance/Performance';
import type { ProgramView } from '../performance/performGeometry';
import { Tour } from '../tour/Tour';
import { useProgramTrackWindow } from './useProgramTrackWindow';

/**
 * Arrange and Perform: the timeline or the pads, the mixer and the field. Both use the same track window, so
 * the columns keep their places when the view changes.
 */
export function ProgramWorkspace({ view }: { view: ProgramView }) {
  const mainRef = useRef<HTMLElement>(null);
  const size = useElementSize(mainRef);
  const columns = useProgramTrackWindow(size.width);
  return (
    <main
      ref={mainRef}
      className={`workspace workspace-${view}`}
      aria-label={view === 'arrange' ? 'Arrange' : 'Perform'}
    >
      {view === 'arrange' ? (
        <Arrangement columnsWidth={columns.width} />
      ) : (
        <Performance columns={columns} />
      )}
      <Mixer view={view} columns={columns} />
      {view === 'perform' ? <Tour /> : null}
    </main>
  );
}
