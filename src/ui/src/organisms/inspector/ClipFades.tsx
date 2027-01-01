import { formatBarLength, parseBarLength } from '../../lib/meter';
import { NumberField } from '../../molecules/NumberField';
import { NumberFieldGroup } from '../../molecules/NumberFieldGroup';
import type { Clip } from '../../protocol/wireTypes';

/** Both fades in one field, in quarter beats. Each reaches at most to the other. */
export function ClipFades({
  clip,
  barBeats,
  onChange,
}: {
  clip: Clip;
  barBeats: number;
  onChange: (clip: Clip) => void;
}) {
  const fade = (side: 'fadeIn' | 'fadeOut', title: string) => (
    <NumberField
      form="part"
      partName={side === 'fadeIn' ? 'in' : 'out'}
      value={clip[side] * 4}
      min={0}
      max={(clip.length - clip[side === 'fadeIn' ? 'fadeOut' : 'fadeIn']) * 4}
      format={(quarters) => formatBarLength(quarters / 4, barBeats)}
      parse={(text) => {
        const beats = parseBarLength(text, barBeats);
        return beats === null ? null : beats * 4;
      }}
      ariaLabel={title}
      title={title}
      onChange={(quarters) => onChange({ ...clip, [side]: quarters / 4 })}
    />
  );
  return (
    <NumberFieldGroup ariaLabel="Fades">
      {fade('fadeIn', 'Fade in')}
      {fade('fadeOut', 'Fade out')}
    </NumberFieldGroup>
  );
}
