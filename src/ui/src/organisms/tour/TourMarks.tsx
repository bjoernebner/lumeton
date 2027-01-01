import { useRef } from 'react';
import { shownBox, useEachFrame, type TourPlace } from './tourPlaces';

export function TourFrame({ place }: { place: TourPlace }) {
  const ref = useRef<HTMLDivElement>(null);
  useEachFrame(() => {
    const frame = ref.current;
    if (!frame) return;
    const box = shownBox(place);
    frame.hidden = box === null;
    if (!box) return;
    frame.style.translate = `${box.left}px ${box.top}px`;
    frame.style.width = `${box.width}px`;
    frame.style.height = `${box.height}px`;
  });
  return <div ref={ref} className="tour-frame" hidden />;
}

/** Shows the drag of an effect from its row to a pad. */
export function TourDrag({
  from,
  to,
  name,
  color,
}: {
  from: TourPlace;
  to: TourPlace;
  name: string;
  color: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const scrolledTo = useRef<Element | null>(null);
  useEachFrame(() => {
    const clip = ref.current;
    if (!clip) return;
    // The folder opens with the step, so the row is not there in the first frame.
    const row = document.querySelector(from.selector);
    if (row !== null && scrolledTo.current === null) {
      row.scrollIntoView({ block: 'nearest' });
      scrolledTo.current = row;
    }
    const start = shownBox(from);
    const end = shownBox(to);
    clip.hidden = start === null || end === null;
    if (!start || !end) return;
    const startLeft = start.left + ROW_INSET;
    clip.style.left = `${startLeft}px`;
    clip.style.top = `${start.top + start.height / 2}px`;
    clip.style.width = `${end.width}px`;
    clip.style.setProperty('--drag-x', `${end.left - startLeft}px`);
    clip.style.setProperty(
      '--drag-y',
      `${end.top - start.top + (end.height - start.height) / 2}px`,
    );
  });
  return (
    <div ref={ref} className="tour-drag" style={{ background: color }} hidden>
      {name}
    </div>
  );
}

/** From the left edge of the row, in pixels. */
const ROW_INSET = 10;
