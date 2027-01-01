import type { Meta, StoryObj } from '@storybook/react-vite';
import { Fragment } from 'react';
import { ClipFace } from '../../src/molecules/ClipFace';
import { ACCENT_PALETTE } from '../../src/theme/colorPalette';
import { tokenValue } from './tokens';
import './foundations.css';

/** The colors of the panel and what each is for. */
const PANEL: readonly { token: string; purpose: string }[] = [
  {
    token: '--ui-panel-deep',
    purpose:
      'Wells and displays sunk into the panel: time strip, curve field, search field, value fields.',
  },
  {
    token: '--ui-stage-dark',
    purpose: 'Only the room of monitor and the small stage, so the light stands out.',
  },
  {
    token: '--ui-panel-ground',
    purpose: 'The timeline floor under the clips, the legend fields of the mixer.',
  },
  {
    token: '--ui-panel',
    purpose: 'Docks, transport bar, track headers, curve field, status bar.',
  },
  { token: '--ui-panel-raised', purpose: 'Rows under the pointer that are no link.' },
  {
    token: '--ui-panel-control',
    purpose: 'The selected track header, the active segment, a link under the pointer.',
  },
  {
    token: '--ui-print-line',
    purpose: 'Printed outlines of keys, lamp rings and slots, the dashed ghost track.',
  },
];

const INK: readonly { token: string; purpose: string }[] = [
  {
    token: '--ui-ink',
    purpose:
      'Primary text, and white for every state: selection, playhead, lit lamps, pressed keys.',
  },
  { token: '--ui-ink-muted', purpose: 'Secondary text.' },
  {
    token: '--ui-ink-faint',
    purpose: 'Tertiary text such as bar numbers and hints, closed tabs; never on Panel Control.',
  },
  { token: '--ui-lit', purpose: 'Only the wordmark, the open tab and the tour.' },
  { token: '--ui-clip-ink', purpose: 'Text and glyphs on color fields: clips and pressed keys.' },
  {
    token: '--ui-control-auto',
    purpose: 'A control whose value follows its curve, and the clips a perform clip overrides.',
  },
  {
    token: '--ui-status-bad',
    purpose: 'Errors, only in messages and the output status, never on panel objects.',
  },
];

function ColorTable({ colors }: { colors: readonly { token: string; purpose: string }[] }) {
  return (
    <div
      className="foundation-table"
      style={{ gridTemplateColumns: 'auto auto auto minmax(0, 1fr)' }}
    >
      {colors.map(({ token, purpose }) => (
        <Fragment key={token}>
          <span className="foundation-swatch" style={{ background: `var(${token})` }} />
          <span className="foundation-token">{token}</span>
          <span className="foundation-value">{tokenValue(token)}</span>
          <span className="foundation-purpose">{purpose}</span>
        </Fragment>
      ))}
    </div>
  );
}

const CLIP = { length: 4, fadeIn: 0, fadeOut: 0 };
const BEAT_PX = 34;
const CLIP_H = 28;

/** Each as a clip shows it, and as an outline while silent. */
function TrackColors() {
  return (
    <div
      className="foundation-table"
      style={{ gridTemplateColumns: 'auto auto auto auto minmax(0, 1fr)' }}
    >
      {ACCENT_PALETTE.map(({ id, color, name }) => {
        const token = `--ui-accent-${id}`;
        return (
          <Fragment key={id}>
            <span className="foundation-swatch" style={{ background: color }} />
            <span className="foundation-token">{token}</span>
            <span className="foundation-value">{tokenValue(token)}</span>
            {[false, true].map((silent) => (
              <div
                key={String(silent)}
                style={{ position: 'relative', width: CLIP.length * BEAT_PX, height: CLIP_H }}
              >
                <ClipFace
                  clip={CLIP}
                  name={name}
                  color={color}
                  beatPx={BEAT_PX}
                  height={CLIP_H}
                  silent={silent}
                  overridden={false}
                />
              </div>
            ))}
          </Fragment>
        );
      })}
    </div>
  );
}

function Colors() {
  return (
    <article className="foundation">
      <h1>Colors</h1>
      <p>
        An anthracite panel in flat steps, white for state, and the color of a track as the only
        color on it. Depth is told by tone: what is sunk is darker, what is chosen is lighter.
      </p>
      <h2>Panel</h2>
      <ColorTable colors={PANEL} />
      <h2>Ink</h2>
      <ColorTable colors={INK} />
      <h2>Track colors</h2>
      <p>
        A color always means that something belongs to a track. Each reaches 7:1 against the panel
        and carries Clip Ink with at least 5.2:1; a silent track draws its clips as outlines and
        never fades.
      </p>
      <TrackColors />
    </article>
  );
}

const meta = {
  title: 'Foundations/Colors',
  // The story is the page.
  tags: ['!autodocs'],
  component: Colors,
  parameters: { layout: 'fullscreen' },
} satisfies Meta<typeof Colors>;
export default meta;

export const AllColors: StoryObj<typeof meta> = { name: 'Colors' };
