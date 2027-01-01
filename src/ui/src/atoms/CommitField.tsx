import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { useBlurOnPressOutside } from '../hooks/useBlurOnPressOutside';
import { useRefusedText } from '../hooks/refusedText';

/**
 * A text field that commits its whole value. Enter and blur commit; Escape calls `onEscape` or resets. A text
 * that `check` refuses goes back to `value`, and the Log says why. Styled by className: `value-field` or
 * `inline-edit-field`.
 */
export function CommitField({
  value,
  onCommit,
  check,
  sanitize,
  disabled,
  className,
  ariaLabel,
  title,
  placeholder,
  autoFocus,
  selectOnMount,
  onEscape,
  onBlurDone,
  commitUnchanged,
  pinnedAcross,
}: {
  value: string;
  /** Gets the trimmed text if it is valid and changed (see `commitUnchanged`). */
  onCommit: (name: string) => void;
  /** The name of the field for the Log, and why a text is refused, or null. */
  check?: { field: string; refusal: (text: string) => string | null };
  /** Cleans up the text while typing, e.g. line breaks. */
  sanitize?: (raw: string) => string;
  disabled?: boolean;
  className?: string;
  ariaLabel: string;
  title?: string;
  placeholder?: string;
  autoFocus?: boolean;
  selectOnMount?: boolean;
  /** Escape closes the editor without a commit. */
  onEscape?: () => void;
  /** After every blur, also after Escape. Inline editors close here. */
  onBlurDone?: () => void;
  /** Also commits an unchanged text, for a proposed name that only exists once it is confirmed. */
  commitUnchanged?: boolean;
  /**
   * For a field in a sticky column, like the track heads of Arrange. Focusing it would make Chromium scroll
   * sideways to where the column stands without sticking.
   */
  pinnedAcross?: boolean;
}) {
  const [draft, setDraft] = useState(value);
  // A new `value`, from the engine or another client, replaces the draft.
  const [draftBase, setDraftBase] = useState(value);
  if (value !== draftBase) {
    setDraftBase(value);
    setDraft(value);
  }
  const inputRef = useRef<HTMLInputElement>(null);
  useBlurOnPressOutside(inputRef);
  const skippingBlur = useRef(false);
  // Enter has committed, so the blur that follows must not send the same value again.
  const committed = useRef(false);

  useEffect(() => {
    if (!autoFocus && !selectOnMount) return;
    const el = inputRef.current;
    if (!el || disabled) return;
    if (autoFocus) {
      if (pinnedAcross) focusKeepingScrollAcross(el);
      else el.focus();
    }
    if (selectOnMount) el.select();
  }, [autoFocus, selectOnMount, disabled, pinnedAcross]);

  const report = useRefusedText();

  const commit = () => {
    if (disabled) return;
    const trimmed = draft.trim();
    if (!commitUnchanged && trimmed === value.trim()) return;
    const reason = check?.refusal(draft) ?? null;
    if (check && reason) {
      setDraft(value);
      report(check.field, trimmed, reason);
      return;
    }
    onCommit(trimmed);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    e.stopPropagation();
    if (e.key === 'Enter') {
      e.preventDefault();
      commit();
      committed.current = true;
      inputRef.current?.blur();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      setDraft(value);
      // The blur that follows still sees the draft and must not commit it.
      skippingBlur.current = true;
      if (onEscape) {
        onEscape();
        return;
      }
      inputRef.current?.blur();
      onBlurDone?.();
    }
  };

  return (
    <input
      ref={inputRef}
      type="text"
      className={className}
      value={draft}
      disabled={disabled}
      placeholder={placeholder}
      aria-label={ariaLabel}
      title={title}
      onChange={(e) => setDraft(sanitize ? sanitize(e.target.value) : e.target.value)}
      onBlur={() => {
        if (skippingBlur.current) {
          skippingBlur.current = false;
          return;
        }
        if (committed.current) committed.current = false;
        else commit();
        onBlurDone?.();
      }}
      onKeyDown={onKeyDown}
    />
  );
}

/** Restores the horizontal scroll position of every parent. */
function focusKeepingScrollAcross(el: HTMLElement) {
  const scrolls: { box: Element; left: number }[] = [];
  for (let box = el.parentElement; box; box = box.parentElement) {
    if (box.scrollWidth > box.clientWidth) scrolls.push({ box, left: box.scrollLeft });
  }
  el.focus();
  for (const { box, left } of scrolls) box.scrollLeft = left;
}
