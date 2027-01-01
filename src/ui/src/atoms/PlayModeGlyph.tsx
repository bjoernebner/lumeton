import type { PlayMode } from '../protocol/wireTypes';

/** On a 10px square. */
const PLAY_MODE_PATHS: Record<PlayMode, readonly string[]> = {
  once: ['M2.5 1.5 L8.5 5 L2.5 8.5 Z'],
  loop: ['M8.3 5.6 A3.4 3.4 0 1 1 6.8 2.1', 'M4.9 0.9 L7.1 2.2 L5.6 4.2'],
  next: ['M1.5 5 H8.2', 'M5.4 2.2 L8.2 5 L5.4 7.8'],
  previous: ['M8.5 5 H1.8', 'M4.6 2.2 L1.8 5 L4.6 7.8'],
};

/** How a perform clip plays on. */
export function PlayModeGlyph({ play }: { play: PlayMode }) {
  return (
    <svg className="play-mode-glyph" viewBox="0 0 10 10" width="10" height="10" aria-hidden>
      {PLAY_MODE_PATHS[play].map((d) => (
        <path key={d} d={d} />
      ))}
    </svg>
  );
}
