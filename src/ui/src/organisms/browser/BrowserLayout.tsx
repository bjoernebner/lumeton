import { useCallback, useLayoutEffect, useRef, type ReactNode } from 'react';
import { EmptyState } from '../../atoms/EmptyState';
import { SearchInput } from '../../atoms/SearchInput';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { useElementSize } from '../../hooks/useElementSize';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import type { BrowserList } from '../../state/uiSlices/browserSlice';
import { useUiStore } from '../../state/uiStore';
import { BROWSER_ROW_H, BROWSER_SEARCH_H } from './layout';

/** The frame of every Browser: the bar with the source, search and filter, then the sections. */
export function BrowserLayout({
  name,
  source,
  search,
  onSearch,
  filter,
  children,
}: {
  /** Identifies the list for its scroll position and names the search (`effects`). */
  name: string;
  /** `sources` in the order `factory | user | show`; only `show` where no library has such entries. */
  source: {
    shown: BrowserList;
    sources: readonly BrowserList[];
    onSwitch?: (source: BrowserList) => void;
  };
  search: string;
  onSearch: (search: string) => void;
  /** Beside the search. */
  filter?: ReactNode;
  children: ReactNode;
}) {
  const setBrowserOpen = useUiStore((s) => s.setBrowserOpen);
  const roomRef = useRef<HTMLDivElement>(null);
  const room = useElementSize(roomRef);
  const rows = Math.max(0, Math.floor(room.height / BROWSER_ROW_H));
  const options = source.sources.map((value) => ({ value, label: value }));

  return (
    <section className="browser">
      <WorkspaceBar
        dock={{ side: 'left', label: 'browser', onFold: () => setBrowserOpen(false) }}
        end={
          <SegmentedControl
            options={options}
            selected={source.shown}
            ariaLabel="Source"
            onSelect={(value) => {
              const picked = source.sources.find((item) => item === value);
              if (picked) source.onSwitch?.(picked);
            }}
          />
        }
      >
        <WorkspaceBarTitle name="browse" />
      </WorkspaceBar>
      <div className="browser-search" style={{ height: BROWSER_SEARCH_H }}>
        <SearchInput value={search} placeholder="Search" ariaLabel="Search" onChange={onSearch} />
        {filter}
      </div>
      <div className="browser-room" ref={roomRef}>
        <BrowserRows
          scrollKey={`${name}/${source.shown}`}
          searching={search !== ''}
          height={rows * BROWSER_ROW_H}
        >
          {children}
        </BrowserRows>
      </div>
    </section>
  );
}

/** A list beside the Browser, e.g. the fixtures. `empty` is shown if it has no rows. */
export function ListBeside({
  scrollKey,
  empty,
  children,
}: {
  scrollKey: string;
  /** Null while it has rows. */
  empty?: string | null;
  children: ReactNode;
}) {
  const roomRef = useRef<HTMLDivElement>(null);
  const room = useElementSize(roomRef);
  const rows = Math.max(0, Math.floor(room.height / BROWSER_ROW_H));
  return (
    <section className="browser list-beside">
      <div className={empty ? 'browser-room is-empty' : 'browser-room'} ref={roomRef}>
        {empty ? (
          <EmptyState>{empty}</EmptyState>
        ) : (
          <BrowserRows scrollKey={scrollKey} searching={false} height={rows * BROWSER_ROW_H}>
            {children}
          </BrowserRows>
        )}
      </div>
    </section>
  );
}

/** Moves on to the nearest whole row, so no row is cut in half. */
function landOnRow(list: HTMLElement) {
  const top = Math.round(list.scrollTop / BROWSER_ROW_H) * BROWSER_ROW_H;
  if (top !== list.scrollTop) list.scrollTo({ top, behavior: 'smooth' });
}

/** Restores its scroll position. */
function BrowserRows({
  scrollKey,
  searching,
  height,
  children,
}: {
  scrollKey: string;
  searching: boolean;
  /** A multiple of the row height. */
  height: number;
  children: ReactNode;
}) {
  const listRef = useRef<HTMLDivElement>(null);
  const setScrollTop = useUiStore((s) => s.setBrowserScrollTop);
  useLayoutEffect(() => {
    const list = listRef.current;
    if (!list || searching) return;
    list.scrollTop = useUiStore.getState().browserScrollTops[scrollKey] ?? 0;
    // Keeps a name field that has just opened in view.
    const focused = document.activeElement;
    if (focused instanceof HTMLElement && list.contains(focused)) {
      focused.scrollIntoView({ block: 'nearest' });
    }
  }, [scrollKey, searching]);
  const keepScrollTop = useCallback(
    (top: number) => {
      if (!searching) setScrollTop(scrollKey, top);
    },
    [scrollKey, searching, setScrollTop],
  );
  return (
    <div
      ref={listRef}
      className="browser-list"
      style={{ height }}
      onScroll={(e) => keepScrollTop(e.currentTarget.scrollTop)}
      onScrollEnd={(e) => landOnRow(e.currentTarget)}
    >
      {children}
    </div>
  );
}
