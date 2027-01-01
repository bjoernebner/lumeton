import { MissingMark } from '../../atoms/MissingMark';
import { missingCardId, missingText } from '../../show/missingPins';
import { graphCard, isFixedCard, type GraphCard } from '../../show/effectGraph';
import { CommitField } from '../../atoms/CommitField';
import { CommitTextArea } from '../../atoms/CommitTextArea';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { oneLine } from '../../lib/textFields';
import { NameField } from '../../molecules/NameField';
import { SettingSection } from '../../molecules/SettingSection';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { EffectUsedBySection } from './EffectUsedBySection';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { useEngineStore } from '../../state/connectedStores';
import type { Catalog, Parameter, Effect, PinValue } from '../../protocol/wireTypes';
import { gradientCss } from '../../lib/gradientColors';
import { nodeValueText } from '../../lib/nodeValueEditing';
import type { ShareReading } from '../../lib/readUnits';
import type { NodeValue } from '../../lib/valueWidgets';
import { parameterHues, type ControlParameter } from '../../show/effectControls';
import { findPin, pinHues, pinWire } from '../../show/effectPins';
import { useSaturationHues } from '../../state/useSaturationHues';
import { inputValue } from '../node-editor/graphInputStates';
import { GradientStopsBlock } from './GradientStopsBlock';
import { NodeInputRow } from './NodeInputRow';
import { PinValueRows } from './PinValueRows';
import { EFFECT_TYPE_LABELS } from '../../lib/labels';

