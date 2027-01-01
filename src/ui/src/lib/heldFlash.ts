// The end of a flash is caught at the window, because during the flash the focus may move or the button may
// disappear.

/** Also when the window loses the focus, because the key release never arrives then. */
export function whenEnterIsLetGo(onRelease: () => void): void {
  const listening = new AbortController();
  const letGo = () => {
    listening.abort();
    onRelease();
  };
  const { signal } = listening;
  window.addEventListener('keyup', (e) => e.key === 'Enter' && letGo(), { signal, capture: true });
  window.addEventListener('blur', letGo, { signal });
}

/** `key` captures the pointer, so a release counts anywhere. Also called when `key` leaves the page. */
export function whenPointerIsLetGo(key: Element, pointerId: number, onRelease: () => void): void {
  key.setPointerCapture(pointerId);
  const listening = new AbortController();
  window.addEventListener(
    'lostpointercapture',
    (e) => {
      if (e.pointerId !== pointerId) return;
      listening.abort();
      onRelease();
    },
    { signal: listening.signal, capture: true },
  );
}
