import { useShallow } from 'zustand/react/shallow';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { countOf } from '../../lib/labels';
import { SettingSection } from '../../molecules/SettingSection';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import { useEngineStore } from '../../state/connectedStores';
import { stageModeOf } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { useSelection } from '../../state/useShowViews';
import { FxChain, FxChainTitle } from '../fx-chain/FxChain';
import { CapabilityInspectorBody } from './CapabilityInspectorBody';
import { ClipInspectorBody } from './ClipInspectorBody';
import { FixtureInspectorBody } from './FixtureInspectorBody';
import { FixtureTypeInspectorBody } from './FixtureTypeInspectorBody';
import { LampsInspectorBody } from './LampsInspectorBody';
import { GroupInspectorBody } from './GroupInspectorBody';
import { InspectorTitle } from './InspectorTitle';
import { inspectorSubject, type InspectorSubject } from './inspectorSubject';
import { AudioInspectorBody } from './AudioInspectorBody';
import { NodeInspectorBody } from './NodeInspectorBody';
import { SceneInspectorBody } from './SceneInspectorBody';
import { StageInspectorBody } from './StageInspectorBody';
import { ZoneInspectorBody } from './ZoneInspectorBody';

/** Shows the selection of the workspace, or its open object. `monitor` always shows the FX Chain. */
export function InspectorPanel() {
  const monitor = useUiStore((s) => s.workspace === 'monitor');
  const setInspectorOpen = useUiStore((s) => s.setInspectorOpen);
  if (!monitor) return <SelectionInspector />;
  return (
    <section className="inspector-pane">
      <WorkspaceBar
        dock={{ side: 'right', label: 'inspector', onFold: () => setInspectorOpen(false) }}
      >
        <FxChainTitle />
      </WorkspaceBar>
      <FxChain />
    </section>
  );
}

function SelectionInspector() {
  const selection = useSelection();
  const places = useUiStore(
    useShallow(
      ({
        workspace,
        patchMode,
        openEffectId,
        openLibraryEffectId,
        openFixtureTypeId,
        openLibraryFixtureTypeId,
        openLibraryStageId,
        openGroupId,
      }) => ({
        workspace,
        stageMode: stageModeOf({ workspace, patchMode }),
        openEffectId,
        openLibraryEffectId,
        openFixtureTypeId,
        openLibraryFixtureTypeId,
        openLibraryStageId,
        openGroupId,
      }),
    ),
  );
  const setInspectorOpen = useUiStore((s) => s.setInspectorOpen);
  // Shallow, so an edit elsewhere in the show does not render the Inspector.
  const subject = useEngineStore(useShallow((s) => inspectorSubject(s, selection, places)));

  return (
    <section className="inspector-pane">
      <WorkspaceBar
        dock={{ side: 'right', label: 'inspector', onFold: () => setInspectorOpen(false) }}
      >
        <InspectorTitle subject={subject} />
      </WorkspaceBar>
      <div className="inspector-body">{subject ? <InspectorBody subject={subject} /> : null}</div>
    </section>
  );
}

function InspectorBody({ subject }: { subject: InspectorSubject }) {
  switch (subject.kind) {
    case 'effect':
      // Several nodes have no common value to edit.
      return subject.nodeIds.length > 1 ? (
        <div className="setting-form">
          <SettingSection>
            <SettingRow label="selected">
              <SettingText>{countOf(subject.nodeIds.length, 'node')}</SettingText>
            </SettingRow>
          </SettingSection>
        </div>
      ) : (
        <NodeInspectorBody
          effect={subject.effect}
          selectedNodeId={subject.nodeIds[0] ?? null}
          readOnly={subject.fromLibrary}
        />
      );
    case 'fixtureType':
      return (
        <FixtureTypeInspectorBody
          fixtureType={subject.fixtureType}
          inside={subject.inside}
          readOnly={subject.fromLibrary}
        />
      );
    case 'group':
      return <GroupInspectorBody group={subject.group} />;
    case 'zone':
      return <ZoneInspectorBody zoneId={subject.zoneId} />;
    case 'scene':
      return <SceneInspectorBody group={subject.group} scene={subject.scene} />;
    case 'clip':
      return (
        <ClipInspectorBody
          key={subject.clip.id}
          track={subject.track}
          group={subject.group}
          clip={subject.clip}
        />
      );
    case 'fixture':
      return <FixtureInspectorBody fixture={subject.fixture} />;
    case 'capability':
      return (
        <CapabilityInspectorBody
          fixture={subject.fixture}
          fixtureType={subject.fixtureType}
          capability={subject.capability}
        />
      );
    case 'lamps':
      return <LampsInspectorBody picks={subject.picks} stage={subject.stage} />;
    case 'audio':
      return <AudioInspectorBody program={subject.program} />;
    case 'stage':
      return <StageInspectorBody fromLibrary={subject.fromLibrary} />;
  }
}
