/** For the keys that open or close every row of a list. */
export function FoldAllGlyph({ fold }: { fold: boolean }) {
  return (
    <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden>
      <path
        d={
          fold
            ? 'M4.5 2.5 8 6l3.5-3.5M4.5 13.5 8 10l3.5 3.5'
            : 'M4.5 6 8 2.5 11.5 6M4.5 10 8 13.5l3.5-3.5'
        }
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
