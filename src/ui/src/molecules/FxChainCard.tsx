import type { CSSProperties, ReactNode } from 'react';
import { Button } from '../atoms/Button';
import { NameWithSuffix } from '../atoms/NameWithSuffix';
import { clamp01 } from '../lib/clamp';
import { cx } from '../lib/cx';
import type { ChainValue } from '../lib/fxChainLabels';
import { rgbCss } from '../lib/lightColor';
import type { FxChainMix } from '../protocol/wireTypes';

/**
 * `base` is the value below every track, `off` a track that adds nothing, `master` the master strip while it
 * acts here, `output` what goes out.
 */
export type FxChainCardKind = 'base' | 'track' | 'off' | 'master' | 'output';

/** `moved` marks a value that is not neutral, `word` one that is a word or a name and not a figure. */
interface FxChainPair {
  readonly key: string;
  readonly value: string;
  readonly moved: boolean;
  readonly word?: boolean;
}

/**
 * A card has three rows at fixed heights, so they line up between cards. Each holds two pairs, a pair with a
 * note, a single key with its value, a line, or nothing.
 */
export type FxChainRow =
  | { readonly kind: 'pairs'; readonly left: FxChainPair; readonly right?: FxChainPair }
  | { readonly kind: 'pairNote'; readonly left: FxChainPair; readonly note: string }
  | { readonly kind: 'keyEnd'; readonly pair: FxChainPair }
  | { readonly kind: 'line'; readonly content: ReactNode; readonly tone: 'note' | 'bytes' }
  | { readonly kind: 'empty' };

/**
 * Drawn every frame: a lens for a level or a color, a square with a dot for pan and tilt, a bar for a DMX
 * value.
 */
function FxChainGauge({ mix }: { mix: FxChainMix }) {
  switch (mix.kind) {
    case 'empty':
      return null;
    case 'dim':
      return (
        <span
          className="fx-chain-lens"
          style={{ background: rgbCss({ r: mix.dim, g: mix.dim, b: mix.dim }) }}
        />
      );
    case 'color':
      return <span className="fx-chain-lens" style={{ background: rgbCss(mix) }} />;
    case 'motion':
      return (
        <span className="fx-chain-square">
          <span
            className="fx-chain-square-aim"
            style={{
              left: `${clamp01(mix.pan) * 100}%`,
              bottom: `${clamp01(mix.tilt) * 100}%`,
            }}
          />
        </span>
      );
    case 'channel':
      return (
        <span className="fx-chain-bar">
          <span className="fx-chain-bar-fill" style={{ width: `${clamp01(mix.value) * 100}%` }} />
        </span>
      );
  }
}

/** `alone`: the value takes the rest of the row. */
function Pair({
  pair,
  end = false,
  alone = false,
}: {
  pair: FxChainPair;
  end?: boolean;
  alone?: boolean;
}) {
  return (
    <>
      <span className={cx('fx-chain-key', pair.moved && 'is-moved')}>{pair.key}</span>
      <span
        className={cx(
          'fx-chain-pair-value shortens',
          pair.moved && 'is-moved',
          end && 'is-end',
          alone && 'is-alone',
          pair.word && 'is-word',
        )}
      >
        {pair.value}
      </span>
    </>
  );
}

function Row({ row }: { row: FxChainRow }) {
  switch (row.kind) {
    case 'pairs':
      return (
        <>
          <Pair pair={row.left} alone={!row.right} />
          {row.right ? <Pair pair={row.right} end /> : null}
        </>
      );
    case 'pairNote':
      return (
        <>
          <Pair pair={row.left} />
          <span className="fx-chain-row-note shortens">{row.note}</span>
        </>
      );
    case 'keyEnd':
      return (
        <>
          <span className={cx('fx-chain-key fx-chain-key-wide', row.pair.moved && 'is-moved')}>
            {row.pair.key}
          </span>
          <span className={cx('fx-chain-pair-value shortens is-end', row.pair.moved && 'is-moved')}>
            {row.pair.value}
          </span>
        </>
      );
    case 'line':
      return (
        <span className={cx('fx-chain-row-line shortens', `is-${row.tone}`)}>{row.content}</span>
      );
    case 'empty':
      return <span className="fx-chain-row-line shortens" />;
  }
}

/** `before` is the value before the track. */
function Value({ value, before }: { value: ChainValue; before?: string | null }) {
  switch (value.kind) {
    case 'none':
      return <span />;
    case 'single':
      return (
        <span className="fx-chain-value shortens">
          {before ? <span className="fx-chain-value-before">{before} → </span> : null}
          {value.text}
        </span>
      );
    case 'parts':
      return (
        <span className="fx-chain-value shortens is-parts">
          {value.parts.map((part) => (
            <span key={part.label} className="fx-chain-value-part">
              <span className="fx-chain-value-label">{part.label}</span>
              {part.figure}
            </span>
          ))}
          <span className="fx-chain-value-label is-unit">{value.unit}</span>
        </span>
      );
  }
}

/**
 * One card of the FX Chain: who, what plays, three rows of settings, and the value after this card with its
 * gauge.
 */
export function FxChainCard({
  kind,
  name,
  number,
  accent,
  tag,

  sub,
  rows,
  value,
  before,
  gauge,
  title,
  onClick,
}: {
  kind: FxChainCardKind;
  name: string;
  /** Tells the track from others of the same name (`siblingNumbers`). */
  number?: number;
  /** The color of the track. */
  accent?: string;
  /** `pad` while the track plays a pad, `blind` where the blind mix sets the Dim full. */
  tag?: string | undefined;

  /** The clip, the reason why a track adds nothing, or the channels of `output`. */
  sub?: ReactNode;
  rows?: readonly FxChainRow[];
  value?: ChainValue;
  /** Only if it reads differently from the value after the track. */
  before?: string | null;
  gauge?: FxChainMix;
  title?: string;
  onClick?: () => void;
}) {
  const body = (
    <>
      <span className="fx-chain-card-head">
        <NameWithSuffix className="shortens" name={name} number={number} />
        {tag ? <span className="fx-chain-card-tag">{tag}</span> : null}
      </span>
      {kind === 'base' || kind === 'master' ? null : (
        <span className="fx-chain-card-sub shortens">{sub}</span>
      )}
      {rows ? (
        <span className="fx-chain-card-rows">
          {rows.map((row, index) => (
            <Row key={index} row={row} />
          ))}
        </span>
      ) : null}
      {kind === 'off' ? null : (
        <span className="fx-chain-card-result">
          {value ? <Value value={value} before={before} /> : <span />}
          {gauge ? <FxChainGauge mix={gauge} /> : null}
        </span>
      )}
    </>
  );
  const className = cx('fx-chain-card', `is-${kind}`);
  const style: CSSProperties | undefined = accent
    ? ({ '--fx-chain-accent': accent } as CSSProperties)
    : undefined;
  return (
    <div className="fx-chain-card-cell" style={style}>
      {onClick ? (
        <Button className={className} title={title} label={name} onClick={onClick}>
          {body}
        </Button>
      ) : (
        <div className={className} title={title}>
          {body}
        </div>
      )}
    </div>
  );
}
