import { createStore, type StoreApi } from 'zustand/vanilla';
import type {
  BankFrame,
  ControllerInputView,
  ParameterSample,
  DmxOutputView,
  EffectPreviewView,
  FixturePreview,
  FxChainView,
  LiveMessage,
  LiveMixer,
  MidiInput,
  MidiInputStatus,
  TrackPerformView,
} from '../protocol/wireTypes';
import { sameDmxOutputs } from '../lib/dmxOutput';
import {
  sameBankFrame,
  sameControllerInputs,
  sameMidiInputStatus,
  sameMidiInputs,
} from '../lib/midiInput';
import {
  keepLiveControls,
  sameFxChain,
  sameLiveMixer,
  samePreviews,
  sameTexts,
} from './liveEquality';

/** The engine's live stream, once per screen frame. */
export interface LiveState {
  readonly playing: boolean;
  /** With a tempo from tap, the MIDI clock or Link the audio of the program is silent. */
  readonly audioRests: boolean;
  /** In beats. */
  readonly playhead: number;
  readonly playheadSeconds: number;
  /**
   * The beat of the pads, their effects and the metronome: that of the program, or of a tempo from outside.
   */
  readonly tempoBeat: number;
  /** The tempo Lumeton plays at. */
  readonly bpm: number;
  /** The meter at the playhead. */
  readonly meterNumerator: number;
  readonly meterDenominator: number;
  /** `tempoBeat` within its bar, for the metronome lamps. */
  readonly beatInBar: number;
  /** Where a waiting seek will land. */
  readonly jumpBeat: number | null;
  /** Tracks without an entry follow the arrangement. */
  readonly performs: readonly TrackPerformView[];
  /** The console is kept on this computer and not in the show. */
  readonly blackout: boolean;
  /** 0 to 1, for every program. */
  readonly audioVolume: number;
  readonly audioMuted: boolean;
  /** Read back from the outgoing DMX bytes. */
  readonly fixturePreviews: readonly FixturePreview[];
  /** The light that Blackout holds back; null while it is off. */
  readonly showPreviews: readonly FixturePreview[] | null;
  readonly liveControls: readonly ParameterSample[];
  /** The measured frame rate; the setting is `session.prefs.tickHz`. */
  readonly tickHz: number;
  /** In the order of the list in Settings. */
  readonly dmxOutputs: readonly DmxOutputView[];
  /** One sentence per USB interface that cannot be used. */
  readonly unusableDmxDevices: readonly string[];
  /** Lumeton's own input comes first (not on Windows). */
  readonly midiInputs: readonly MidiInput[];
  /** Its count changes while data comes in. */
  readonly programControlInput: MidiInputStatus;
  readonly dawInput: MidiInputStatus;
  /** In the order of the prefs. */
  readonly controllerInputs: readonly ControllerInputView[];
  /** Null while no controller is connected. */
  readonly bank: BankFrame | null;
  /** Includes what a controller moves in a running gesture. */
  readonly mixer: LiveMixer;
  readonly audioError: string | null;
  /** Why the light comes too late; null while the engine keeps up. */
  readonly engineBehind: string | null;
  /** Null while no capability has the focus. */
  readonly fxChain: FxChainView | null;
  /** Null while no effect is previewed. */
  readonly effectPreview: EffectPreviewView | null;
  /** The same in every window; not saved. */
  readonly blindGroupIds: readonly string[];
  /** Null while no group is blind. */
  readonly blindPreviews: readonly FixturePreview[] | null;
  /** Null without a focus or a blind group. */
  readonly blindFxChain: FxChainView | null;
  /**
   * The mix that `monitor` shows. It switches to `blind` when the first group goes blind and back when the
   * last one leaves (`followedMix`); in between the user chooses.
   */
  readonly shownMix: StageMix;
}

export type LiveStore = StoreApi<LiveState>;

/** The whole show, or only the blind groups. */
export type StageMix = 'output' | 'blind';

const NO_PREVIEWS: readonly FixturePreview[] = [];

export function mixFxChain(live: LiveState, mix: StageMix): FxChainView | null {
  return mix === 'blind' ? live.blindFxChain : live.fxChain;
}

/**
 * Follows the live messages and not the list of blind groups, so the stage is not dark for the frame in
 * between.
 */
function followedMix(before: LiveState, next: LiveState): StageMix {
  if (before.blindPreviews === null && next.blindPreviews !== null) return 'blind';
  if (before.blindPreviews !== null && next.blindPreviews === null) return 'output';
  return before.shownMix;
}

/** For the stage and the FX Chain of `monitor`. */
export function showMix(store: LiveStore, mix: StageMix) {
  store.setState({ shownMix: mix });
}

