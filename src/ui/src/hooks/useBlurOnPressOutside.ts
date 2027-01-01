import { useEffect, type RefObject } from 'react';

/**
 * Blurs a text field before anything reacts to a press elsewhere. The browser blurs only afterwards, when the
 * press may have selected another object and removed the field with its text.
 */
export function useBlurOnPressOutside(fieldRef: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const onPress = (e: PointerEvent) => {
      const field = fieldRef.current;
      if (field && document.activeElement === field && e.target !== field) field.blur();
    };
    window.addEventListener('pointerdown', onPress, true);
    return () => window.removeEventListener('pointerdown', onPress, true);
  }, [fieldRef]);
}
