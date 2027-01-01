import type { Meta, StoryObj } from '@storybook/react-vite';
import { Fragment, type CSSProperties } from 'react';
import { tokenNames, tokenValue } from './tokens';
import './foundations.css';

/** Sizes that several parts of the app share. */
const MEASURES: readonly { token: string; purpose: string }[] = [
  { token: '--control-h', purpose: 'A field, a list or an action key in a form.' },
  { token: '--ui-clip-h', purpose: 'A clip in Arrange and a pad in Perform.' },
  { token: '--ui-clip-gap', purpose: 'Between two clip rows or two pads.' },
  { token: '--ui-row-h', purpose: 'A track in Arrange, a row of pads in Perform.' },
  { token: '--ui-row-unfolded-h', purpose: 'An unfolded track with its curve, three rows high.' },
  { token: '--ui-scrollbar', purpose: 'Every scrollbar.' },
];

const RADII: readonly { token: string; purpose: string }[] = [
  { token: '--ui-radius-clip', purpose: 'Clips and the windows inside a well.' },
  { token: '--ui-radius-key', purpose: 'Keys, wells, fields and pads.' },
];

function MeasureTable({
  measures,
  exampleWidth,
  example,
}: {
  measures: readonly { token: string; purpose?: string }[];
  exampleWidth: number;
  /** The style that shows the size on the example. */
  example: (token: string) => CSSProperties;
}) {
  return (
    <div
      className="foundation-table"
      style={{ gridTemplateColumns: `${exampleWidth}px auto auto minmax(0, 1fr)` }}
    >
      {measures.map(({ token, purpose }) => (
        <Fragment key={token}>
          <span className="foundation-measure" style={example(token)} />
          <span className="foundation-token">{token}</span>
          <span className="foundation-value">{tokenValue(token)}</span>
          <span className="foundation-purpose">{purpose}</span>
        </Fragment>
      ))}
    </div>
  );
}

function Spacing() {
  return (
    <article className="foundation">
      <h1>Spacing and radii</h1>
      <p>One scale for padding, margin and gap. Every edge sits on a whole pixel.</p>
      <h2>Spacing</h2>
      <MeasureTable
        measures={tokenNames('--ui-space-').map((token) => ({ token }))}
        exampleWidth={56}
        example={(token) => ({ width: `var(${token})`, height: 16 })}
      />
      <h2>Rows</h2>
      <p>A track in Arrange is as high as a row of pads in Perform.</p>
      <MeasureTable
        measures={MEASURES}
        exampleWidth={56}
        example={(token) => ({ width: 56, height: `var(${token})` })}
      />
      <h2>Radii</h2>
      <p>Almost everything is square. Only lamps, knob caps and the playhead head are circles.</p>
      <MeasureTable
        measures={RADII}
        exampleWidth={56}
        example={(token) => ({ width: 56, height: 24, borderRadius: `var(${token})` })}
      />
    </article>
  );
}

const meta = {
  title: 'Foundations/Spacing',
  // The story is the page.
  tags: ['!autodocs'],
  component: Spacing,
  parameters: { layout: 'fullscreen' },
} satisfies Meta<typeof Spacing>;
export default meta;

export const AllMeasures: StoryObj<typeof meta> = { name: 'Spacing' };
