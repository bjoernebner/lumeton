import type { ControlScalarRange } from '../lib/controlScalars';
import {
  formatNoteValueLabel,
  noteValueChoiceId,
  noteValueScale,
  noteValueScaleIndex,
} from '../lib/noteValueChoices';
import { isSignedReading, readOfShare, shareOfRead, type ShareReading } from '../lib/readUnits';
import { siblingNumbers } from '../lib/siblingNames';
import { temperatureText } from '../lib/temperatureText';
import type {
  Automation,
  AutomationKey,
  Catalog,
  Clip,
  ParameterSetting,
  NoteValue,
  Scene,
} from '../protocol/wireTypes';
import { controlScalarRange } from '../lib/controlScalars';
import {
  CLIP_BLEND,
  clipParameters,
  sceneLabels,
  type ClipParameterDefinition,
} from './clipContent';
import { followsCurve } from './liveControls';

export interface ClipCurveLane {
  id: string;
  name: string;
  /** `siblingNumbers` */
  number: number | undefined;
  range: ControlScalarRange;
  /** Undefined for a lane that is no percent. */
  reading?: ShareReading;
  /** Whether the value follows a curve in this clip. */
  active: boolean;
  /** For note values and scenes, whose keys hold until the next one. */
  stepped: boolean;
  /** For milliseconds, see `scaleShare`. */
  logScale: boolean;
  /** The labels of `noteValues` or `sceneIds`. */
  options?: readonly string[];
  /** Longest first. The keys hold indexes into it. */
  noteValues?: readonly NoteValue[];
  /** In the order of the group. The keys hold indexes into it. */
  sceneIds?: readonly string[];
}

/** What is needed to read and write the keys of a lane. */
export type LaneKeysScale = Pick<ClipCurveLane, 'id' | 'noteValues' | 'sceneIds'>;

/** `Tint 2` */
export function laneTitle(lane: ClipCurveLane): string {
  return lane.number === undefined ? lane.name : `${lane.name} ${lane.number}`;
}

/** Limited to the range, and rounded where the lane counts. */
export function fittedLaneValue(lane: ClipCurveLane, value: number): number {
  const { min, max, domain } = lane.range;
  const inside = Math.min(max, Math.max(min, value));
  return domain === 'integer' ? Math.round(inside) : inside;
}

/** A percent is typed as it reads. */
export function typedLaneValue(lane: ClipCurveLane, typed: number): number {
  return lane.reading ? shareOfRead(lane.reading, typed) : typed;
}

export function laneValueText(lane: ClipCurveLane, value: number): string {
  if (lane.options) return lane.options[Math.round(value)] ?? String(Math.round(value));
  if (lane.range.domain === 'integer' || !lane.reading) return String(Math.round(value));
  if (lane.reading === 'temperature') return temperatureText(readOfShare(lane.reading, value));
  // Adding 0 turns -0 into 0.
  const read = Math.round(readOfShare(lane.reading, value) * 10) / 10 + 0;
  return isSignedReading(lane.reading) && read > 0 ? `+${read}` : String(read);
}

/**
 * Whether keys can be copied between the lanes: any percent fits any other, whole numbers need the same
 * range, note values and scenes the same steps.
 */
export function lanesTakeSameKeys(a: ClipCurveLane, b: ClipCurveLane): boolean {
  const scaleIds = (lane: ClipCurveLane) =>
    (lane.sceneIds ?? (lane.noteValues ?? []).map(noteValueChoiceId)).join(' ');
  return (
    a.range.domain === b.range.domain &&
    a.range.min === b.range.min &&
    a.range.max === b.range.max &&
    a.stepped === b.stepped &&
    scaleIds(a) === scaleIds(b)
  );
}

/** From the content start of the clip; empty for a fixed value. Keys of a stepped lane hold an index. */
export function clipLaneKeys(clip: Clip, lane: LaneKeysScale): AutomationKey<number>[] {
  const parameter = clipParameters(clip)[lane.id];
  if (!parameter || !('curve' in parameter)) return [];
  if (parameter.kind === 'noteValue') {
    const noteValues = lane.noteValues ?? [];
    return parameter.curve.keys.map((key) => ({
      ...key,
      value: noteValueScaleIndex(noteValues, key.value),
    }));
  }
  if (parameter.kind === 'scene') {
    const sceneIds = lane.sceneIds ?? [];
    return parameter.curve.keys.map((key) => ({ ...key, value: sceneIds.indexOf(key.value) }));
  }
  return (parameter.curve as Automation<number>).keys;
}

/** Undefined for other parameters. */
export function clipNoteValueScale(clip: Clip, parameterId: string): NoteValue[] | undefined {
  const parameter = clipParameters(clip)[parameterId];
  if (parameter?.kind !== 'noteValue') return undefined;
  const used =
    'value' in parameter ? [parameter.value] : parameter.curve.keys.map((key) => key.value);
  return noteValueScale(used);
}

/** Room for a chase over sixteen lights. */
const STEP_LANE_TOP = 16;

/** A step has no upper limit, so the lane reaches as far as its values, at least to `STEP_LANE_TOP`. */
function stepLaneTop(parameter: ParameterSetting<number>): number {
  const values =
    'value' in parameter ? [parameter.value] : parameter.curve.keys.map((key) => key.value);
  return Math.max(STEP_LANE_TOP, ...values);
}

/** `scenes` are those of the clip's group. */
export function clipParameterLanes(
  clip: Clip,
  definitions: readonly ClipParameterDefinition[],
  scenes: readonly Scene[],
  catalog: Catalog,
): ClipCurveLane[] {
  const lanes: ClipCurveLane[] = [];
  // A Control that is also called Blend is no sibling of the clip's blend.
  const numbers = siblingNumbers(definitions.filter((definition) => definition.id !== CLIP_BLEND));
  const parameters = clipParameters(clip);
  for (const definition of definitions) {
    const { id, name } = definition;
    const number = numbers.get(id);
    const parameter = parameters[id];
    if (!parameter) continue;
    if (parameter.kind === 'noteValue') {
      const noteValues = clipNoteValueScale(clip, id) ?? [];
      lanes.push({
        id,
        name,
        number,
        range: { domain: 'integer', min: 0, max: noteValues.length - 1, unit: null },
        active: followsCurve(parameter),
        stepped: true,
        logScale: false,
        options: noteValues.map((value) => formatNoteValueLabel(value)),
        noteValues,
      });
      continue;
    }
    if (parameter.kind === 'scene') {
      lanes.push({
        id,
        name,
        number,
        range: { domain: 'integer', min: 0, max: Math.max(0, scenes.length - 1), unit: null },
        active: followsCurve(parameter),
        stepped: true,
        logScale: false,
        options: sceneLabels(scenes),
        sceneIds: scenes.map((scene) => scene.id),
      });
      continue;
    }
    const range = controlScalarRange(catalog, parameter.kind);
    lanes.push({
      id,
      name,
      number,
      range: parameter.kind === 'step' ? { ...range, max: stepLaneTop(parameter) } : range,
      ...(parameter.kind === 'percent' ? { reading: definition.reading ?? 'level' } : {}),
      active: followsCurve(parameter),
      stepped: false,
      logScale: parameter.kind === 'milliseconds',
    });
  }
  return lanes;
}

/** The chosen curve if there is one, else the first. Null when no value follows a curve. */
export function shownCurve(
  lanes: readonly ClipCurveLane[],
  chosenLaneId: string | undefined,
): ClipCurveLane | null {
  const curved = lanes.filter((lane) => lane.active);
  return curved.find((lane) => lane.id === chosenLaneId) ?? curved[0] ?? null;
}
