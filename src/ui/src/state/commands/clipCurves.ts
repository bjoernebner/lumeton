import { shapeCorners, type AutomationShape } from '../../lib/automationShapes';
import { mapUnitToControlRange } from '../../lib/controlScalars';
import { addKey, insertKeys, moveKeys, type EditedKeys, type KeyMove } from '../../lib/curveKeys';
import { snapToGrid } from '../../lib/grid';
import {
  CLIP_BLEND,
  clipParameters,
  groupScenes,
  sceneOfClip,
  clipParameterRef,
} from '../../show/clipContent';
import {
  clipLaneKeys,
  clipNoteValueScale,
  type ClipCurveLane,
  type LaneKeysScale,
} from '../../show/clipCurves';
import { followsCurve, restingValue } from '../../show/liveControls';
import { groupOfTrack } from '../../show/showLookup';
import { contentEnd, trackClips } from '../../show/trackClips';
import type {
  AutomationKey,
  Clip,
  ClipParameter,
  ParameterSetting,
  NoteValue,
  Segment,
  Track,
} from '../../protocol/wireTypes';
import { sendConsole } from '../connection';
import { useUiStore } from '../uiStore';
import { activeTrack, engineState, withTrack } from './context';

type LaneSetting =
  ParameterSetting<number> | ParameterSetting<NoteValue> | ParameterSetting<string>;

/** A stepped lane includes its steps. */
function laneKeysScale(track: Track, clip: Clip, laneId: string): LaneKeysScale {
  if (sceneOfClip(clip)) {
    const state = engineState();
    const group = state && groupOfTrack(state.show, track);
    return { id: laneId, sceneIds: groupScenes(group).map((scene) => scene.id) };
  }
  const noteValues = clipNoteValueScale(clip, laneId);
  return noteValues ? { id: laneId, noteValues } : { id: laneId };
}

/** `parameterId` may also be the blend or the scene. */
function storeLaneSetting(clip: Clip, parameterId: string, setting: LaneSetting) {
  if ('scene' in clip.content) {
    clip.content.scene.sceneId = setting as ParameterSetting<string>;
    return;
  }
  if (parameterId === CLIP_BLEND) {
    clip.content.effect.blend = setting as ParameterSetting<number>;
    return;
  }
  const { parameters } = clip.content.effect;
  const parameter = parameters[parameterId];
  if (!parameter) return;
  parameters[parameterId] = { kind: parameter.kind, ...setting } as ClipParameter;
}

/**
 * Writes the sorted keys of a lane. Without any the lane gets a fixed value again. Keys of a stepped lane
 * hold an index.
 */
function writeLaneKeys(clip: Clip, lane: LaneKeysScale, keys: AutomationKey<number>[]) {
  const parameter = clipParameters(clip)[lane.id];
  if (!parameter) return;
  if (parameter.kind === 'noteValue') {
    const scale = lane.noteValues ?? [];
    const noteKeys = keys.flatMap((key) => {
      const value = scale[key.value];
      return value ? [{ ...key, value }] : [];
    });
    if (noteKeys.length > 0) storeLaneSetting(clip, lane.id, { curve: { keys: noteKeys } });
    else storeLaneSetting(clip, lane.id, { value: restingValue(parameter) ?? scale[0] ?? QUARTER });
    return;
  }
  if (parameter.kind === 'scene') {
    const sceneIds = lane.sceneIds ?? [];
    const sceneKeys = keys.flatMap((key) => {
      const value = sceneIds[key.value];
      return value === undefined ? [] : [{ ...key, value }];
    });
    const held = restingValue(parameter) ?? sceneIds[0];
    if (sceneKeys.length > 0) storeLaneSetting(clip, lane.id, { curve: { keys: sceneKeys } });
    else if (held !== undefined) storeLaneSetting(clip, lane.id, { value: held });
    return;
  }
  if (keys.length > 0) storeLaneSetting(clip, lane.id, { curve: { keys } });
  else storeLaneSetting(clip, lane.id, { value: restingValue(parameter) ?? 0 });
}

const QUARTER: NoteValue = { numerator: 1, denominator: 4 };

/**
 * Beats count from the content start of the clip. `onSet` gets the new indexes of the keys after the engine
 * accepted the edit.
 */
