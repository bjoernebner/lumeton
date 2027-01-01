import { useHoverTooltip } from '../hooks/useHoverTooltip';
import { Tooltip } from './Tooltip';

/** Explains a setting or names its limitations, one per line of the tooltip. */
export function InfoMark({ text }: { text: string }) {
  const tooltip = useHoverTooltip(true);
  return (
    <span className="info-mark" role="img" aria-label={text} {...tooltip.handlers}>
      <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden>
        <circle className="info-mark-ring" cx="8" cy="8" r="6.6" strokeWidth="1.3" />
        <circle className="info-mark-sign" cx="8" cy="5" r="0.95" />
        <rect className="info-mark-sign" x="7.3" y="6.9" width="1.4" height="4.6" rx="0.6" />
      </svg>
      {tooltip.anchor && <Tooltip anchor={tooltip.anchor} text={text} />}
    </span>
  );
}