/** Without a blind group the blind mix is dark. Blackout does not affect this view. */
export function shownPreviews(live: LiveState): readonly FixturePreview[] {
  if (live.shownMix === 'blind') return live.blindPreviews ?? NO_PREVIEWS;
  return live.showPreviews ?? live.fixturePreviews;
}

export function trackPerform(live: LiveState, trackId: string): TrackPerformView | undefined {
  return live.performs.find((item) => item.trackId === trackId);
}

/** A perform clip plays instead of the arrangement. */
export function trackOverridden(live: LiveState, trackId: string): boolean {
  return (trackPerform(live, trackId)?.row ?? null) !== null;
}

function liveState(live: LiveMessage): Omit<LiveState, 'shownMix'> {
  return {
    playing: live.playing,
    audioRests: live.audioRests,
    playhead: live.beat,
    playheadSeconds: live.seconds,
    tempoBeat: live.tempoBeat,
    bpm: live.bpm,
    meterNumerator: live.meterNumerator,
    meterDenominator: live.meterDenominator,
    beatInBar: live.beatInBar,
    jumpBeat: live.jumpBeat,
    performs: live.performs,
    blackout: live.blackout,
    audioVolume: live.audioVolume,
    audioMuted: live.audioMuted,
    fixturePreviews: live.previews,
    showPreviews: live.showPreviews,
    liveControls: live.parameters,
    tickHz: live.tickHz,
    dmxOutputs: live.dmxOutputs,
    unusableDmxDevices: live.unusableDmxDevices,
    midiInputs: live.midiInputs,
    programControlInput: live.programControlInput,
    dawInput: live.dawInput,
    controllerInputs: live.controllerInputs,
    bank: live.bank,
    mixer: live.mixer,
    audioError: live.audioError,
    engineBehind: live.engineBehind,
    fxChain: live.fxChain,
    effectPreview: live.effectPreview,
    blindGroupIds: live.blindGroupIds,
    blindPreviews: live.blind?.previews ?? null,
    blindFxChain: live.blind?.fxChain ?? null,
  };
}

export function createLiveStore(first: LiveMessage): LiveStore {
  return createStore<LiveState>(() => ({ ...liveState(first), shownMix: 'output' }));
}

// Unchanged arrays keep their reference, so their readers skip the frame.
export function applyLive(store: LiveStore, live: LiveMessage) {
  store.setState((s) => {
    const next = { ...liveState(live), shownMix: s.shownMix };
    return {
      ...next,
      shownMix: followedMix(s, next),
      fixturePreviews: samePreviews(s.fixturePreviews, next.fixturePreviews)
        ? s.fixturePreviews
        : next.fixturePreviews,
      showPreviews: keepPreviews(s.showPreviews, next.showPreviews),
      liveControls: keepLiveControls(s.liveControls, next.liveControls),
      dmxOutputs: sameDmxOutputs(s.dmxOutputs, next.dmxOutputs) ? s.dmxOutputs : next.dmxOutputs,
      unusableDmxDevices: sameTexts(s.unusableDmxDevices, next.unusableDmxDevices)
        ? s.unusableDmxDevices
        : next.unusableDmxDevices,
      midiInputs: sameMidiInputs(s.midiInputs, next.midiInputs) ? s.midiInputs : next.midiInputs,
      programControlInput: sameMidiInputStatus(s.programControlInput, next.programControlInput)
        ? s.programControlInput
        : next.programControlInput,
      dawInput: sameMidiInputStatus(s.dawInput, next.dawInput) ? s.dawInput : next.dawInput,
      controllerInputs: sameControllerInputs(s.controllerInputs, next.controllerInputs)
        ? s.controllerInputs
        : next.controllerInputs,
      bank: sameBankFrame(s.bank, next.bank) ? s.bank : next.bank,
      mixer: sameLiveMixer(s.mixer, next.mixer) ? s.mixer : next.mixer,
      fxChain: sameFxChain(s.fxChain, next.fxChain) ? s.fxChain : next.fxChain,
      blindGroupIds: sameTexts(s.blindGroupIds, next.blindGroupIds)
        ? s.blindGroupIds
        : next.blindGroupIds,
      blindPreviews: keepPreviews(s.blindPreviews, next.blindPreviews),
      blindFxChain: sameFxChain(s.blindFxChain, next.blindFxChain)
        ? s.blindFxChain
        : next.blindFxChain,
    };
  });
}

function keepPreviews(
  previous: readonly FixturePreview[] | null,
  next: readonly FixturePreview[] | null,
): readonly FixturePreview[] | null {
  return previous && next && samePreviews(previous, next) ? previous : next;
}
