import type { ReactNode } from 'react';
import { Button } from '../atoms/Button';

/** Opens or closes something, with `aria-expanded`. The caller draws the chevron and brings the class. */
export function DisclosureButton({
  expanded,
  onToggle,
  className,
  title,
  label,
  disabled,
  children,
}: {
  expanded: boolean;
  onToggle: () => void;
  className: string;
  title?: string;
  /** For a button without visible text. */
  label?: string;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <Button
      className={className}
      expanded={expanded}
      label={label}
      title={title}
      disabled={disabled}
      onClick={onToggle}
    >
      {children}
    </Button>
  );
}