function withLaneKeys(
  trackId: string,
  clipId: string,
  laneId: string,
  edit: (keys: AutomationKey<number>[], clip: Clip) => EditedKeys | undefined,
  onSet?: (indexes: readonly number[]) => void,
) {
  let set: readonly number[] = [];
  const editTrack = (track: Track) => {
    const clip = trackClips(track).find((item) => item.id === clipId);
    if (!clip) return;
    const lane = laneKeysScale(track, clip, laneId);
    const edited = edit([...clipLaneKeys(clip, lane)], clip);
    if (!edited) return;
    set = edited.set;
    writeLaneKeys(clip, lane, edited.keys);
  };
  withTrack(trackId, editTrack, onSet && ((ack) => ack.ok && onSet(set)));
}

const pickKeys =
  (trackId: string, clipId: string, laneId: string) => (indexes: readonly number[]) =>
    useUiStore.getState().selectKeys({ trackId, clipId, laneId, indexes });

export const clipCurvesCommands = {
  /** The engine starts the curve with the fixed value, and the other way round. */
  toggleLaneCurve: (trackId: string, clipId: string, laneId: string) => {
    const track = activeTrack(trackId);
    const clip = track && trackClips(track).find((item) => item.id === clipId);
    const setting = clip && clipParameters(clip)[laneId];
    if (!setting) return;
    sendConsole({
      kind: 'parameterCurve',
      trackId,
      clipId,
      parameter: clipParameterRef(laneId),
      on: !followsCurve(setting),
    });
  },
  /** A second key on a beat goes behind the first; a third is refused. */
  addAutomationKeyframe: (
    trackId: string,
    clipId: string,
    laneId: string,
    beat: number,
    value: number,
    outSegment: Segment,
  ) =>
    withLaneKeys(trackId, clipId, laneId, (keys) =>
      addKey(keys, { beat: Math.max(0, beat), value, outSegment }),
    ),
  /** The moved keys stay selected. */
  moveAutomationKeys: (
    trackId: string,
    clipId: string,
    laneId: string,
    moves: readonly KeyMove[],
  ) =>
    withLaneKeys(
      trackId,
      clipId,
      laneId,
      (keys) => moveKeys(keys, moves),
      pickKeys(trackId, clipId, laneId),
    ),
  removeAutomationKeys: (
    trackId: string,
    clipId: string,
    laneId: string,
    indexes: readonly number[],
  ) =>
    withLaneKeys(trackId, clipId, laneId, (keys) => ({
      keys: keys.filter((_, index) => !indexes.includes(index)),
      set: [],
    })),
  /**
   * Pastes keys at content beat `at` and selects them. They replace the keys in their span, and those past
   * the end of the clip are left out.
   */
  pasteAutomationKeys: (
    trackId: string,
    clipId: string,
    laneId: string,
    at: number,
    copied: readonly AutomationKey<number>[],
  ) =>
    withLaneKeys(
      trackId,
      clipId,
      laneId,
      (keys, clip) => {
        const end = contentEnd(clip);
        const pasted = copied
          .map((key) => ({ ...key, beat: key.beat + at }))
          .filter((key) => key.beat <= end);
        return insertKeys(keys, pasted);
      },
      pickKeys(trackId, clipId, laneId),
    ),
  /** Puts the keys of a shape on the grid and replaces the keys in the range. */
  insertAutomationShape: (
    trackId: string,
    clipId: string,
    lane: ClipCurveLane,
    startBeat: number,
    endBeat: number,
    shape: AutomationShape,
  ) =>
    withLaneKeys(trackId, clipId, lane.id, (keys) => {
      const corners = shapeCorners(shape).map((corner) => ({
        beat: snapToGrid(startBeat + (endBeat - startBeat) * corner.at),
        value: mapUnitToControlRange(corner.value, lane.range),
        outSegment: corner.outSegment,
      }));
      return insertKeys(keys, corners);
    }),
  setAutomationOutSegment: (
    trackId: string,
    clipId: string,
    laneId: string,
    keyIndex: number,
    outSegment: Segment,
  ) =>
    withLaneKeys(trackId, clipId, laneId, (keys) => ({
      keys: keys.map((key, index) => (index === keyIndex ? { ...key, outSegment } : key)),
      set: [],
    })),
};
