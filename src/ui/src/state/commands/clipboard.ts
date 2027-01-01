import { QUARTER_BEAT, snapToGrid } from '../../lib/grid';
import type { ArrangedClip, Clip, Effect, Track } from '../../protocol/wireTypes';
import { uuid } from '../../show/blank';
import {
  clipParameterLanes,
  clipLaneKeys,
  lanesTakeSameKeys,
  shownCurve,
  type ClipCurveLane,
} from '../../show/clipCurves';
import {
  clipEnd,
  clipOnGroup,
  contentBeatAt,
  emptyRowBelow,
  placeInPerformRow,
  shownPerformClip,
  trackClips,
} from '../../show/trackClips';
import { clipParameterDefinitions, groupScenes } from '../../show/clipContent';
import { copyNodes } from '../../show/copiedNodes';
import { groupOfTrack } from '../../show/showLookup';
import { useClipboardStore, type ArrangedCopy } from '../clipboardStore';
import { connectedStores } from '../connectedStores';
import { sendCommand } from '../connection';
import { trackPerform } from '../liveStore';
import { appendLog } from '../log';
import { trackOfSelection, type Selection } from '../selection';
import type { CurveSpot } from '../uiSlices/curvesSlice';
import { selectionNow, useUiStore } from '../uiStore';
import { clipCurvesCommands } from './clipCurves';
import { clipsCommands } from './clips';
import { performCommands } from './perform';
import { activeProgram, activeTrack, engineState, withTrack } from './context';

/** `clipBeat` counts from the start of the clip. */
type PasteSpot = CurveSpot & { clipBeat: number };

function clipLanes(track: Track, clip: Clip): ClipCurveLane[] {
  const state = engineState();
  if (!state) return [];
  const { show, catalog } = state;
  const group = groupOfTrack(show, track);
  return clipParameterLanes(
    clip,
    clipParameterDefinitions(clip, show.effects, group),
    groupScenes(group),
    catalog,
  );
}

function clipLane(track: Track, clip: Clip, laneId: string): ClipCurveLane | undefined {
  return clipLanes(track, clip).find((lane) => lane.id === laneId);
}

function findClip(track: Track, clipId: string): Clip | undefined {
  return trackClips(track).find((clip) => clip.id === clipId);
}

/** With a new id. Undefined when the types differ. */
function clipToPaste(trackId: string): Clip | undefined {
  const content = useClipboardStore.getState().content;
  const track = activeTrack(trackId);
  const state = engineState();
  const group = state && track && groupOfTrack(state.show, track);
  if (content?.kind !== 'clip' || !group) return undefined;
  const clip = clipOnGroup(content.clip, group, {
    effects: state.show.effects,
    axes: state.catalog.place.axes,
  });
  return clip && { ...structuredClone(clip), id: uuid() };
}

/** For Ctrl+V, where no disabled entry could show the reason. */
function logClipMisfit(trackId: string) {
  const content = useClipboardStore.getState().content;
  if (content?.kind !== 'clip') return;
  appendLog(
    'edit',
    `Clip not pasted: track ${trackId} cannot play the copied clip "${content.clip.name}", which is of another kind.`,
  );
}

function selectedClip() {
  const selection = selectionNow();
  return selection?.kind === 'clip' ? selection : null;
}

/**
 * The selected copy in Arrange as long as the show does not hold it yet. A quick second Ctrl+V or Ctrl+D goes
 * on from it.
 */
function awaitedCopy(): ArrangedCopy | null {
  const { lastCopy } = useClipboardStore.getState();
  const { workspace, selections } = useUiStore.getState();
  if (!lastCopy?.isAwaited || workspace !== 'arrange') return null;
  const selected = selections.arrange;
  return selected?.kind === 'clip' && selected.clipId === lastCopy.placed.clip.id ? lastCopy : null;
}

