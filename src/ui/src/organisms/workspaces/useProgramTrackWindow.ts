import { useEffect, useLayoutEffect, useRef } from 'react';
import { windowStartShowing } from '../../lib/movingWindow';
import { trackPlaces } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { useActiveProgram } from '../../state/useShowViews';
import { columnsWidth, trackWindow, type TrackWindow } from '../performance/performGeometry';

/**
 * The visible tracks of the active program for a view of `width` px, shared by Perform and the mixer. After a
 * new group the window moves on so that the ghost track stays visible. A switch to a program or show with
 * more tracks does not move it.
 */
export function useProgramTrackWindow(width: number): TrackWindow {
  const { id: programId, tracks } = useActiveProgram();
  const trackStart = useUiStore((s) => s.trackWindowStart);
  const setTrackWindowColumns = useUiStore((s) => s.setTrackWindowColumns);
  const setTrackStart = useUiStore((s) => s.setTrackWindowStart);
  const columns = trackWindow(trackStart, columnsWidth(width), trackPlaces(tracks.length));
  useLayoutEffect(() => setTrackWindowColumns(columns.size), [columns.size, setTrackWindowColumns]);
  const counted = useRef({ programId, tracks: tracks.length });
  useEffect(() => {
    const grew = programId === counted.current.programId && tracks.length > counted.current.tracks;
    counted.current = { programId, tracks: tracks.length };
    if (!grew) return;
    const start = windowStartShowing(columns.start, columns.size, tracks.length);
    if (start !== columns.start) setTrackStart(start);
  }, [programId, tracks.length, columns.start, columns.size, setTrackStart]);
  return columns;
}
