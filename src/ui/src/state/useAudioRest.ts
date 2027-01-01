import { useEngineStore, useLiveStore } from './connectedStores';

const REASONS = {
  midiClock: 'The audio rests while Lumeton follows MIDI clock',
  link: 'The audio rests while Lumeton follows Ableton Link',
  tap: 'The audio rests while Lumeton follows the tapped tempo',
} as const;

/** Why the audio of the program rests, for a tooltip. */
export function useAudioRest(): string | undefined {
  const rests = useLiveStore((s) => s.audioRests);
  const tempoSource = useEngineStore((s) => s.session.prefs.tempo);
  return rests && tempoSource !== 'markers' ? REASONS[tempoSource] : undefined;
}
