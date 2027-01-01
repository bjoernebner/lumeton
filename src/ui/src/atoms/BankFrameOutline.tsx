/**
 * The outline around the tracks and rows that the MIDI controllers play. In pixels of its parent, and it
 * never takes the pointer.
 */
export function BankFrameOutline({
  left,
  top,
  width,
  height,
}: {
  left: number;
  top: number;
  width: number;
  /** `100%` fills the parent. */
  height: number | '100%';
}) {
  return <div className="bank-frame-outline" style={{ left, top, width, height }} aria-hidden />;
}
