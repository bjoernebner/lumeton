import { CommitField } from '../../atoms/CommitField';
import { withFittedFades } from '../../lib/clipFade';
import { QUARTER_BEAT } from '../../lib/grid';
import { barLengthError, formatBarLength, parseBarLength } from '../../lib/meter';
import type { Clip } from '../../protocol/wireTypes';

/** As bar.beat.quarter. The fades of a shorter clip shrink too. */
export function ClipLength({
  clip,
  barBeats,
  onChange,
}: {
  clip: Clip;
  barBeats: number;
  /** With the fitted fades. */
  onChange: (clip: Clip) => void;
}) {
  return (
    <CommitField
      className="value-field"
      value={formatBarLength(clip.length, barBeats)}
      ariaLabel="Clip length as bar.beat.quarter"
      check={{
        field: 'Clip length',
        refusal: (text) => barLengthError(text, barBeats, QUARTER_BEAT),
      }}
      onCommit={(text) => {
        const length = parseBarLength(text, barBeats);
        if (length !== null) onChange(withFittedFades({ ...clip, length }, 'fadeOut'));
      }}
    />
  );
}
