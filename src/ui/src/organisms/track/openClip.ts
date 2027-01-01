import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';

/** On the timeline or on a pad. */
export interface ClipOfProgram {
  readonly programId: string;
  readonly trackId: string;
  readonly clipId: string;
  readonly onPad: boolean;
}

/**
 * Opens the program of the clip and selects the clip in Arrange or Perform. While the show plays, another
 * program would start from bar 1, so callers must not offer clips of other programs then.
 */
export function openClip({ programId, trackId, clipId, onPad }: ClipOfProgram) {
  commands.setActiveProgram(programId);
  const { goTo, select, revealClip } = useUiStore.getState();
  const workspace = onPad ? 'perform' : 'arrange';
  goTo(workspace);
  select({ kind: 'clip', trackId, clipId }, workspace);
  revealClip(onPad ? null : clipId);
}
