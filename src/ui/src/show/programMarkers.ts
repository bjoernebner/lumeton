/**
 * The markers of a program. Each has a name, a tempo, a meter, or several of them. The one at beat 0 is the
 * start marker.
 */
import type { Marker, Program } from '../protocol/wireTypes';
import { meterText, tempoText } from './tempoMap';

export function findMarker(program: Program, id: string): Marker | undefined {
  return program.markers.find((marker) => marker.id === id);
}

/** It cannot be moved or deleted and always has a tempo and a meter. */
export function isStartMarker(marker: Marker): boolean {
  return marker.beat === 0;
}

export function markersInOrder(program: Program): Marker[] {
  return [...program.markers].sort((left, right) => left.beat - right.beat);
}

/** `124 bpm`, `5/4`. */
export function markerValues(marker: Marker): string[] {
  const values: string[] = [];
  if (marker.bpm !== undefined) values.push(tempoText(marker.bpm));
  if (marker.meter !== undefined) {
    values.push(meterText(marker.meter.numerator, marker.meter.denominator));
  }
  return values;
}

/** Its name, or what it sets (`124 bpm 5/4`). */
export function markerLabel(marker: Marker): string {
  return marker.name ?? markerValues(marker).join(' ');
}

/** The name of the last marker before `beat` that has one. */
export function nameBefore(program: Program, beat: number): string | undefined {
  let name: string | undefined;
  for (const marker of markersInOrder(program)) {
    if (marker.beat >= beat) break;
    if (marker.name !== undefined) name = marker.name;
  }
  return name;
}
