/** Marks a cycle control, whose value is the length of one cycle. */
export function CycleGlyph() {
  return (
    <svg className="cycle-glyph" viewBox="0 0 12 12" width="12" height="12" aria-hidden>
      <circle cx="6" cy="6" r="4.6" fill="none" stroke="currentColor" strokeWidth="1.3" />
      <path
        d="M6 3.4V6l2 1.2"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.3"
        strokeLinecap="round"
      />
    </svg>
  );
}
