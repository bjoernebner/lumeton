import type { MouseEvent as ReactMouseEvent, PointerEvent as ReactPointerEvent } from 'react';
import { CategorySymbol } from '../../atoms/CategorySymbol';
import { MissingMark } from '../../atoms/MissingMark';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { PinGlyph } from '../../atoms/PinGlyph';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { kindWord } from '../../show/catalog/pins';
import { cx } from '../../lib/cx';
import { gradientCss } from '../../lib/gradientColors';
import type { EffectType, PalettePin, PaletteResult, PinValue } from '../../protocol/wireTypes';
import type { GraphCard } from '../../show/effectGraph';
import { InlineEdit } from '../../molecules/InlineEdit';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import type { InputState } from './graphInputStates';
import type { WireInHand } from './graphWiring';
import { overviewSocketTop } from './nodeEditorGeometry';
import { pinHues } from '../../show/effectPins';
import { useSaturationHues } from '../../state/useSaturationHues';
import { NodeValueField } from './NodeValueField';
import { pinKey } from './pinKey';

const freeInput: InputState = { wired: false, missing: false };

/**
 * An overview card is drawn in screen pixels, so its text stays readable. It is scaled back from its top left
 * corner.
 */
export interface OverviewLook {
  width: number;
  height: number;
  /** 1 / zoom. */
  unscale: number;
  onZoomIn: (e: ReactMouseEvent) => void;
}

/**
 * A node or the Output: results first, then inputs with their fixed values, then settings, which have no
 * socket. Zoomed out it is an overview card without rows. The editor places it.
 */
