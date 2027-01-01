export type FoldDirection = 'left' | 'right' | 'up' | 'down';

const PATH: Record<FoldDirection, string> = {
  left: 'M10 4l-4 4 4 4',
  right: 'M6 4l4 4-4 4',
  up: 'M4 10l4-4 4 4',
  down: 'M4 6l4 4 4-4',
};

/** For the fold controls of the shell and the expandable rows of the Browser. */
export function FoldChevron({ direction }: { direction: FoldDirection }) {
  return (
    <svg className="fold-chevron" viewBox="0 0 16 16" width="12" height="12" aria-hidden>
      <path
        d={PATH[direction]}
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
