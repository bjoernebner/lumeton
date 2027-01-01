import type {
  ArrangedClip,
  Catalog,
  Clip,
  Effect,
  Group,
  PerformClip,
  PlayMode,
  Program,
  Track,
} from '../protocol/wireTypes';
import { modeOn } from '../lib/modeAxes';
import { clipEffectId } from './clipContent';
import { isSceneGroup } from './groupTypes';

/** In beats of the program. */
export function clipEnd(placed: ArrangedClip): number {
  return placed.start + placed.clip.length;
}

/**
 * The room for a new clip at `beat` within `stretch`, cut short by neighbouring clips. Null when a clip is
 * already there.
 */
export function freeStretchAt(
  clips: readonly ArrangedClip[],
  beat: number,
  stretch: { from: number; to: number },
): { start: number; length: number } | null {
  if (clips.some((placed) => placed.start <= beat && beat < clipEnd(placed))) return null;
  const start = Math.max(stretch.from, ...clips.map(clipEnd).filter((end) => end <= beat));
  const end = Math.min(
    stretch.to,
    ...clips.filter((placed) => placed.start > beat).map((placed) => placed.start),
  );
  return end > start ? { start, length: end - start } : null;
}

export function contentBeatAt(clip: Clip, clipBeat: number): number {
  return clipBeat + clip.offset;
}

export function contentEnd(clip: Clip): number {
  return clip.offset + clip.length;
}

/** The clip with its mode turned to the axes of the group. Whether a scene belongs to the group is up to the engine. */
export function clipOnGroup(
  clip: Clip,
  group: Group,
  { effects, axes }: { effects: readonly Effect[]; axes: Catalog['place']['axes'] },
): Clip | undefined {
  if (!('effect' in clip.content)) return isSceneGroup(group) ? clip : undefined;
  const { effect } = clip.content;
  if (effects.find((item) => item.id === effect.effectId)?.type !== group.content.type) {
    return undefined;
  }
  const mode = modeOn(effect.mode, group.holds.kind, axes);
  return { ...clip, content: { effect: { ...effect, mode } } };
}

/** In the arrangement and the perform rows. */
export function trackClips(track: Track): Clip[] {
  return [
    ...track.arrangementClips.map((placed) => placed.clip),
    ...track.performClips.flatMap((placed) => (placed ? [placed.clip] : [])),
  ];
}

/** A clip with its place in the program. */
export interface ClipPlayingEffect {
  readonly program: Program;
  readonly track: Track;
  readonly clip: Clip;
  /** Null for a clip in the arrangement. */
  readonly padRow: number | null;
}

/** Program by program, first the arrangement by start, then the pads by row. */
export function clipsPlayingEffect(
  programs: readonly Program[],
  effectId: string,
): ClipPlayingEffect[] {
  return programs.flatMap((program) => {
    const arranged = program.tracks
      .flatMap((track) =>
        track.arrangementClips.map((placed) => ({ track, clip: placed.clip, at: placed.start })),
      )
      .filter(({ clip }) => clipEffectId(clip) === effectId)
      .toSorted((a, b) => a.at - b.at)
      .map(({ track, clip }) => ({ program, track, clip, padRow: null }));
    const padded = program.tracks
      .flatMap((track) =>
        track.performClips.flatMap((placed, row) =>
          placed && clipEffectId(placed.clip) === effectId
            ? [{ program, track, clip: placed.clip, padRow: row }]
            : [],
        ),
      )
      .toSorted((a, b) => a.padRow - b.padRow);
    return [...arranged, ...padded];
  });
}

export interface PerformRowClip {
  row: number;
  clip: Clip;
  play: PlayMode;
}

/** From top to bottom. */
function performRowClips(track: Track): PerformRowClip[] {
  return track.performClips.flatMap((placed, row) =>
    placed ? [{ row, clip: placed.clip, play: placed.play }] : [],
  );
}

/** Every clip that enters a perform row loops. */
export function enteringPerform(clip: Clip): PerformClip {
  return { play: 'loop', clip };
}

/** The selected one, else the first of the track. */
export function shownPerformClip(
  track: Track,
  pickedClipId: string | undefined,
): PerformRowClip | undefined {
  const clips = performRowClips(track);
  return clips.find((item) => item.clip.id === pickedClipId) ?? clips[0];
}

/** Perform rows and cue names must not end with an empty entry. */
export function trimPerformRows<Row>(rows: (Row | null)[]): (Row | null)[] {
  const trimmed = [...rows];
  while (trimmed.length > 0 && trimmed[trimmed.length - 1] === null) trimmed.pop();
  return trimmed;
}

/** Adds empty rows above if needed. Returns false when the row is taken. */
export function placeInPerformRow(track: Track, row: number, clip: Clip): boolean {
  if (track.performClips[row]) return false;
  while (track.performClips.length <= row) track.performClips.push(null);
  track.performClips[row] = enteringPerform(clip);
  return true;
}

/** False when a clip or cue name would be pushed past the last row. */
export function canInsertPerformRow(program: Program, row: number, maxRows: number) {
  return [program.cueNames, ...program.tracks.map((track) => track.performClips)].every(
    (rows) => rows.length <= row || rows.length < maxRows,
  );
}

/** The next empty pad below `row`, which may be a row the program has not used yet. Null without one. */
export function emptyRowBelow(track: Track, row: number, maxRows: number): number | null {
  let below = row + 1;
  while (below < maxRows && track.performClips[below]) below += 1;
  return below < maxRows ? below : null;
}

/**
 * Swaps the clips of the two rows. `copy` keeps the source and needs an empty target. Null when nothing
 * changes or the move is not possible.
 */
export function movedPerformRows(
  rows: readonly (PerformClip | null)[],
  from: number,
  to: number,
  copy: ((placed: PerformClip) => PerformClip) | null,
): (PerformClip | null)[] | null {
  const moved = rows[from];
  const target = rows[to] ?? null;
  if (!moved || from === to || (copy && target)) return null;
  const result = [...rows];
  while (result.length <= to) result.push(null);
  result[to] = copy ? copy(moved) : moved;
  if (!copy) result[from] = target;
  return result;
}
