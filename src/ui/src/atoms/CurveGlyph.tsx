/**
 * The sign for a curve: after the name of a clip that has one, and on the key that switches a value to a
 * curve.
 */
export function CurveGlyph() {
  return (
    <svg className="curve-glyph" viewBox="0 0 12 10" width="12" height="10" aria-hidden>
      <path
        d="M1 8H4L7 2H11"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
