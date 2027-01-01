/** Marks a Control, whose value each clip sets and a MIDI knob may turn. */
export function KnobGlyph() {
  return (
    <svg className="knob-glyph" viewBox="0 0 12 12" width="12" height="12" aria-hidden>
      <circle cx="6" cy="6" r="4.6" fill="none" stroke="currentColor" strokeWidth="1.3" />
      <path d="M6 6V1.8" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
    </svg>
  );
}
