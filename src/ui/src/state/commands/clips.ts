import type {
  ArrangedClip,
  BlendMode,
  Clip,
  ClipPlace,
  FixedValue,
  HoldsKind,
  ModeAxis,
  NewClipContent,
  NoteValue,
} from '../../protocol/wireTypes';
import type { ModeNumber } from '../../lib/modeAxes';
import { barAt, barsOn, segmentBarBeats } from '../../show/tempoMap';
import { libraryEffects } from '../../lib/libraryTrees';
import { clipParameterRef, clipParameters } from '../../show/clipContent';
import { followsCurve } from '../../show/liveControls';
import { freeStretchAt, trackClips, trimPerformRows } from '../../show/trackClips';
import { inspectorNameId } from '../../lib/inspectorNameId';
import { uuid } from '../../show/blank';
import { groupMayHoldZone, newGroup, type GroupType } from '../../show/groupTypes';
import { sendCommand, sendFileCommand } from '../connection';
import { useUiStore } from '../uiStore';
import {
  activeProgram,
  activeTempoMap,
  activeTrack,
  engineState,
  show,
  startInlineRename,
  streamControl,
  withTrack,
} from './context';

/** The longest clip for an effect dropped into a gap, in bars. */
export const DROPPED_CLIP_BARS = 4;

/** Imports a library effect into the show first and goes on once the engine has it. */
function withShowEffect(effectId: string, play: (showEffectId: string) => void) {
  if (show()?.effects.some((effect) => effect.id === effectId)) {
    play(effectId);
    return;
  }
  const copyId = uuid();
  sendFileCommand('library.importEffect', { id: effectId, copyId }, (ack) => {
    if (ack.ok) play(copyId);
  });
}

/** The same for the content of a clip. */
function withShowContent(content: NewClipContent, play: (content: NewClipContent) => void) {
  if ('effect' in content) withShowEffect(content.effect, (effect) => play({ effect }));
  else play(content);
}

/** For an effect dropped on the ghost track. Content without an effect makes a Scene group. */
function groupMadeBy(
  content: NewClipContent,
): { type: GroupType; name: string; holds: HoldsKind } | null {
  if (!('effect' in content)) return { type: 'scene', name: 'Scene', holds: 'grid' };
  const state = engineState();
  const effect =
    state?.show.effects.find((item) => item.id === content.effect) ??
    (state && libraryEffects(state).find((entry) => entry.id === content.effect));
  if (!effect) return null;
  // Dim, Color and Motion start in the zone All, so the effect lights up at once.
  const holds = groupMayHoldZone(effect.type) ? 'zone' : 'grid';
  return { type: effect.type, name: effect.name, holds };
}

function editClip(trackId: string, clipId: string, edit: (clip: Clip) => void) {
  withTrack(trackId, (track) => {
    const clip = trackClips(track).find((item) => item.id === clipId);
    if (clip) edit(clip);
  });
}

function activeClip(trackId: string, clipId: string): Clip | undefined {
  const track = activeTrack(trackId);
  return track && trackClips(track).find((item) => item.id === clipId);
}

