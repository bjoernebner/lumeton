import { useEffect, useRef, type ReactNode } from 'react';
import { cx } from '../lib/cx';

/**
 * A modal dialog. Escape calls `onClose`; the last action has the focus, so Enter confirms it. Keys and
 * clicks stay inside, so shortcuts such as Space do not reach the app.
 */
export function ModalDialog({
  title,
  onClose,
  actions,
  wide = false,
  children,
}: {
  title: string;
  onClose: () => void;
  /** The main one last. */
  actions: ReactNode;
  /** For a long list, e.g. the keyboard shortcuts. */
  wide?: boolean;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (dialog && !dialog.open) {
      dialog.showModal();
      dialog.querySelector<HTMLButtonElement>('.modal-dialog-actions button:last-of-type')?.focus();
    }
    return () => dialog?.close();
  }, []);

  return (
    <dialog
      ref={ref}
      className={cx('modal-dialog', wide && 'is-wide')}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onKeyDown={(e) => e.stopPropagation()}
      onKeyUp={(e) => e.stopPropagation()}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      onContextMenu={(e) => e.stopPropagation()}
    >
      <h2 className="modal-dialog-title">{title}</h2>
      <div className="modal-dialog-body">{children}</div>
      <div className="modal-dialog-actions">{actions}</div>
    </dialog>
  );
}
