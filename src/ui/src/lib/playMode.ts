import type { PlayMode } from '../protocol/wireTypes';

/** In menu order. */
export const PLAY_MODES: readonly PlayMode[] = ['once', 'loop', 'next', 'previous'];

/** For menus and tooltips. */
export const PLAY_MODE_TITLE: Record<PlayMode, string> = {
  once: 'Plays once, then the track follows the arrangement',
  loop: 'Repeats until stopped',
  next: 'Then plays the next clip below',
  previous: 'Then plays the next clip above',
};
