import { ShortcutLayer, useShortcut } from '../keyboard/shortcuts';
import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from 'react';
import { createPortal } from 'react-dom';
import { observeSize } from '../hooks/observeSize';

/**
 * Keeps the menu inside the window with a margin of 8px. If it does not fit below its trigger, it goes above
 * it (`above`), so it never covers the trigger.
 */
function clampFixedPos(
  x: number,
  y: number,
  width: number,
  height: number,
  above?: number,
): { left: number; top: number } {
  const maxLeft = window.innerWidth - width - 8;
  const maxTop = window.innerHeight - height - 8;
  const flipped = above !== undefined && y > maxTop && above - height - 2 >= 8;
  return {
    left: Math.max(8, Math.min(x, maxLeft)),
    top: flipped ? above - height - 2 : Math.max(8, Math.min(y, maxTop)),
  };
}

/**
 * The open menus in order. A press in a menu opened from another one is not outside of the lower one, and
 * Escape closes only the top one.
 */
const openMenus: RefObject<HTMLElement | null>[] = [];

/** Whether the target lies in this menu or in one opened over it. */
function inMenuOrAbove(menu: RefObject<HTMLElement | null>, target: Node): boolean {
  const at = openMenus.indexOf(menu);
  return openMenus.slice(Math.max(0, at)).some((open) => open.current?.contains(target));
}

/** In the capture phase, before the shortcuts of the graph. */
function useFloatingDismiss(
  onClose: () => void,
  rootRef: RefObject<HTMLElement | null>,
  opts?: {
    /** A press inside these elements does not count as outside, e.g. on the open trigger. */
    ignoreRefs?: readonly RefObject<HTMLElement | null>[];
    /** Defaults to `onClose`. */
    onEscape?: () => void;
  },
): void {
  useEffect(() => {
    openMenus.push(rootRef);
    return () => {
      openMenus.splice(openMenus.indexOf(rootRef), 1);
    };
  }, [rootRef]);
  useShortcut(ShortcutLayer.menu, (e) => {
    if (e.code !== 'Escape' || openMenus.at(-1) !== rootRef) return false;
    (opts?.onEscape ?? onClose)();
    return true;
  });
  const onPointer = useEffectEvent((e: PointerEvent) => {
    const t = e.target as Node;
    if (inMenuOrAbove(rootRef, t)) return;
    if (opts?.ignoreRefs?.some((r) => r.current?.contains(t))) return;
    onClose();
  });
  useEffect(() => {
    const listener = (e: PointerEvent) => onPointer(e);
    window.addEventListener('pointerdown', listener, true);
    return () => window.removeEventListener('pointerdown', listener, true);
  }, []);
}

/**
 * The base of every menu: portal, position and closing. The position is measured before the first paint. If
 * the menu changes its size while open, it only moves when it does not fit, so a search field in it keeps
 * still.
 */
export function FloatingMenu({
  x,
  y,
  className,
  role = 'menu',
  ariaLabel,
  id,
  onClose,
  onEscape,
  ignoreRefs,
  portal = true,
  above,
  style: styleExtra,
  children,
}: {
  x: number;
  y: number;
  className: string;
  role?: string;
  ariaLabel?: string;
  id?: string;
  onClose: () => void;
  onEscape?: () => void;
  ignoreRefs?: readonly RefObject<HTMLElement | null>[];
  /** false renders in place. */
  portal?: boolean;
  /** The top of the trigger, for a menu that has to open above it. */
  above?: number;
  style?: CSSProperties;
  children: ReactNode;
}) {
  const rootRef = useRef<HTMLDivElement>(null);
  useFloatingDismiss(onClose, rootRef, { ignoreRefs, onEscape });
  const [pos, setPos] = useState(() => clampFixedPos(x, y, 0, 0));
  useLayoutEffect(() => {
    const el = rootRef.current;
    if (!el) return;
    let shown = clampFixedPos(x, y, el.offsetWidth, el.offsetHeight, above);
    setPos(shown);
    // Filtered lists and pickers change size while open.
    return observeSize([el], () => {
      shown = clampFixedPos(shown.left, shown.top, el.offsetWidth, el.offsetHeight);
      setPos(shown);
    });
  }, [x, y, above]);
  const style: CSSProperties = { left: pos.left, top: pos.top, ...styleExtra };

  const node = (
    <div
      ref={rootRef}
      id={id}
      className={className}
      style={style}
      role={role}
      aria-label={ariaLabel}
      onPointerDown={(e) => e.stopPropagation()}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {children}
    </div>
  );

  return portal ? createPortal(node, document.body) : node;
}
