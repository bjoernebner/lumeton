import type { Clip, Group, Track } from '../../protocol/wireTypes';
import { useLiveStore } from '../../state/connectedStores';
import { trackOverridden, trackPerform, type LiveState } from '../../state/liveStore';
import { useUiStore } from '../../state/uiStore';
import { useActiveProgram, useAllGroups } from '../../state/useShowViews';
import type { ProgramView } from '../performance/performGeometry';

export interface ShownClip {
  track: Track;
  group: Group;
  clip: Clip;
  /** A perform clip plays on its track instead. */
  overridden: boolean;
  /** In beats from the start of the clip, or null. */
  playingBeat: (live: LiveState) => number | null;
  /** In beats of the program, null for a perform clip. */
  startInProgram: number | null;
}

/** May not be published yet. */
function useSelectedClip(view: ProgramView) {
  return useUiStore((s) => {
    const selection = s.selections[view];
    return selection?.kind === 'clip' ? selection : null;
  });
}

/** As published, from the timeline or a pad. */
export function useShownClip(view: ProgramView): ShownClip | null {
  const pick = useSelectedClip(view);
  const groups = useAllGroups();
  const track = useActiveProgram().tracks.find((item) => item.id === pick?.trackId);
  const group = groups.find((item) => item.id === track?.groupId);
  const overridden = useLiveStore((s) => (track ? trackOverridden(s, track.id) : false));
  if (!pick || !track || !group) return null;
  if (view === 'arrange') {
    const placed = track.arrangementClips.find((item) => item.clip.id === pick.clipId);
    if (!placed) return null;
    return {
      track,
      group,
      clip: placed.clip,
      overridden,
      playingBeat: (live) => {
        const beat = live.playhead - placed.start;
        return beat >= 0 && beat < placed.clip.length ? beat : null;
      },
      startInProgram: placed.start,
    };
  }
  const row = track.performClips.findIndex((item) => item?.clip.id === pick.clipId);
  const placed = track.performClips[row];
  if (!placed) return null;
  return {
    track,
    group,
    clip: placed.clip,
    overridden: false,
    playingBeat: (live) => {
      const perform = trackPerform(live, track.id);
      return perform?.row === row ? perform.clipBeat : null;
    },
    startInProgram: null,
  };
}