/** Places a copy in Arrange and selects it. */
function placeCopy(trackId: string, placed: ArrangedClip, atPlayhead: number | null) {
  const copy = { trackId, placed, playhead: atPlayhead, isAwaited: true };
  useClipboardStore.setState({ lastCopy: copy });
  useUiStore.getState().select({ kind: 'clip', trackId, clipId: placed.clip.id });
  sendCommand('clip.place', { trackId, placed }, () =>
    useClipboardStore.setState(({ lastCopy }) =>
      lastCopy === copy ? { lastCopy: { ...copy, isAwaited: false } } : {},
    ),
  );
}

function selectedTrack(): Track | undefined {
  const awaited = awaitedCopy();
  if (awaited) return activeTrack(awaited.trackId);
  const program = activeProgram();
  return program && trackOfSelection(selectionNow(), program);
}

function playhead(): number {
  return connectedStores()?.live.getState().playhead ?? 0;
}

/**
 * The paste mark, else the lane of the selected keys or the shown curve. In Arrange at the playhead, in
 * Perform at the position of the selected pad, or at its start.
 */
function keysPasteSpot(): PasteSpot | undefined {
  const ui = useUiStore.getState();
  if (ui.pasteMark) return ui.pasteMark;
  const track = ui.selectedKeys ? activeTrack(ui.selectedKeys.trackId) : selectedTrack();
  if (!track) return undefined;
  const laneOf = (clip: Clip) =>
    ui.selectedKeys?.laneId ?? shownCurve(clipLanes(track, clip), ui.chosenLaneIds[clip.id])?.id;
  if (ui.workspace === 'perform') {
    const shown = shownPerformClip(track, ui.selectedKeys?.clipId ?? selectedClip()?.clipId);
    const laneId = shown && laneOf(shown.clip);
    if (!shown || !laneId) return undefined;
    const live = connectedStores()?.live.getState();
    const perform = live && trackPerform(live, track.id);
    const clipBeat = (perform?.row === shown.row ? perform.clipBeat : null) ?? 0;
    return { trackId: track.id, clipId: shown.clip.id, laneId, clipBeat };
  }
  const beat = playhead();
  const placed = track.arrangementClips.find((item) => item.start <= beat && beat < clipEnd(item));
  const laneId = placed && laneOf(placed.clip);
  if (!placed || !laneId) return undefined;
  return { trackId: track.id, clipId: placed.clip.id, laneId, clipBeat: beat - placed.start };
}

/**
 * Where a clip goes in Arrange: to the playhead. Pasted again while the playhead stands and the copy is still
 * selected, it goes right behind that copy, not on top of it.
 */
function clipPasteBeat(track: Track): { start: number; at: number } {
  const at = Math.floor(playhead() / QUARTER_BEAT) * QUARTER_BEAT;
  const { lastCopy } = useClipboardStore.getState();
  if (lastCopy?.playhead !== at) return { start: at, at };
  const copyId = lastCopy.placed.clip.id;
  const before =
    awaitedCopy()?.placed ??
    (selectedClip()?.clipId === copyId
      ? track.arrangementClips.find((item) => item.clip.id === copyId)
      : undefined);
  return { start: before ? clipEnd(before) : at, at };
}

/** The selected empty pad, else the next empty one below the selected clip. */
function clipPastePad(maxRows: number): { trackId: string; row: number | null } | undefined {
  const selection = selectionNow();
  if (selection?.kind === 'emptyPad') return selection;
  const track = selection?.kind === 'clip' ? activeTrack(selection.trackId) : undefined;
  if (selection?.kind !== 'clip' || !track) return undefined;
  const from = track.performClips.findIndex((placed) => placed?.clip.id === selection.clipId);
  return from < 0 ? undefined : { trackId: track.id, row: emptyRowBelow(track, from, maxRows) };
}

/** The track in Arrange, the pad that gets free in Perform, so a paste has its target. */
function selectionAfterCut(trackId: string, clipId: string): Selection | null {
  const track = activeTrack(trackId);
  if (!track) return null;
  const row = track.performClips.findIndex((placed) => placed?.clip.id === clipId);
  return row < 0 ? { kind: 'group', groupId: track.groupId } : { kind: 'emptyPad', trackId, row };
}

