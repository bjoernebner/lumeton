/**
 * The sign for a problem, with the reason in its tooltip. The same everywhere. Without a `title` the element
 * around it says the reason.
 */
export function WarningMark({ title }: { title?: string }) {
  return (
    <span className="warning-mark" title={title} role="img" aria-label={title}>
      <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden>
        <path
          className="warning-mark-frame"
          d="M8 1.6 L15 14.2 H1 Z"
          strokeWidth="1.5"
          strokeLinejoin="round"
        />
        <rect className="warning-mark-sign" x="7.25" y="5.6" width="1.5" height="4.6" rx="0.6" />
        <circle className="warning-mark-sign" cx="8" cy="12.1" r="0.9" />
      </svg>
    </span>
  );
}
