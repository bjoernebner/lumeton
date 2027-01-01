import type { PlayMode } from '../../protocol/wireTypes';
import { uuid } from '../../show/blank';
import { sendConsole } from '../connection';
import { appendLog } from '../log';
import { useUiStore } from '../uiStore';
import {
  emptyRowBelow,
  enteringPerform,
  movedPerformRows,
  placeInPerformRow,
  trimPerformRows,
} from '../../show/trackClips';
import { activeTrack, engineState, withActiveProgram, withTrack } from './context';

/** A cue has no id, so its name field goes by its row. */
export function cueNameId(row: number): string {
  return `cue/${row}`;
}

export const performCommands = {
  /**
   * From the next beat, or the last one if it has just passed. A `flash` plays at once until
   * `releasePerformRow`.
   */
  launchPerformRow: (trackId: string, row: number, flash: boolean) =>
    sendConsole({ kind: 'performLaunch', trackId, row, flash }),
  /** Ends a flash. */
  releasePerformRow: (trackId: string, row: number) =>
    sendConsole({ kind: 'performRelease', trackId, row }),
  /** On the next beat. */
  stopPerform: (trackId: string) => sendConsole({ kind: 'performStop', trackId }),
  /**
   * Tracks without a clip in the row stop. A `flash` leaves them alone and plays until `releasePerformCue`.
   */
  launchPerformCue: (row: number, flash: boolean) =>
    sendConsole({ kind: 'performCueLaunch', row, flash }),
  /** Ends a flash. */
  releasePerformCue: (row: number) => sendConsole({ kind: 'performCueRelease', row }),
  /** On the next beat; the transport plays on. */
  stopAllPerform: () => sendConsole({ kind: 'performStopAll' }),
  /** From 0; the engine keeps the bank inside the program. */
  setBank: (column: number, row: number) => sendConsole({ kind: 'bank', column, row }),
  setPlayMode: (trackId: string, clipId: string, play: PlayMode) =>
    withTrack(trackId, (track) => {
      track.performClips = track.performClips.map((placed) =>
        placed?.clip.id === clipId ? { ...placed, play } : placed,
      );
    }),
  /**
   * A clip in the target row is swapped. A copy loops and needs an empty row. A launched clip plays on in its
   * new row.
   */
  movePerformClip: (
    trackId: string,
    from: number,
    to: number,
    copy: boolean,
    onRejected?: () => void,
  ) =>
    withTrack(
      trackId,
      (track) => {
        const rows = movedPerformRows(
          track.performClips,
          from,
          to,
          copy
            ? (placed) => enteringPerform({ ...structuredClone(placed.clip), id: uuid() })
            : null,
        );
        if (rows) track.performClips = trimPerformRows(rows);
      },
      (ack) => {
        if (!ack.ok) onRejected?.();
      },
    ),
  /** Copies the clip into the next empty pad below and selects it. Without one the Log says so. */
  duplicatePerformClip: (trackId: string, clipId: string) => {
    const track = activeTrack(trackId);
    const maxRows = engineState()?.catalog.program.maxPerformRows;
    if (!track || maxRows === undefined) return;
    const from = track.performClips.findIndex((placed) => placed?.clip.id === clipId);
    const placed = track.performClips[from];
    if (!placed) return;
    const to = emptyRowBelow(track, from, maxRows);
    if (to === null) {
      // The Log shows the name of the group for the track id.
      appendLog(
        'edit',
        `Clip not duplicated: track ${trackId} has no empty pad below row ${from + 1}.`,
      );
      return;
    }
    const copyId = uuid();
    const copy = { ...structuredClone(placed.clip), id: copyId };
    withTrack(trackId, (stored) => placeInPerformRow(stored, to, copy));
    useUiStore.getState().select({ kind: 'clip', trackId, clipId: copyId });
  },
  /** Null removes the name. */
  renameCue: (row: number, name: string | null) =>
    withActiveProgram((program) => {
      const names = [...program.cueNames];
      while (names.length <= row) names.push(null);
      names[row] = name;
      program.cueNames = trimPerformRows(names);
    }),
  /** In every track. */
  insertPerformRow: (row: number) =>
    withActiveProgram((program) => {
      for (const track of program.tracks) {
        if (track.performClips.length > row) track.performClips.splice(row, 0, null);
      }
      if (program.cueNames.length > row) program.cueNames.splice(row, 0, null);
    }),
  /** In every track, with its clips and its name. */
  deletePerformRow: (row: number) =>
    withActiveProgram((program) => {
      for (const track of program.tracks) {
        track.performClips = trimPerformRows(track.performClips.toSpliced(row, 1));
      }
      program.cueNames = trimPerformRows(program.cueNames.toSpliced(row, 1));
    }),
};