export function GraphNodeCard({
  card,
  effectType,
  labelNumber,
  position,
  selected,
  dead,
  inputStates,
  pluggedResults,
  wire,
  dragging,
  overview,
  readOnly = false,
  onPress,
  onInputPointerDown,
  onResultPointerDown,
  onInputContextMenu,
  onNodeContextMenu,
  onRenameLabel,
  onSetValue,
  onSetSeed,
  onSearchForInput,
}: {
  card: GraphCard;
  /** For the symbol of the Output. */
  effectType: EffectType;
  /** Tells it from other cards with the same label (`siblingNumbers`). */
  labelNumber?: number;
  /** In the world. Missing for the Output, which does not move. */
  position?: { left: number; top: number };
  selected: boolean;
  /** No result reaches the output. */
  dead: boolean;
  /** Keyed `cardId:pin`. */
  inputStates: ReadonlyMap<string, InputState>;
  /** Results with a wire, keyed `cardId:result`. */
  pluggedResults: ReadonlySet<string>;
  wire: WireInHand;
  dragging?: boolean;
  /** Null at a normal zoom. */
  overview: OverviewLook | null;
  /** For a library effect. */
  readOnly?: boolean;
  /** Not for a press on a pin. */
  onPress: (e: ReactPointerEvent) => void;
  onInputPointerDown: (pinId: string, e: ReactPointerEvent) => void;
  onResultPointerDown?: (pinId: string, e: ReactPointerEvent) => void;
  /** Only for wired inputs. */
  onInputContextMenu?: (pinId: string, e: ReactMouseEvent) => void;
  onNodeContextMenu?: (e: ReactMouseEvent) => void;
  /** Missing for the Output. */
  onRenameLabel?: (label: string) => void;
  /** Part of the running gesture. */
  onSetValue: (pin: string, value: PinValue) => void;
  /** Part of the running gesture. */
  onSetSeed?: (seed: number) => void;
  /** For a click on an input without a value. */
  onSearchForInput?: (pin: string) => void;
}) {
  const naming = useUiStore((s) => s.inlineRenameId === card.id);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const output = card.category === 'output';
  const { hueBefore, follow } = useSaturationHues(
    pinHues(card.inputs, (pin) => {
      const state = inputStates.get(`${card.id}:${pin.name}`);
      return state?.wired ? undefined : state?.value;
    }),
  );
  const missing = card.inputs.some(
    (pin) => inputStates.get(`${card.id}:${pin.name}`)?.missing === true,
  );

  const inputValue = (pin: PalettePin, state: InputState) => {
    if (state.wired) return null;
    if (state.missing) {
      const word = output ? 'empty' : 'needs a wire';
      if (!onSearchForInput) return <span className="graph-pin-missing">{word}</span>;
      // The press still selects the card.
      return (
        <button
          type="button"
          className="graph-pin-missing"
          title={
            output
              ? 'The output is empty: the effect leaves the light alone'
              : `${pin.label} needs a wire before the effect gives light`
          }
          onClick={() => onSearchForInput(pin.name)}
        >
          {word}
        </button>
      );
    }
    if (!state.value) return null;
    return (
      <NodeValueField
        value={state.value}
        reading={pin.hue ? 'hue' : 'level'}
        ofHue={hueBefore(pin.name)}
        ariaLabel={pin.label}
        readOnly={readOnly}
        onChange={(value) => {
          follow(pin.name, value);
          onSetValue(pin.name, value);
        }}
        onChangeEnd={commands.endGesture}
      />
    );
  };

  /** For both the full and the overview card. */
  const inputPin = (pin: PalettePin) => {
    const end = { nodeId: card.id, pin: pin.name };
    const state = inputStates.get(`${card.id}:${pin.name}`) ?? freeInput;
    return {
      state,
      key: pinKey(end, 'in'),
      look: cx(state.missing && 'missing', wire.goesInto(end) && 'accepts'),
      glyph: <PinGlyph kind={pin.kind} plugged={state.wired} needsWire={state.missing} />,
      hand: {
        title: `${pin.label} · ${kindWord(pin.kind)}`,
        onPointerDown: (e: ReactPointerEvent) => {
          e.stopPropagation();
          onInputPointerDown(pin.name, e);
        },
        onContextMenu: (e: ReactMouseEvent) => {
          e.preventDefault();
          e.stopPropagation();
          if (state.wired) onInputContextMenu?.(pin.name, e);
        },
      },
    };
  };

  const resultPin = (result: PaletteResult) => {
    const end = { nodeId: card.id, pin: result.name };
    const inHand = wire.from?.nodeId === card.id && wire.from.pin === result.name;
    return {
      key: pinKey(end, 'out'),
      look: cx(inHand && 'active', wire.comesFrom(end) && 'accepts'),
      glyph: (
        <PinGlyph kind={result.kind} plugged={pluggedResults.has(`${card.id}:${result.name}`)} />
      ),
      hand: {
        title: `${result.label} · ${kindWord(result.kind)}`,
        onPointerDown: (e: ReactPointerEvent) => {
          e.stopPropagation();
          onResultPointerDown?.(result.name, e);
        },
        onContextMenu: (e: ReactMouseEvent) => {
          e.preventDefault();
          e.stopPropagation();
        },
      },
    };
  };

  const overviewSockets = (look: OverviewLook) => (
    <>
      {card.inputs.map((pin, index) => {
        const input = inputPin(pin);
        return (
          <span
            key={input.key}
            data-pin-key={input.key}
            className={cx('graph-overview-socket in', input.look)}
            style={{ top: overviewSocketTop(card, index, card.inputs.length) }}
            {...input.hand}
          >
            {input.glyph}
          </span>
        );
      })}
      {card.results.map((pin, index) => {
        const result = resultPin(pin);
        return (
          <span
            key={result.key}
            data-pin-key={result.key}
            className={cx('graph-overview-socket out', result.look)}
            style={{ top: overviewSocketTop(card, index, card.results.length), left: look.width }}
            {...result.hand}
          >
            {result.glyph}
          </span>
        );
      })}
    </>
  );

  const pinList = () => (
    <div className="graph-node-pins">
      {card.results.map((pin) => {
        const result = resultPin(pin);
        return (
          <button
            key={result.key}
            type="button"
            className={cx('graph-pin out', result.look)}
            data-pin-row={result.key}
            {...result.hand}
          >
            <span className="shortens">{pin.label}</span>
            <span data-pin-key={result.key} className="graph-pin-socket">
              {result.glyph}
            </span>
          </button>
        );
      })}
      {card.inputs.map((pin) => {
        const input = inputPin(pin);
        return (
          <div
            key={input.key}
            className={cx('graph-pin in', input.look)}
            data-pin-row={input.key}
            {...input.hand}
          >
            <span data-pin-key={input.key} className="graph-pin-socket">
              {input.glyph}
            </span>
            <span className="shortens">{pin.label}</span>
            {inputValue(pin, input.state)}
          </div>
        );
      })}
      {card.seed !== undefined ? (
        <div className="graph-pin graph-setting" title="Seed · picks another pattern">
          <span className="shortens">Seed</span>
          <NodeValueField
            value={{ seed: card.seed }}
            ariaLabel="Seed"
            readOnly={readOnly}
            onChange={(value) => onSetSeed?.(value.seed)}
            onChangeEnd={commands.endGesture}
          />
        </div>
      ) : null}
      {card.stops ? (
        <div className="graph-pin graph-setting graph-gradient">
          <span className="graph-gradient-bar" style={{ background: gradientCss(card.stops) }} />
        </div>
      ) : null}
    </div>
  );

  const startNaming = onRenameLabel
    ? (e: ReactMouseEvent) => {
        e.stopPropagation();
        startInlineRename(card.id);
      }
    : undefined;

  return (
    <div
      className={cx(
        'graph-node',
        overview && 'overview',
        output && 'output',
        selected && 'selected',
        dead && 'dead',
        missing && 'missing',
        !output && !readOnly && 'draggable',
        dragging && 'dragging',
      )}
      style={
        overview
          ? {
              ...position,
              width: overview.width,
              height: overview.height,
              transform: `scale(${overview.unscale})`,
            }
          : position
      }
      onDoubleClick={overview?.onZoomIn}
      // Pins stop their own events, so this is a press on the card itself.
      onPointerDown={(e) => {
        e.stopPropagation();
        // `preventDefault` would suppress the double-click.
        onPress(e);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onNodeContextMenu?.(e);
      }}
    >
      {naming && onRenameLabel ? (
        <div className="graph-node-label editing">
          <InlineEdit
            label={card.label ?? card.typeLabel}
            onRename={onRenameLabel}
            onDone={clearInlineRename}
          />
        </div>
      ) : card.label ? (
        <span className="graph-node-label" title={card.label} onDoubleClick={startNaming}>
          <NameWithSuffix name={card.label} number={labelNumber} />
        </span>
      ) : null}
      <div
        className="graph-node-head"
        title={card.description}
        // The overview has only a head, and a double-click there zooms in.
        onDoubleClick={overview ? undefined : startNaming}
      >
        {card.category === 'output' ? (
          <TypeSymbol type={effectType} />
        ) : card.category === 'control' || card.category === 'place' ? null : (
          <CategorySymbol category={card.category} />
        )}
        <span className="shortens">{card.typeLabel}</span>
        {missing ? <MissingMark /> : null}
      </div>
      {overview ? overviewSockets(overview) : pinList()}
    </div>
  );
}
