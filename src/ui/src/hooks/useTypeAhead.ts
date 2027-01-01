import { useRef } from 'react';
import { isTypingTarget, ShortcutLayer, useShortcut } from '../keyboard/shortcuts';

/** The longest pause between two characters of one text. */
const SAME_TEXT_MS = 1000;

/**
 * Jumps to an entry of an open list while typing. `onType` gets the text so far in lower case. A space counts
 * only inside a text, otherwise it stays Play.
 */
export function useTypeAhead(onType: (text: string) => void) {
  const typed = useRef({ text: '', at: 0 });
  useShortcut(ShortcutLayer.menu, (e) => {
    if (e.key.length !== 1 || e.ctrlKey || e.metaKey || e.altKey || isTypingTarget(e.target)) {
      return false;
    }
    const before = e.timeStamp - typed.current.at < SAME_TEXT_MS ? typed.current.text : '';
    if (e.key === ' ' && before === '') return false;
    const text = before + e.key.toLowerCase();
    typed.current = { text, at: e.timeStamp };
    onType(text);
    return true;
  });
}
