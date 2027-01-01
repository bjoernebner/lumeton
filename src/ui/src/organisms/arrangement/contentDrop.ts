import { useState, type DragEvent } from 'react';
import {
  clipContentFromDrag,
  draggedSourceType,
  isClipContentDrag,
} from '../../lib/clipContentDrag';
import type { ArrangedClip, Group } from '../../protocol/wireTypes';
import { groupSourceType } from '../../show/clipContent';
import { barAt, barsOn, type TempoMap } from '../../show/tempoMap';
import { clipEnd, freeStretchAt } from '../../show/trackClips';
import { commands } from '../../state/commands';
import { DROPPED_CLIP_BARS } from '../../state/commands/clips';
import { beatAtPointer } from './pointerBeat';

/** The beats of a new clip. */
export interface DropStretch {
  start: number;
  length: number;
}

/** Four bars from the start of the bar at `beat`, cut short by neighbouring clips. Null over a clip. */
export function dropStretchAt(
  clips: readonly ArrangedClip[],
  map: TempoMap,
  beat: number,
): DropStretch | null {
  return freeStretchAt(clips, beat, {
    from: barAt(map, beat).start,
    to: barsOn(map, beat, DROPPED_CLIP_BARS),
  });
}

/** On a clip, whose content it replaces, or in a gap. */
type ContentDropSpot =
  { kind: 'clip'; clipId: string } | { kind: 'gap'; start: number; length: number };

/** The same key means nothing has to be drawn again. */
const spotKey = (spot: ContentDropSpot | null) =>
  spot && (spot.kind === 'clip' ? spot.clipId : `${spot.start}+${spot.length}`);

/**
 * Dropping an effect on a track: a clip plays it instead, a gap gets a new clip. The effect must have the
 * type of the track.
 */
export function useContentDrop({
  trackId,
  group,
  clips,
  beatPx,
  map,
  selectClip,
}: {
  trackId: string;
  group: Group;
  clips: readonly ArrangedClip[];
  beatPx: number;
  map: TempoMap;
  selectClip: (clipId: string) => void;
}) {
  const [spot, setSpot] = useState<ContentDropSpot | null>(null);
  const takes = (e: DragEvent) =>
    isClipContentDrag(e) && draggedSourceType(e) === groupSourceType(group);
  const spotAt = (e: DragEvent<HTMLElement>): ContentDropSpot | null => {
    const beat = beatAtPointer(e, beatPx);
    const under = clips.find((placed) => placed.start <= beat && beat < clipEnd(placed));
    if (under) return { kind: 'clip', clipId: under.clip.id };
    const stretch = dropStretchAt(clips, map, beat);
    return stretch && { kind: 'gap', ...stretch };
  };
  return {
    spot,
    handlers: {
      onDragOver: (e: DragEvent<HTMLElement>) => {
        if (!takes(e)) return;
        const next = spotAt(e);
        if (next) {
          e.preventDefault();
          e.dataTransfer.dropEffect = 'copy';
        }
        if (spotKey(next) !== spotKey(spot)) setSpot(next);
      },
      onDragLeave: (e: DragEvent<HTMLElement>) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node)) setSpot(null);
      },
      onDrop: (e: DragEvent<HTMLElement>) => {
        setSpot(null);
        const target = takes(e) ? spotAt(e) : null;
        if (!target) return;
        e.preventDefault();
        const content = clipContentFromDrag(e);
        if (!content) return;
        if (target.kind === 'clip') {
          commands.setClipContent(trackId, target.clipId, content);
          selectClip(target.clipId);
        } else {
          commands.addClipOfContent(trackId, target.start, target.length, content);
        }
      },
    },
  };
}
