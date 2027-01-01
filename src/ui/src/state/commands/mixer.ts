import { neutralOf, type TrackMixerValue } from '../../lib/mixerKnobs';
import { copyWithMixerDrafts, effectGroups, turnedMixerValues } from '../../show/liveControls';
import { allGroups } from '../../show/showLookup';
import { sendGestureCommand } from '../connection';
import { endGesture, engineState, streamMixer } from './context';

/**
 * The mixer values saved with the show. They stream while they move; `endGesture` makes everything a gesture
 * changed one undo step.
 */
export const mixerCommands = {
  /** 0 to 1. */
  setBlend: (groupId: string, blend: number) =>
    streamMixer({ knob: 'blend', groupId }, blend, { kind: 'blend', groupId, value: blend }),
  /** A factor from the steps in the catalog. */
  setSpeed: (groupId: string, speed: number) =>
    streamMixer({ knob: 'speed', groupId }, speed, { kind: 'speed', groupId, value: speed }),
  /** A factor, 1 is neutral. */
  setScale: (groupId: string, scale: number) =>
    streamMixer({ knob: 'scale', groupId }, scale, { kind: 'scale', groupId, value: scale }),
  setTrackMixerValue: (groupId: string, knob: TrackMixerValue, value: number) => {
    if (knob === 'blend') mixerCommands.setBlend(groupId, value);
    else if (knob === 'speed') mixerCommands.setSpeed(groupId, value);
    else mixerCommands.setScale(groupId, value);
  },
  /** 0 to 1. */
  setMasterDim: (level: number) =>
    streamMixer({ knob: 'masterDim' }, level, { kind: 'masterDim', value: level }),
  /** A factor from the steps in the catalog. */
  setMasterSpeed: (speed: number) =>
    streamMixer({ knob: 'masterSpeed' }, speed, { kind: 'masterSpeed', value: speed }),
  /** A fraction of a turn, may be negative. */
  setMasterHue: (turn: number) =>
    streamMixer({ knob: 'masterHue' }, turn, { kind: 'masterHue', value: turn }),
  /** For Alt during a drag. Part of the running gesture. */
  setOnEveryTrack: (knob: TrackMixerValue, value: number) => {
    const state = engineState();
    if (!state) return;
    for (const group of effectGroups(allGroups(state.show))) {
      mixerCommands.setTrackMixerValue(group.id, knob, value);
    }
  },
  /** Reset All: every track that is not neutral, as one undo step. */
  resetOnEveryTrack: (knob: TrackMixerValue) => {
    const state = engineState();
    if (!state) return;
    const turned = turnedMixerValues(allGroups(state.show), state.mixerDrafts, knob);
    if (turned.length === 0) return;
    for (const groupId of turned) mixerCommands.setTrackMixerValue(groupId, knob, neutralOf(knob));
    endGesture();
  },
  /**
   * For Alt with a click and Reset All. A switch would be an undo step of its own, so this puts the groups in
   * one gesture.
   */
  setOnEveryGroup: (switchName: 'muted' | 'soloed', on: boolean) => {
    const state = engineState();
    if (!state) return;
    const changed = allGroups(state.show).filter((group) => group[switchName] !== on);
    if (changed.length === 0) return;
    for (const group of changed) {
      sendGestureCommand('group.put', {
        ...copyWithMixerDrafts(group, state.mixerDrafts),
        [switchName]: on,
      });
    }
    endGesture();
  },
};
