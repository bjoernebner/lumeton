import { CommitField } from '../atoms/CommitField';
import { nameError, oneLine } from '../lib/textFields';

const NAME_CHECK = { field: 'Name', refusal: nameError };

/**
 * The field for a name: one line, trimmed. An empty name is refused, and the Log says why. Enter or blur
 * commits, Escape resets.
 */
export function NameField({
  value,
  onCommit,
  className,
  ariaLabel,
  title,
  placeholder,
  disabled,
  autoFocus,
  selectOnMount,
  onEscape,
  onBlurDone,
  pinnedAcross,
}: {
  value: string;
  /** Only called when the name changed. */
  onCommit: (name: string) => void;
  className?: string;
  ariaLabel: string;
  title?: string;
  placeholder?: string;
  disabled?: boolean;
  autoFocus?: boolean;
  selectOnMount?: boolean;
  onEscape?: () => void;
  onBlurDone?: () => void;
  /** See `CommitField`. */
  pinnedAcross?: boolean;
}) {
  return (
    <CommitField
      value={value}
      className={className}
      ariaLabel={ariaLabel}
      title={title}
      placeholder={placeholder}
      disabled={disabled}
      autoFocus={autoFocus}
      selectOnMount={selectOnMount}
      sanitize={oneLine}
      check={NAME_CHECK}
      onCommit={onCommit}
      onEscape={onEscape}
      onBlurDone={onBlurDone}
      pinnedAcross={pinnedAcross}
    />
  );
}
