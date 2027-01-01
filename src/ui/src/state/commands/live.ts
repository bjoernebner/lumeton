import { sendConsole, trySendConsole } from '../connection';
import { connectedStores } from '../connectedStores';
import { useUiStore } from '../uiStore';
import type { EffectPreviewSource, HeadAngles, Nudge } from '../../protocol/wireTypes';
import { endGesture } from './context';

/** Transport and other console messages. They make no undo step of their own. */
export const liveCommands = {
  stop: () => sendConsole({ kind: 'stop' }),
  /** Play also resumes following the playhead. */
  togglePlay: () => {
    if (connectedStores()?.live.getState().playing) sendConsole({ kind: 'pause' });
    else if (trySendConsole({ kind: 'play' })) useUiStore.getState().resumeFollow();
  },
  endGesture,
  setPlayhead: (beats: number) => sendConsole({ kind: 'seek', beat: beats }),
  /** Sent when the pointer goes down, because the engine takes the time. The fourth tap sets the tempo. */
  tapTempo: () => sendConsole({ kind: 'tapTempo' }),
  /** Only with the tempo from tap. The program keeps its own. */
  setTappedTempo: (bpm: number) => sendConsole({ kind: 'tappedTempo', bpm }),
  /** Bends the beat until `null` lets go, or with the MIDI clock moves it by one. */
  nudge: (nudge: Nudge | null) => sendConsole({ kind: 'nudge', nudge }),
  /** The capability whose FX Chain the live messages carry; `null` for none. */
  setFxChainFocus: (instanceId: string | null) => sendConsole({ kind: 'fxChainFocus', instanceId }),
  /** `null` stops the preview. */
  previewEffect: (effect: EffectPreviewSource | null) =>
    sendConsole({ kind: 'effectPreview', effect }),
  /** In degrees from home, with the light open; `null` lets go. Not saved and not undone. */
  aimHead: (fixtureId: string, angles: HeadAngles | null) =>
    sendConsole({ kind: 'headAim', fixtureId, angles }),
  /** The console is kept in the prefs of this computer, not in the show. */
  toggleBlackout: () => {
    const live = connectedStores()?.live.getState();
    if (live) sendConsole({ kind: 'blackout', on: !live.blackout });
  },
  /**
   * While a group is blind the stage view shows the blind mix, which is never sent. The list is the same in
   * every window.
   */
  setBlind: (groupIds: readonly string[], on: boolean) => {
    const blind = connectedStores()?.live.getState().blindGroupIds ?? [];
    const others = blind.filter((id) => !groupIds.includes(id));
    sendConsole({ kind: 'blind', groupIds: on ? [...others, ...groupIds] : others });
  },
  /** 0 to 1, for every program. */
  setProgramAudioVolume: (volume: number) => sendConsole({ kind: 'audioVolume', value: volume }),
  /** The volume stays. */
  setProgramAudioMuted: (muted: boolean) => sendConsole({ kind: 'audioMute', on: muted }),
  /** See `state/lock.ts`. */
  setLocked: (locked: boolean) => {
    useUiStore.getState().setLocked(locked);
    sendConsole({ kind: 'lock', on: locked });
  },
};