/** The clips on the tracks of the active program. For the perform rows see `perform.ts`. */
export const clipsCommands = {
  /** The engine cuts away what the clip covers. */
  placeClip: (trackId: string, placed: ArrangedClip, onRejected?: () => void) =>
    sendCommand('clip.place', { trackId, placed }, (ack) => {
      if (!ack.ok) onRejected?.();
    }),
  /** In the arrangement or a perform row, with new length or fades. */
  putClip: (trackId: string, clip: Clip) => {
    const arranged = activeTrack(trackId)?.arrangementClips.find(
      (placed) => placed.clip.id === clip.id,
    );
    if (arranged) clipsCommands.placeClip(trackId, { ...arranged, clip });
    else editClip(trackId, clip.id, (stored) => Object.assign(stored, clip));
  },
  /** A clip for an effect dropped on a track. The new clip is selected with its name field open. */
  addClipOfContent: (trackId: string, start: number, length: number, content: NewClipContent) => {
    withShowContent(content, (played) => {
      const clipId = uuid();
      sendCommand(
        'clip.add',
        { trackId, clip: { clipId, place: { start }, length, content: played } },
        (ack) => {
          if (!ack.ok) return;
          useUiStore.getState().select({ kind: 'clip', trackId, clipId });
          startInlineRename(inspectorNameId(clipId));
        },
      );
    });
  },
  /**
   * A new group for an effect dropped on the ghost track, with a clip at `place`, as one undo step. The new
   * track is selected with its name field open.
   */
  addGroupWithClip: (content: NewClipContent, place: ClipPlace, length: number) => {
    const made = groupMadeBy(content);
    const program = activeProgram();
    if (!made || !program) return;
    withShowContent(content, (played) => {
      const group = newGroup(uuid(), made.name, made.type, made.holds);
      const clip = { clipId: uuid(), place, length, content: played };
      const body = { group, programId: program.id, clip };
      sendCommand('group.addWithClip', body, (ack) => {
        if (!ack.ok) return;
        useUiStore.getState().showTrack(group.id);
        startInlineRename(group.id);
      });
    });
  },
  /** For an effect dropped on a clip. The clip keeps its place and its name. */
  setClipContent: (trackId: string, clipId: string, content: NewClipContent) =>
    withShowContent(content, (played) =>
      sendCommand('clip.setContent', { trackId, clipId, content: played }),
    ),
  /**
   * A one-bar clip for a double-click on a Scene track, cut short by neighbouring clips. It picks the first
   * scene of the group, and the engine adds one if there is none. Opens the name field. Returns the id, or
   * null when there is no room.
   */
  addSceneClip: (trackId: string, beat: number): string | null => {
    const map = activeTempoMap();
    const track = activeTrack(trackId);
    if (!map || !track) return null;
    const stretch = freeStretchAt(track.arrangementClips, beat, {
      from: barAt(map, beat).start,
      to: barsOn(map, beat, 1),
    });
    if (!stretch) return null;
    const clipId = uuid();
    sendCommand(
      'clip.add',
      {
        trackId,
        clip: {
          clipId,
          place: { start: stretch.start },
          length: stretch.length,
          content: { scene: {} },
        },
      },
      (ack) => {
        if (ack.ok) startInlineRename(inspectorNameId(clipId));
      },
    );
    return clipId;
  },
  /**
   * A one-bar clip in an empty perform row. Opens its name field. Returns the id, or null when the row is
   * taken.
   */
  addPerformClip: (trackId: string, row: number, content: NewClipContent): string | null => {
    const map = activeTempoMap();
    const track = activeTrack(trackId);
    if (!map || !track || track.performClips[row]) return null;
    // A pad has no place in the program, so it uses the first meter.
    const bar = segmentBarBeats(map[0]);
    const clipId = uuid();
    withShowContent(content, (shown) => {
      sendCommand(
        'clip.add',
        { trackId, clip: { clipId, place: { row }, length: bar, content: shown } },
        (ack) => {
          if (ack.ok) startInlineRename(inspectorNameId(clipId));
        },
      );
    });
    return clipId;
  },
  /** In the arrangement or a perform row. */
  removeClip: (trackId: string, clipId: string) =>
    withTrack(trackId, (track) => {
      track.arrangementClips = track.arrangementClips.filter((placed) => placed.clip.id !== clipId);
      track.performClips = trimPerformRows(
        track.performClips.map((placed) => (placed?.clip.id === clipId ? null : placed)),
      );
    }),
  setClipBlendMode: (trackId: string, clipId: string, blendMode: BlendMode) =>
    editClip(trackId, clipId, (clip) => {
      clip.blendMode = blendMode;
    }),
  setClipModeAxis: (trackId: string, clipId: string, number: ModeNumber, modeAxis: ModeAxis) =>
    editClip(trackId, clipId, (clip) => {
      if (!('effect' in clip.content)) return;
      const { mode } = clip.content.effect;
      if (number === 'x' && mode.form !== 'point') mode.x = modeAxis;
      if (number === 'y' && mode.form === 'area') mode.y = modeAxis;
    }),
  /** For an area effect. */
  setClipModeLinked: (trackId: string, clipId: string, linked: boolean) =>
    editClip(trackId, clipId, (clip) => {
      if (!('effect' in clip.content)) return;
      const { mode } = clip.content.effect;
      if (mode.form === 'area') mode.linked = linked;
    }),
  renameClip: (trackId: string, clipId: string, name: string) =>
    editClip(trackId, clipId, (clip) => {
      clip.name = name;
    }),
  /**
   * Adds a scene to the group of the clip and lets the clip pick it, as one undo step. Opens the name field.
   */
  addSceneForClip: (trackId: string, clipId: string) => {
    const sceneId = uuid();
    sendCommand('clip.addScene', { trackId, clipId, sceneId }, (ack) => {
      if (ack.ok) startInlineRename(inspectorNameId(sceneId));
    });
  },
  /** The engine takes only a scene of the clip's group. */
  setClipScene: (trackId: string, clipId: string, sceneId: string) =>
    streamControl({ trackId, clipId, parameter: 'scene' }, sceneId, {
      kind: 'parameterValue',
      trackId,
      clipId,
      parameter: 'scene',
      value: { sceneId },
    }),
  /**
   * `value` as on the wire: a share of 1 for a percent, else a whole number. `parameterId` may be
   * `CLIP_BLEND`. Has no effect on a value that follows a curve.
   */
  setClipParameter: (trackId: string, clipId: string, parameterId: string, value: number) => {
    const clip = activeClip(trackId, clipId);
    const parameter = clip && clipParameters(clip)[parameterId];
    if (!parameter || followsCurve(parameter)) return;
    if (parameter.kind === 'noteValue' || parameter.kind === 'scene') return;
    const target = { trackId, clipId, parameter: clipParameterRef(parameterId) };
    // The draft must hold the stored value, so the next show clears it.
    const stored = parameter.kind === 'percent' ? value : Math.round(value);
    streamControl(target, stored, {
      kind: 'parameterValue',
      trackId,
      clipId,
      parameter: target.parameter,
      value: { [parameter.kind]: stored } as FixedValue,
    });
  },
  setClipNoteValue: (trackId: string, clipId: string, parameterId: string, value: NoteValue) => {
    const parameter = clipParameterRef(parameterId);
    streamControl({ trackId, clipId, parameter }, value, {
      kind: 'parameterValue',
      trackId,
      clipId,
      parameter,
      value: { noteValue: value },
    });
  },
};