/** The selected node, or the effect itself. `readOnly` is for library effects (`LibraryEffectRows`). */
export function NodeInspectorBody({
  effect,
  selectedNodeId,
  readOnly,
}: {
  effect: Effect;
  selectedNodeId: string | null;
  readOnly: boolean;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  const effectId = effect.id;
  const card = selectedNodeId ? graphCard(effect, selectedNodeId, catalog) : undefined;

  if (readOnly) {
    return (
      <div className="setting-form">
        <LibraryEffectRows effect={effect} card={card} catalog={catalog} />
      </div>
    );
  }

  return (
    <div className="setting-form">
      {card?.control ? (
        <ControlBlocks effect={effect} card={card} control={card.control} />
      ) : card ? (
        <>
          <SettingSection>
            {/* The Output and the Place have no name. */}
            {isFixedCard(card) ? null : (
              <SettingRow label="name">
                <CommitField
                  value={card.label ?? ''}
                  className="value-field value-field--wide"
                  placeholder={card.typeLabel}
                  ariaLabel="Node label"
                  title="The name above the card; empty shows the type"
                  sanitize={oneLine}
                  onCommit={(label) => commands.labelGraphNode(effectId, card.id, label)}
                />
              </SettingRow>
            )}
            <SettingRow label="type">
              <SettingText>{card.typeLabel}</SettingText>
            </SettingRow>
            {card.seed !== undefined ? (
              <PinValueRows
                label="seed"
                title="Picks another pattern; the same Seed always gives the same light"
                value={{ seed: card.seed }}
                onChange={(value) => commands.setNodeSeed(effectId, card.id, value.seed)}
                onChangeEnd={commands.endGesture}
              />
            ) : null}
          </SettingSection>
          {card.stops ? (
            <GradientStopsBlock
              key={card.id}
              effectId={effectId}
              nodeId={card.id}
              stops={card.stops}
            />
          ) : null}
          {card.inputs.length > 0 ? (
            <SettingSection head="inputs">
              <NodeInputRows key={card.id} effect={effect} card={card} />
            </SettingSection>
          ) : null}
          <Description text={card.description} />
        </>
      ) : (
        <>
          <MissingBlock effect={effect} catalog={catalog} />
          <SettingSection>
            <SettingRow label="kind" title="What the effect drives">
              <TypeSymbol type={effect.type} decorative />
              <SettingText>{EFFECT_TYPE_LABELS[effect.type]}</SettingText>
            </SettingRow>
          </SettingSection>
          <SettingSection>
            <SettingRow label="description" stacked title="What you see and which nodes make it">
              <CommitTextArea
                value={effect.description ?? ''}
                className="value-field value-field--wide value-field--text-area"
                ariaLabel="Effect description"
                onCommit={(text) => commands.describeEffect(effectId, text)}
              />
            </SettingRow>
          </SettingSection>
          <EffectUsedBySection effectId={effectId} />
        </>
      )}
    </div>
  );
}

/** A library effect or one of its nodes, as text. */
function LibraryEffectRows({
  effect,
  card,
  catalog,
}: {
  effect: Effect;
  card: GraphCard | undefined;
  catalog: Catalog;
}) {
  const figure = (value: NodeValue, reading?: ShareReading) => (
    <SettingText figure>{nodeValueText(value, catalog, reading)}</SettingText>
  );
  if (card?.control) {
    const { control } = card;
    const type = (
      <SettingRow label="type" title="What the control sets; fixed when the control was made">
        <SettingText>{control.kindWord}</SettingText>
      </SettingRow>
    );
    const rows = (parameter: ControlParameter, withType: boolean) => (
      <SettingSection key={parameter.id}>
        <SettingRow label="name">
          <SettingText>{parameter.name}</SettingText>
        </SettingRow>
        {withType ? type : null}
        <SettingRow
          label="default"
          title="What a new clip starts from"
          value={figure(parameter.default, parameter.reading)}
        />
      </SettingSection>
    );
    const [only, ...more] = control.parameters;
    return (
      <>
        {only && more.length === 0 ? (
          rows(only, true)
        ) : (
          <>
            <SettingSection>{type}</SettingSection>
            {control.parameters.map((parameter) => rows(parameter, false))}
          </>
        )}
        <Description text={card.description} />
      </>
    );
  }
  if (card) {
    return (
      <>
        <SettingSection>
          {card.label ? (
            <SettingRow label="name">
              <SettingText>{card.label}</SettingText>
            </SettingRow>
          ) : null}
          <SettingRow label="type">
            <SettingText>{card.typeLabel}</SettingText>
          </SettingRow>
          {card.seed !== undefined ? (
            <SettingRow
              label="seed"
              title="Picks another pattern; the same Seed always gives the same light"
              value={figure({ seed: card.seed })}
            />
          ) : null}
        </SettingSection>
        {card.stops ? (
          <SettingSection head="stops">
            <span
              className="setting-gradient-bar"
              style={{ background: gradientCss(card.stops) }}
              aria-hidden
            />
            {card.stops.map((stop, index) => (
              <SettingRow
                // The stops are sorted and have no id.
                key={index}
                label={`stop ${index + 1}`}
                title="Position, hue and saturation"
                value={
                  <SettingText figure>
                    {[
                      nodeValueText({ percent: stop.position }, catalog),
                      nodeValueText({ percent: stop.hue }, catalog, 'hue'),
                      nodeValueText({ percent: stop.saturation }, catalog),
                    ].join(' · ')}
                  </SettingText>
                }
              />
            ))}
          </SettingSection>
        ) : null}
        {card.inputs.length > 0 ? (
          <SettingSection head="inputs">
            {card.inputs.map((pin) => (
              <NodeInputRow key={pin.name} effect={effect} card={card} pin={pin} readOnly />
            ))}
          </SettingSection>
        ) : null}
        <Description text={card.description} />
      </>
    );
  }
  return (
    <>
      <SettingSection>
        <SettingRow label="kind" title="What the effect drives">
          <TypeSymbol type={effect.type} decorative />
          <SettingText>{EFFECT_TYPE_LABELS[effect.type]}</SettingText>
        </SettingRow>
      </SettingSection>
      {effect.description ? (
        <SettingSection>
          <SettingRow label="description" stacked title="What you see and which nodes make it">
            <p className="setting-description">{effect.description}</p>
          </SettingRow>
        </SettingSection>
      ) : null}
    </>
  );
}

function Description({ text }: { text: string }) {
  if (!text) return null;
  return (
    <SettingSection>
      <p className="setting-description">{text}</p>
    </SettingSection>
  );
}

/** A color has two parameters, so its type comes first and each parameter has its own name and default. */
function ControlBlocks({
  effect,
  card,
  control,
}: {
  effect: Effect;
  card: GraphCard;
  control: NonNullable<GraphCard['control']>;
}) {
  const [only, ...more] = control.parameters;
  const { hueBefore, follow } = useSaturationHues(parameterHues(control.parameters));
  const type = (
    <SettingRow label="type" title="What the control sets; fixed when the control was made">
      <SettingText>{control.kindWord}</SettingText>
    </SettingRow>
  );
  return (
    <>
      {only && more.length === 0 ? (
        <SettingSection>
          <SettingRow label="name">
            <ParameterNameField effectId={effect.id} parameter={only} />
          </SettingRow>
          {type}
          <ParameterDefaultRow effectId={effect.id} parameter={only} />
        </SettingSection>
      ) : (
        <>
          <SettingSection>{type}</SettingSection>
          {control.parameters.map((parameter) => (
            <SettingSection key={parameter.id}>
              <SettingRow label="name">
                <ParameterNameField effectId={effect.id} parameter={parameter} />
              </SettingRow>
              <ParameterDefaultRow
                effectId={effect.id}
                parameter={parameter}
                ofHue={hueBefore(parameter.id)}
                onEdit={(value) => follow(parameter.id, value)}
              />
            </SettingSection>
          ))}
        </>
      )}
      <Description text={card.description} />
    </>
  );
}

function ParameterNameField({ effectId, parameter }: { effectId: string; parameter: Parameter }) {
  return (
    <NameField
      value={parameter.name}
      className="value-field value-field--wide"
      ariaLabel="Parameter name"
      title="Name in clips and curves"
      onCommit={(name) => commands.renameParameter(effectId, parameter.id, name)}
    />
  );
}

function NodeInputRows({ effect, card }: { effect: Effect; card: GraphCard }) {
  const { hueBefore, follow } = useSaturationHues(
    pinHues(card.inputs, (pin) =>
      pinWire(findPin(effect, card.id, pin.name)) ? undefined : inputValue(effect, card, pin),
    ),
  );
  return card.inputs.map((pin) => (
    <NodeInputRow
      key={pin.name}
      effect={effect}
      card={card}
      pin={pin}
      ofHue={hueBefore(pin.name)}
      onEdit={(value) => follow(pin.name, value)}
    />
  ));
}

/** What new clips start with. */
function ParameterDefaultRow({
  effectId,
  parameter,
  ofHue,
  onEdit,
}: {
  effectId: string;
  parameter: ControlParameter;
  ofHue?: number | undefined;
  onEdit?: (value: PinValue) => void;
}) {
  return (
    <PinValueRows
      label="default"
      title="What a new clip starts from"
      value={parameter.default}
      {...(parameter.reading ? { reading: parameter.reading } : {})}
      ofHue={ofHue}
      onChange={(value) => {
        onEdit?.(value);
        commands.setParameterDefault(effectId, parameter.id, value);
      }}
      onChangeEnd={commands.endGesture}
    />
  );
}

/** Names the first missing pin; a click selects its card. */
function MissingBlock({ effect, catalog }: { effect: Effect; catalog: Catalog }) {
  const selectGraphNode = useUiStore((s) => s.selectGraphNode);
  const first = useEngineStore((s) =>
    s.missingPins.find((missing) => missing.effectId === effect.id),
  );
  if (!first) return null;
  return (
    <SettingSection>
      <button
        type="button"
        className="inspector-missing"
        title="Show the card"
        onClick={() => selectGraphNode(missingCardId(first))}
      >
        <MissingMark />
        <span className="inspector-missing-text">{missingText(effect, first, catalog)}</span>
      </button>
    </SettingSection>
  );
}
