import { clampWindowStart, windowStartShowing } from '../../lib/movingWindow';
import { toggled } from '../../lib/toggled';
import { ARRANGEMENT_ZOOM, clampZoomPct } from '../../lib/viewZoom';
import { activeProgram } from '../../show/showLookup';
import { connectedStores } from '../connectedStores';
import { trackOfSelection, type Selection } from '../selection';
import { trackPlaces } from '../uiLayout';
import type { UiSlice, UiState } from '../uiStore';

/** In beats, because the zoom may change. */
interface ArrangementView {
  readonly showId: string;
  readonly programId: string;
  /** At the left edge. */
  readonly firstBeat: number;
  /** Includes the room that scrolling has added. */
  readonly timelineBeats: number;
  /** In pixels. */
  readonly scrollTop: number;
}

export interface ProgramSlice {
  /** The first visible track in the pads and the mixer strips. */
  trackWindowStart: number;
  /** As last measured, so that selecting a track moves the window only as far as needed. */
  trackWindowColumns: number;
  /** The first visible pad row. */
  padWindowStart: number;
  /** All other tracks are folded. */
  unfoldedTrackIds: ReadonlySet<string>;
  /** By track id; other tracks have `UNFOLDED_ROWS.standard`. */
  unfoldedTrackRows: Readonly<Record<string, number>>;
  /** Where Arrange was when it was left. */
  arrangementView: ArrangementView | null;
  /** A clip for Arrange to scroll to (`revealClip`). */
  revealedClipId: string | null;
  /** Scrolling by hand suspends `followPlayhead` until the next Play. */
  followSuspended: boolean;

  setTrackWindowStart: (start: number) => void;
  setTrackWindowColumns: (columns: number) => void;
  setPadWindowStart: (start: number) => void;
  toggleTrackFolded: (trackId: string) => void;
  foldAllTracks: () => void;
  unfoldAllTracks: (trackIds: readonly string[]) => void;
  /** Null resets the height. */
  setUnfoldedTrackRows: (trackId: string, rows: number | null) => void;
  leaveArrangement: (view: ArrangementView) => void;
  /** Arrange clears it with null when it is done. */
  revealClip: (clipId: string | null) => void;
  /** Also ends a suspension. */
  setFollowPlayhead: (follow: boolean) => void;
  suspendFollow: () => void;
  resumeFollow: () => void;
  setArrangementZoomPct: (pct: number) => void;
  setMixerFull: (full: boolean) => void;
}

export const createProgramSlice: UiSlice<ProgramSlice> = (set) => ({
  trackWindowStart: 0,
  trackWindowColumns: 1,
  padWindowStart: 0,
  unfoldedTrackIds: new Set(),
  unfoldedTrackRows: {},
  arrangementView: null,
  revealedClipId: null,
  followSuspended: false,

  setTrackWindowStart: (start) => set({ trackWindowStart: Math.max(0, start) }),
  setTrackWindowColumns: (columns) => set({ trackWindowColumns: columns }),
  setPadWindowStart: (start) => set({ padWindowStart: Math.max(0, start) }),
  toggleTrackFolded: (trackId) =>
    set((s) => ({ unfoldedTrackIds: toggled(s.unfoldedTrackIds, trackId) })),
  foldAllTracks: () => set({ unfoldedTrackIds: new Set() }),
  unfoldAllTracks: (trackIds) => set({ unfoldedTrackIds: new Set(trackIds) }),
  setUnfoldedTrackRows: (trackId, rows) =>
    set((s) => {
      const next = { ...s.unfoldedTrackRows };
      if (rows === null) delete next[trackId];
      else next[trackId] = rows;
      return { unfoldedTrackRows: next };
    }),
  leaveArrangement: (view) => set({ arrangementView: view }),
  revealClip: (clipId) => set({ revealedClipId: clipId }),
  setFollowPlayhead: (follow) => set({ followPlayhead: follow, followSuspended: false }),
  suspendFollow: () => set({ followSuspended: true }),
  resumeFollow: () => set({ followSuspended: false }),
  setArrangementZoomPct: (pct) => set({ arrangementZoomPct: clampZoomPct(pct, ARRANGEMENT_ZOOM) }),
  setMixerFull: (full) => set({ mixerFull: full }),
});

/** Moves the window as little as possible to show the selected track of Perform. */
export function trackWindowShowing(s: UiState, selection: Selection | null): number {
  const published = connectedStores()?.engine.getState();
  if (!published || s.workspace !== 'perform') return s.trackWindowStart;
  const program = activeProgram(published.show, published.session);
  const track = trackOfSelection(selection, program);
  if (!track) return s.trackWindowStart;
  const size = s.trackWindowColumns;
  const start = clampWindowStart(s.trackWindowStart, size, trackPlaces(program.tracks.length));
  return windowStartShowing(start, size, program.tracks.indexOf(track));
}
