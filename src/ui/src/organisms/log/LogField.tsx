import { useLayoutEffect, useRef, useState } from 'react';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { cx } from '../../lib/cx';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import { useLogStore } from '../../state/log';
import { useUiStore } from '../../state/uiStore';

/** Closer than this counts as scrolled to the end. */
const AT_THE_END_PX = 8;

/**
 * The Log of this session. It follows new lines until the user scrolls up. While the end is visible all lines
 * count as seen, which clears the warning in the status bar.
 */
export function LogField() {
  const logEntries = useLogStore((s) => s.entries);
  const revealedSeq = useUiStore((s) => s.revealedLogSeq);
  const seeLog = useUiStore((s) => s.seeLog);
  const revealedLine = useRef<HTMLLIElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const [follows, setFollows] = useState(true);
  const newestSeq = logEntries[logEntries.length - 1]?.seq ?? 0;
  // Before the paint, so a line that is seen at once does not flash the warning.
  useLayoutEffect(() => {
    if (!follows) return;
    body.current?.scrollTo({ top: body.current.scrollHeight });
    seeLog(newestSeq);
  }, [follows, newestSeq, seeLog]);
  useLayoutEffect(() => {
    revealedLine.current?.scrollIntoView({ block: 'nearest' });
  }, [revealedSeq]);

  return (
    <>
      <WorkspaceBar>
        <WorkspaceBarTitle kind="log" />
      </WorkspaceBar>
      <div
        ref={body}
        className="log-field-body"
        onScroll={(e) => {
          const { scrollHeight, scrollTop, clientHeight } = e.currentTarget;
          setFollows(scrollHeight - scrollTop - clientHeight < AT_THE_END_PX);
        }}
      >
        {logEntries.length === 0 ? null : (
          <ul className="log-list" aria-label="Session log">
            {logEntries.map((e) => (
              <li
                key={e.seq}
                ref={e.seq === revealedSeq ? revealedLine : undefined}
                className={cx('log-line', e.seq === revealedSeq && 'is-revealed')}
              >
                <span className="log-time shortens mono">{e.time}</span>
                <span className="log-cat shortens">{e.category}</span>
                <span className={cx('log-msg', e.kind === 'error' && 'is-error')}>{e.message}</span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </>
  );
}
