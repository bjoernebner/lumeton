import {
  Fragment,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import { CycleGlyph } from '../../atoms/CycleGlyph';
import { KnobGlyph } from '../../atoms/KnobGlyph';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { useSaturationHues } from '../../state/useSaturationHues';
import { cx } from '../../lib/cx';
import { InlineEdit } from '../../molecules/InlineEdit';
import type { Parameter, PinValue } from '../../protocol/wireTypes';
import { kindWord } from '../../show/catalog/pins';
import { parameterHues } from '../../show/effectControls';
import {
  isCycleKind,
  resultSourceName,
  resultsAreParameters,
  type GraphCard,
} from '../../show/effectGraph';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { NodeValueField } from './NodeValueField';
import { RailSocket, type RailWiring } from './RailSocket';

const DEFAULT_TITLE = 'Value a new clip starts from';

/**
 * A Control: the names of its parameters in the head, below them their defaults and results. `railLayout`
 * computes the height from the same rows, so both must change together.
 */
export function ControlCard({
  card,
  control,
  top,
  parameterNumbers,
  selected,
  live,
  dragging,
  wiring,
  readOnly,
  onPress,
  onContextMenu,
  onRename,
  onSetDefault,
}: {
  card: GraphCard;
  control: NonNullable<GraphCard['control']>;
  top: number;
  /** `siblingNumbers`, by parameter id. */
  parameterNumbers: ReadonlyMap<string, number>;
  selected: boolean;
  /** False if no result reaches the output. */
  live: boolean;
  dragging: boolean;
  wiring: RailWiring;
  readOnly: boolean;
  /** Also starts sorting. */
  onPress: (e: ReactPointerEvent) => void;
  onContextMenu: (e: ReactMouseEvent) => void;
  onRename: (parameter: Parameter, name: string) => void;
  onSetDefault: (parameter: Parameter, value: PinValue) => void;
}) {
  const namingId = useUiStore((s) => s.inlineRenameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const { parameters } = control;
  const { hueBefore, follow } = useSaturationHues(parameterHues(parameters));
  const paired = resultsAreParameters(card);
  const rows = Math.max(parameters.length, card.results.length, 1);

  const parameterName = (parameter: Parameter, next: Parameter | undefined) =>
    namingId === parameter.id ? (
      <InlineEdit
        label={parameter.name}
        onRename={(name) => onRename(parameter, name)}
        onDone={clearInlineRename}
        onTab={next && !readOnly ? () => startInlineRename(next.id) : undefined}
      />
    ) : (
      <NameWithSuffix
        className="shortens"
        name={parameter.name}
        number={parameterNumbers.get(parameter.id)}
      />
    );

  return (
    <div
      className={cx(
        'graph-control',
        selected && 'selected',
        !live && 'dead',
        dragging && 'dragging',
      )}
      style={{ top }}
      title={`${control.kindWord}\n${card.description}`}
      onPointerDown={(e) => {
        e.stopPropagation();
        onPress(e);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onContextMenu(e);
      }}
    >
      <div className="graph-control-head">
        {isCycleKind(control.kind) ? <CycleGlyph /> : <KnobGlyph />}
        <div className="graph-control-names">
          {parameters.map((parameter, index) => (
            <div
              key={parameter.id}
              className="graph-control-name"
              onDoubleClick={(e) => {
                e.stopPropagation();
                if (!readOnly) startInlineRename(parameter.id);
              }}
            >
              {parameterName(parameter, parameters[index + 1])}
            </div>
          ))}
        </div>
      </div>
      <div className="graph-control-rows" style={{ gridTemplateRows: `repeat(${rows}, 20px)` }}>
        {Array.from({ length: rows }, (_, row) => {
          const parameter = paired || row === 0 ? parameters[row] : undefined;
          const result = card.results[row];
          return (
            <Fragment key={row}>
              {parameter ? (
                <span
                  className={cx(
                    'graph-control-value',
                    control.kind === 'temperature' && 'is-temperature',
                  )}
                  style={{ gridRow: `${row + 1} / span ${paired ? 1 : rows}` }}
                >
                  <NodeValueField
                    value={parameter.default}
                    {...(parameter.reading ? { reading: parameter.reading } : {})}
                    ofHue={hueBefore(parameter.id)}
                    ariaLabel={`${parameter.name} default`}
                    title={DEFAULT_TITLE}
                    readOnly={readOnly}
                    onChange={(value) => {
                      follow(parameter.id, value);
                      onSetDefault(parameter, value);
                    }}
                    onChangeEnd={commands.endGesture}
                  />
                </span>
              ) : null}
              {result ? (
                <div className="graph-control-output" style={{ gridRow: `${row + 1}` }}>
                  <span className="graph-control-word shortens">
                    {paired && rows === 1 ? control.kindWord : result.label}
                  </span>
                  <RailSocket
                    cardId={card.id}
                    result={result}
                    title={`${resultSourceName(card, result.name)} · ${result.label} · ${kindWord(result.kind)}`}
                    wiring={wiring}
                  />
                </div>
              ) : null}
            </Fragment>
          );
        })}
      </div>
    </div>
  );
}
