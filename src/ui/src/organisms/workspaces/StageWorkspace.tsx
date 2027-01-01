import { useRef } from 'react';
import { Button } from '../../atoms/Button';
import { useElementSize } from '../../hooks/useElementSize';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { STOP_FIRST } from '../../lib/labels';
import { siblingNumbers } from '../../lib/siblingNames';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import type { WorkspaceWithStage } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import {
  useActiveStage,
  useOpenFixtureType,
  useOpenGroup,
  useOpenLibraryFixtureType,
  useOpenLibraryStage,
} from '../../state/useShowViews';
import type { Stage } from '../../protocol/wireTypes';
import { CarriedLamps } from '../group/CarriedLamps';
import { Mixer } from '../mixer/Mixer';
import { FixtureList } from '../fixture-list/FixtureList';
import { LibraryStageView } from '../stage/LibraryStageView';
import { StageView } from '../stage/StageView';
import { FixtureTypeView, LibraryTypeTitle, TypeTitle } from './FixtureTypeView';
import { StageMain } from './StageMain';
import { useProgramTrackWindow } from './useProgramTrackWindow';

/** For screen readers. */
const LABELS: Record<WorkspaceWithStage, string> = {
  monitor: 'Monitor',
  patch: 'Patch',
  assign: 'Assign',
};

/**
 * The three workspaces with the active stage. `patch` edits the fixtures and, in place of list and stage, the
 * open fixture type or a library entry as read-only. `assign` fills groups and zones. `monitor` shows the
 * light of the show or the blind mix, with the mixer below.
 */
export function StageWorkspace({ workspace }: { workspace: WorkspaceWithStage }) {
  const patchMode = useUiStore((s) => s.patchMode);
  const mode = workspace === 'patch' ? patchMode : workspace;
  const openGroup = useOpenGroup();
  const openFixtureType = useOpenFixtureType();
  const libraryFixtureType = useOpenLibraryFixtureType();
  const libraryStage = useOpenLibraryStage();
  const playing = useLiveStore((s) => s.playing);
  const label = LABELS[workspace];
  const readStage = mode === 'patch' ? libraryStage : undefined;
  const bar = (
    <WorkspaceBar
      end={
        readStage ? (
          <Button
            look="text"
            disabled={playing}
            title={playing ? STOP_FIRST : 'Copy the stage into the show and play on the copy'}
            onClick={() => commands.importOpenLibraryStage(readStage.id)}
          >
            Import to Show
          </Button>
        ) : mode === 'type' && libraryFixtureType ? (
          <Button
            look="text"
            title="Copy the fixture type onto the stage and edit the copy"
            onClick={() => commands.importFixtureTypeToStage(libraryFixtureType.id)}
          >
            Import to Stage
          </Button>
        ) : undefined
      }
    >
      {readStage ? (
        <LibraryStageTitle stage={readStage} />
      ) : mode !== 'type' ? (
        <StageTitle />
      ) : libraryFixtureType ? (
        <LibraryTypeTitle fixtureType={libraryFixtureType} />
      ) : (
        <TypeTitle fixtureType={openFixtureType} />
      )}
    </WorkspaceBar>
  );
  switch (mode) {
    case 'assign':
      return (
        <StageMain label={label} bar={bar} beside={<FixtureList key="fill" use="fill" />}>
          <StageView key="assign" mode="assign" openGroup={openGroup} />
          <CarriedLamps />
        </StageMain>
      );
    case 'monitor':
      return (
        <StageMain
          label={label}
          bar={bar}
          beside={<FixtureList key="explain" use="explain" />}
          below={<MonitorMixer />}
        >
          <StageView key="monitor" mode="monitor" />
        </StageMain>
      );
    case 'patch':
      return readStage ? (
        <StageMain
          label={label}
          bar={bar}
          beside={<FixtureList key="read" use="read" stage={readStage} />}
        >
          <LibraryStageView key={readStage.id} stage={readStage} />
        </StageMain>
      ) : (
        <StageMain label={label} bar={bar} beside={<FixtureList key="build" use="build" />}>
          <StageView key="patch" mode="patch" />
        </StageMain>
      );
    case 'type': {
      const fixtureType = libraryFixtureType ?? openFixtureType;
      return (
        <StageMain label={label} bar={bar}>
          {fixtureType ? (
            <FixtureTypeView
              fixtureType={fixtureType}
              readOnly={libraryFixtureType !== undefined}
            />
          ) : null}
        </StageMain>
      );
    }
  }
}

/** Without the ghost strip, because no groups are added here. */
function MonitorMixer() {
  const ref = useRef<HTMLDivElement>(null);
  const columns = useProgramTrackWindow(useElementSize(ref).width);
  return (
    <div ref={ref} className="monitor-mixer">
      <Mixer view="arrange" columns={columns} ghost={false} />
    </div>
  );
}

function LibraryStageTitle({ stage }: { stage: Stage }) {
  return (
    <>
      <WorkspaceBarTitle kind="stage" name={stage.name} />
      <span className="workspace-bar-state">library · read only</span>
    </>
  );
}

function StageTitle() {
  const stage = useActiveStage();
  const stages = useEngineStore((s) => s.show.stages);
  return (
    <WorkspaceBarTitle
      kind="stage"
      name={stage.name}
      number={siblingNumbers(stages).get(stage.id)}
    />
  );
}