/** Copy and paste of curve keys and clips, and copying graph nodes. A paste is one undo step. */
export const clipboardCommands = {
  copyKeys: ({ trackId, clipId, laneId }: CurveSpot, indexes: readonly number[]) => {
    const track = activeTrack(trackId);
    const clip = track && findClip(track, clipId);
    const lane = track && clip && clipLane(track, clip, laneId);
    if (!clip || !lane) return;
    const keys = clipLaneKeys(clip, lane).filter((_, index) => indexes.includes(index));
    const first = keys[0]?.beat;
    if (first === undefined) return;
    useClipboardStore.setState({
      content: {
        kind: 'keys',
        lane,
        keys: keys.map((key) => ({ ...key, beat: key.beat - first })),
      },
    });
  },
  cutKeys: (spot: CurveSpot, indexes: readonly number[]) => {
    clipboardCommands.copyKeys(spot, indexes);
    clipCurvesCommands.removeAutomationKeys(spot.trackId, spot.clipId, spot.laneId, indexes);
    useUiStore.getState().selectKeys(null);
  },
  /** See `lanesTakeSameKeys`. */
  canPasteKeys: ({ trackId, clipId, laneId }: CurveSpot): boolean => {
    const content = useClipboardStore.getState().content;
    const track = activeTrack(trackId);
    const clip = track && findClip(track, clipId);
    const lane = track && clip && clipLane(track, clip, laneId);
    return content?.kind === 'keys' && lane !== undefined && lanesTakeSameKeys(content.lane, lane);
  },
  /** Pastes at the grid beat nearest to `clipBeat` and selects the keys. */
  pasteKeys: ({ clipBeat, ...spot }: PasteSpot) => {
    const content = useClipboardStore.getState().content;
    const track = activeTrack(spot.trackId);
    const clip = track && findClip(track, spot.clipId);
    if (content?.kind !== 'keys' || !clip) return;
    if (!clipboardCommands.canPasteKeys(spot)) return;
    const at = snapToGrid(contentBeatAt(clip, clipBeat));
    clipCurvesCommands.pasteAutomationKeys(
      spot.trackId,
      spot.clipId,
      spot.laneId,
      at,
      content.keys,
    );
  },

  copyClip: (trackId: string, clipId: string) => {
    const track = activeTrack(trackId);
    const clip = track && findClip(track, clipId);
    if (!clip) return;
    useClipboardStore.setState({ content: { kind: 'clip', clip: structuredClone(clip) } });
  },
  cutClip: (trackId: string, clipId: string) => {
    const afterwards = selectionAfterCut(trackId, clipId);
    clipboardCommands.copyClip(trackId, clipId);
    clipsCommands.removeClip(trackId, clipId);
    useUiStore.getState().select(afterwards);
  },
  /** Whether the copied clip is of the type of the track. */
  canPasteClip: (trackId: string): boolean => clipToPaste(trackId) !== undefined,
  /** `atPlayhead` is where the playhead stood, null for a paste at the pointer. */
  pasteClipAt: (trackId: string, start: number, atPlayhead: number | null = null) => {
    const clip = clipToPaste(trackId);
    if (clip) placeCopy(trackId, { start, clip }, atPlayhead);
  },
  /** Only into an empty row. */
  pasteClipInRow: (trackId: string, row: number) => {
    const clip = clipToPaste(trackId);
    if (!clip) return;
    withTrack(trackId, (track) => placeInPerformRow(track, row, clip));
    useUiStore.getState().select({ kind: 'clip', trackId, clipId: clip.id });
  },
  /** Right behind the original. */
  duplicateClip: (trackId: string, clipId: string) => {
    const isIt = (item: ArrangedClip) => item.clip.id === clipId;
    const awaited = awaitedCopy()?.placed;
    const placed =
      awaited && isIt(awaited) ? awaited : activeTrack(trackId)?.arrangementClips.find(isIt);
    if (!placed) return;
    const clip = { ...structuredClone(placed.clip), id: uuid() };
    placeCopy(trackId, { start: clipEnd(placed), clip }, null);
  },

  /** Also from a library effect. The graph pastes them itself (`pasteNodes`). */
  copyGraphNodes: (effect: Effect, nodeIds: readonly string[]) => {
    useClipboardStore.setState({ content: { kind: 'nodes', ...copyNodes(effect, nodeIds) } });
  },

  /** The selected keys, else the selected clip. Returns false without either. */
  copySelection: (): boolean => {
    const { selectedKeys } = useUiStore.getState();
    const clip = selectedClip();
    if (selectedKeys) clipboardCommands.copyKeys(selectedKeys, selectedKeys.indexes);
    else if (clip) clipboardCommands.copyClip(clip.trackId, clip.clipId);
    else return false;
    return true;
  },
  cutSelection: (): boolean => {
    const { selectedKeys } = useUiStore.getState();
    const clip = selectedClip();
    if (selectedKeys) clipboardCommands.cutKeys(selectedKeys, selectedKeys.indexes);
    else if (clip) clipboardCommands.cutClip(clip.trackId, clip.clipId);
    else return false;
    return true;
  },
  /**
   * Keys go to `keysPasteSpot`, a clip to `clipPasteBeat` on the selected track in Arrange and to
   * `clipPastePad` in Perform. One that does not fit leaves a line in the Log.
   */
  pasteHere: (): boolean => {
    const content = useClipboardStore.getState().content;
    const inPerform = useUiStore.getState().workspace === 'perform';
    if (content?.kind === 'keys') {
      const spot = keysPasteSpot();
      if (!spot) return false;
      clipboardCommands.pasteKeys(spot);
      return true;
    }
    if (content?.kind !== 'clip') return false;
    const pad = inPerform ? clipPastePad(engineState()?.catalog.program.maxPerformRows ?? 0) : null;
    const track = inPerform ? null : selectedTrack();
    const trackId = pad?.trackId ?? track?.id;
    if (!trackId) return false;
    if (!clipboardCommands.canPasteClip(trackId)) {
      logClipMisfit(trackId);
      return true;
    }
    if (track) {
      const { start, at } = clipPasteBeat(track);
      clipboardCommands.pasteClipAt(trackId, start, at);
    } else if (pad?.row == null) {
      appendLog('edit', `Clip not pasted: track ${trackId} has no empty pad below.`);
    } else clipboardCommands.pasteClipInRow(trackId, pad.row);
    return true;
  },
  /**
   * In Arrange right behind the clip, in Perform into the next empty pad below. Returns false without a
   * selected clip.
   */
  duplicateSelection: (): boolean => {
    const awaited = awaitedCopy();
    const clip = awaited
      ? { trackId: awaited.trackId, clipId: awaited.placed.clip.id }
      : selectedClip();
    if (!clip) return false;
    if (useUiStore.getState().workspace === 'perform') {
      performCommands.duplicatePerformClip(clip.trackId, clip.clipId);
    } else {
      clipboardCommands.duplicateClip(clip.trackId, clip.clipId);
    }
    return true;
  },
  /** The selected keys, else the selected clip or pad. Returns false without either. */
  deleteSelection: (): boolean => {
    const ui = useUiStore.getState();
    if (ui.selectedKeys) {
      const { trackId, clipId, laneId, indexes } = ui.selectedKeys;
      clipCurvesCommands.removeAutomationKeys(trackId, clipId, laneId, indexes);
      ui.selectKeys(null);
      return true;
    }
    const clip = selectedClip();
    if (!clip) return false;
    clipsCommands.removeClip(clip.trackId, clip.clipId);
    ui.select(null);
    return true;
  },
};
