import type { OutputLampReading } from '../lib/dmxOutput';

/**
 * The state of an output, the same in the status bar and in Settings: off, sending, away or failed. The
 * `midi` chip flashes each time `flashCount` changes; the new key replays the animation.
 */
export function OutputLamp({ tone, word, framesPerSecond, flashCount }: OutputLampReading) {
  const flashes = flashCount !== undefined && flashCount > 0;
  return (
    <span className={`output-lamp is-${tone}`}>
      <span
        key={flashCount}
        className={flashes ? 'output-lamp-light is-flashing' : 'output-lamp-light'}
        aria-hidden
      />
      {word}
      {framesPerSecond !== undefined && (
        <span className="output-lamp-rate mono">{framesPerSecond}/s</span>
      )}
    </span>
  );
}
