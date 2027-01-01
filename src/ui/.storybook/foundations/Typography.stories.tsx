import type { Meta, StoryObj } from '@storybook/react-vite';
import { Fragment } from 'react';
import { tokenValue } from './tokens';
import './foundations.css';

/** One style of the type scale: its tokens, an example and what it is for. */
interface Cut {
  name: string;
  font: '--ui-font' | '--ui-font-mono';
  size: string;
  weight: string;
  example: string;
  purpose: string;
}

const WORDS: readonly Cut[] = [
  {
    name: 'Name',
    font: '--ui-font',
    size: '--ui-fs-body',
    weight: '--ui-fw-medium',
    example: 'Front Dim',
    purpose: 'Names of tracks, clips and pads, and the workspace tabs.',
  },
  {
    name: 'Body',
    font: '--ui-font',
    size: '--ui-fs-body',
    weight: '--ui-fw-regular',
    example: 'Moving Head Wash',
    purpose: 'What you read: rows of the Browser, fields of the Inspector and the Settings.',
  },
  {
    name: 'Label',
    font: '--ui-font',
    size: '--ui-fs-label',
    weight: '--ui-fw-medium',
    example: 'speed',
    purpose: 'The words printed on the panel, always lowercase.',
  },
  {
    name: 'Title',
    font: '--ui-font',
    size: '--ui-fs-title',
    weight: '--ui-fw-bold',
    example: 'Keyboard Shortcuts',
    purpose: 'The head of a dialog or a settings page.',
  },
];

const FIGURES: readonly Cut[] = [
  {
    name: 'Figure',
    font: '--ui-font-mono',
    size: '--ui-fs-body',
    weight: '--ui-fw-regular',
    example: '100 %',
    purpose: 'Values in fields, of knobs and faders.',
  },
  {
    name: 'Figure small',
    font: '--ui-font-mono',
    size: '--ui-fs-figure-small',
    weight: '--ui-fw-regular',
    example: '1.409',
    purpose: 'Bar numbers, DMX addresses, units.',
  },
  {
    name: 'Readout',
    font: '--ui-font-mono',
    size: '--ui-fs-readout',
    weight: '--ui-fw-medium',
    example: '12.3.1',
    purpose: 'Position, tempo and meter in the transport.',
  },
];

function CutTable({ cuts }: { cuts: readonly Cut[] }) {
  return (
    <div
      className="foundation-table"
      style={{ gridTemplateColumns: '170px 90px auto auto minmax(0, 1fr)' }}
    >
      {cuts.map((cut) => (
        <Fragment key={cut.name}>
          <span
            style={{
              fontFamily: `var(${cut.font})`,
              fontSize: `var(${cut.size})`,
              fontWeight: `var(${cut.weight})`,
            }}
          >
            {cut.example}
          </span>
          <span>{cut.name}</span>
          <span className="foundation-token">{cut.size}</span>
          <span className="foundation-value">
            {tokenValue(cut.size)} / {tokenValue(cut.weight)}
          </span>
          <span className="foundation-purpose">{cut.purpose}</span>
        </Fragment>
      ))}
    </div>
  );
}

function Typography() {
  return (
    <article className="foundation">
      <h1>Typography</h1>
      <p>
        Three sizes carry the app: 13 for what you read, 12 for the chrome around it, 11 for small
        figures. Nothing is smaller, and a large monitor gets more content, never bigger type.
      </p>
      <h2>Chivo, for words</h2>
      <CutTable cuts={WORDS} />
      <h2>Chivo Mono, for every number that changes</h2>
      <p>Each figure has the same width, so a running position or a turned value never jitters.</p>
      <CutTable cuts={FIGURES} />
    </article>
  );
}

const meta = {
  title: 'Foundations/Typography',
  // The story is the page.
  tags: ['!autodocs'],
  component: Typography,
  parameters: { layout: 'fullscreen' },
} satisfies Meta<typeof Typography>;
export default meta;

export const AllCuts: StoryObj<typeof meta> = { name: 'Typography' };
