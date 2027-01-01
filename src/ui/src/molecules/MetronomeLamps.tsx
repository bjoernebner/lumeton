import { Lamp } from '../atoms/Lamp';

/**
 * The first lamp flashes on the first beat of a bar, the second on every beat. The engine counts the beats in
 * the meter at the playhead.
 */
export function MetronomeLamps({ beatInBar, playing }: { beatInBar: number; playing: boolean }) {
  const beat = Math.floor(beatInBar);
  const phase = beatInBar - beat;
  // A fifth of a beat, about 100 ms at 120 BPM.
  const lit = playing && phase < 0.2;
  return (
    <div className="metronome-lamps" aria-hidden>
      <Lamp on={lit && beat === 0} />
      <Lamp on={lit} />
    </div>
  );
}
