import { useRef, useState, type KeyboardEvent } from 'react';
import { useBlurOnPressOutside } from '../hooks/useBlurOnPressOutside';
import { holdsCommandKey } from '../lib/commandKey';

/**
 * `CommitField` for several lines: Enter breaks the line, Ctrl+Enter or a click away commits, Escape resets.
 */
export function CommitTextArea({
  value,
  onCommit,
  className,
  ariaLabel,
  title,
  placeholder,
}: {
  value: string;
  /** Gets the trimmed text if it changed. */
  onCommit: (text: string) => void;
  className?: string;
  ariaLabel: string;
  title?: string;
  placeholder?: string;
}) {
  const [draft, setDraft] = useState(value);
  // A new `value`, from the engine or undo, replaces the draft.
  const [draftBase, setDraftBase] = useState(value);
  if (value !== draftBase) {
    setDraftBase(value);
    setDraft(value);
  }
  const fieldRef = useRef<HTMLTextAreaElement>(null);
  useBlurOnPressOutside(fieldRef);
  const skippingBlur = useRef(false);
  // Ctrl+Enter has committed, so the blur that follows must not send the same text again.
  const committed = useRef(false);

  const commit = () => {
    const trimmed = draft.trim();
    if (trimmed !== value.trim()) onCommit(trimmed);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    e.stopPropagation();
    if (e.key === 'Enter' && holdsCommandKey(e)) {
      e.preventDefault();
      commit();
      committed.current = true;
      fieldRef.current?.blur();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      setDraft(value);
      // The blur that follows still sees the draft and must not commit it.
      skippingBlur.current = true;
      fieldRef.current?.blur();
    }
  };

  return (
    <textarea
      ref={fieldRef}
      className={className}
      value={draft}
      placeholder={placeholder}
      aria-label={ariaLabel}
      title={title}
      rows={3}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        if (skippingBlur.current) {
          skippingBlur.current = false;
          return;
        }
        if (committed.current) committed.current = false;
        else commit();
      }}
      onKeyDown={onKeyDown}
    />
  );
}
