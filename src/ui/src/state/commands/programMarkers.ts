import type { Marker } from '../../protocol/wireTypes';
import { uuid } from '../../show/blank';
import { sendCommand } from '../connection';
import { useUiStore } from '../uiStore';
import { startInlineRename, withProgram } from './context';

const MARKER_NAME = 'Marker';

/** Each value has a field of its own at the marker. */
export type MarkerValue = 'name' | 'tempo' | 'meter';

/** Only one of these fields is open at a time. */
export function markerFieldId(markerId: string, value: MarkerValue): string {
  return `marker/${value}/${markerId}`;
}

/** Sends the whole program. */
function withMarker(
  programId: string,
  markerId: string,
  edit: (marker: Marker) => void,
  onRejected?: () => void,
) {
  withProgram(
    programId,
    (program) => {
      const marker = program.markers.find((item) => item.id === markerId);
      if (marker) edit(marker);
    },
    (ack) => {
      if (!ack.ok) onRejected?.();
    },
  );
}

export const programMarkersCommands = {
  /** Adds a marker with a name, selected and with its name field open. */
  addMarker: (programId: string, beat: number) => {
    const id = uuid();
    withProgram(
      programId,
      (program) => {
        program.markers.push({ id, beat, name: MARKER_NAME });
      },
      (ack) => {
        if (!ack.ok) return;
        useUiStore.getState().select({ kind: 'marker', programId, markerId: id });
        startInlineRename(markerFieldId(id, 'name'));
      },
    );
  },
  /** The engine refuses a beat that is taken; `onRejected` then moves the marker back. */
  moveMarker: (programId: string, markerId: string, beat: number, onRejected?: () => void) =>
    withMarker(
      programId,
      markerId,
      (marker) => {
        marker.beat = beat;
      },
      onRejected,
    ),
  /** Null removes the name, so the one before holds on. */
  setMarkerName: (programId: string, markerId: string, name: string | null) =>
    withMarker(programId, markerId, (marker) => {
      if (name === null) delete marker.name;
      else marker.name = name;
    }),
  /** Null removes the tempo, so the one before holds on. */
  setMarkerTempo: (programId: string, markerId: string, bpm: number | null) =>
    withMarker(programId, markerId, (marker) => {
      if (bpm === null) delete marker.bpm;
      else marker.bpm = bpm;
    }),
  /** Starts a bar here. Null removes the meter, so the one before holds on. */
  setMarkerMeter: (
    programId: string,
    markerId: string,
    meter: { numerator: number; denominator: number } | null,
  ) =>
    withMarker(programId, markerId, (marker) => {
      if (meter === null) delete marker.meter;
      else marker.meter = meter;
    }),
  removeMarker: (programId: string, markerId: string) =>
    withProgram(programId, (program) => {
      program.markers = program.markers.filter((item) => item.id !== markerId);
    }),
  /** Changes the last marker at or before the playhead that sets a tempo. */
  setTempoAtPlayhead: (bpm: number) => sendCommand('session.setTempoAtPlayhead', { bpm }),
  /** Like `setTempoAtPlayhead`. */
  setMeterAtPlayhead: (numerator: number, denominator: number) =>
    sendCommand('session.setMeterAtPlayhead', { numerator, denominator }),
};
