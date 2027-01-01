import { create } from 'zustand';
import type { ArrangedClip, AutomationKey, Clip } from '../protocol/wireTypes';
import type { ClipCurveLane } from '../show/clipCurves';
import type { CopiedNodes } from '../show/copiedNodes';

/**
 * Curve keys of one lane with the first at beat 0, nodes of a graph, or a whole clip. A Scene clip only fits
 * the group its scene is from; the engine checks that.
 */
export type ClipboardContent =
  | { kind: 'keys'; lane: ClipCurveLane; keys: readonly AutomationKey<number>[] }
  | ({ kind: 'nodes' } & CopiedNodes)
  | { kind: 'clip'; clip: Clip };

export interface ArrangedCopy {
  trackId: string;
  placed: ArrangedClip;
  /** Where the playhead stood at a paste, null for a duplicate. */
  playhead: number | null;
  /** Until the engine answers, because the show does not hold the copy before. */
  isAwaited: boolean;
}

/** Not the system clipboard, because the content only fits this show. It survives a change of workspace. */
export const useClipboardStore = create<{
  content: ClipboardContent | null;
  /** Made last in Arrange. */
  lastCopy: ArrangedCopy | null;
}>()(() => ({
  content: null,
  lastCopy: null,
}));
