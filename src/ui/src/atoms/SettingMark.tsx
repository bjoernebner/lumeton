import { cx } from '../lib/cx';

/** What a setting of a fixture type shows in the beam. */
export type SettingMarkLook =
  | { readonly kind: 'color'; readonly css: string }
  | { readonly kind: 'image'; readonly picture: string | null }
  | { readonly kind: 'dark' }
  | { readonly kind: 'none' };

/**
 * The mark of a setting in its row: its color, its gobo (the picture, or a dot without one), dark, or empty.
 */
export function SettingMark({ look, className }: { look: SettingMarkLook; className?: string }) {
  switch (look.kind) {
    case 'color':
      return (
        <span
          className={cx('setting-mark', className)}
          style={{ background: look.css }}
          aria-hidden
        />
      );
    case 'image':
      return (
        <span className={cx('setting-mark is-image', className)} aria-hidden>
          {look.picture ? (
            <img src={`data:image/png;base64,${look.picture}`} alt="" />
          ) : (
            <span className="setting-mark-dot" />
          )}
        </span>
      );
    case 'dark':
      return <span className={cx('setting-mark is-dark', className)} aria-hidden />;
    case 'none':
      return <span className={cx('setting-mark', className)} aria-hidden />;
  }
}
