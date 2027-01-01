import { cx } from '../lib/cx';

/** Shows a state and is never a switch. White, because colors belong to the tracks. */
export function Lamp({ on, title }: { on: boolean; title?: string }) {
  return <i className={cx('lamp', on && 'is-on')} title={title} aria-hidden />;
}
