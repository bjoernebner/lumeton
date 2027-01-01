import { useEffect, useEffectEvent } from 'react';

/**
 * The order in which a key is handled. One listener on the window asks the layers from high to low until a
 * handler returns true. It runs in the bubble phase, so a focused widget such as a knob comes first.
 */
export const ShortcutLayer = {
  menu: 40,
  /** A wire being drawn, and the edit keys for curve keys, clips and pads. */
  transient: 30,
  /** The graph, the timeline and the stage. */
  center: 20,
  /** Transport, undo, and Delete and Escape for the selection. */
  app: 0,
} as const;

type Layer = (typeof ShortcutLayer)[keyof typeof ShortcutLayer];
type KeyEventType = 'keydown' | 'keyup';
type Handler = (e: KeyboardEvent) => boolean;
type Entry = { layer: Layer; type: KeyEventType; handler: Handler };

const entries = new Set<Entry>();

function dispatch(e: KeyboardEvent) {
  const ordered = [...entries]
    .filter((entry) => entry.type === e.type)
    .sort((a, b) => b.layer - a.layer);
  for (const entry of ordered) {
    if (entry.handler(e)) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
  }
}

function register(entry: Entry): () => void {
  if (entries.size === 0) {
    window.addEventListener('keydown', dispatch);
    window.addEventListener('keyup', dispatch);
  }
  entries.add(entry);
  return () => {
    entries.delete(entry);
    if (entries.size === 0) {
      window.removeEventListener('keydown', dispatch);
      window.removeEventListener('keyup', dispatch);
    }
  };
}

/** Most shortcuts are off while the user types. */
export function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.tagName === 'INPUT' ||
    target.tagName === 'SELECT' ||
    target.tagName === 'TEXTAREA' ||
    target.isContentEditable
  );
}

/** For a key that works even while typing and in dialogs. Only for Blackout. */
export function useKeyEverywhere(handler: Handler): void {
  const onKey = useEffectEvent(handler);
  useEffect(() => {
    const ask = (e: KeyboardEvent) => {
      if (!onKey(e)) return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener('keydown', ask, { capture: true });
    return () => window.removeEventListener('keydown', ask, { capture: true });
  }, []);
}

/** Registers a handler on a layer. The latest handler is always used without registering again. */
export function useShortcut(
  layer: Layer,
  handler: Handler,
  { enabled = true, type = 'keydown' }: { enabled?: boolean; type?: KeyEventType } = {},
): void {
  const onKey = useEffectEvent(handler);
  useEffect(() => {
    if (!enabled) return;
    return register({ layer, type, handler: (e) => onKey(e) });
  }, [layer, type, enabled]);
}
