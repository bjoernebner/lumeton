import { BrowserDock } from '../organisms/docks/BrowserDock';
import { InspectorDock } from '../organisms/docks/InspectorDock';
import { Field } from '../organisms/field/Field';
import { SettingsPanel } from '../organisms/settings/SettingsPanel';
import { StatusBar } from '../organisms/status/StatusBar';
import { TransportBar } from '../organisms/transport/TransportBar';
import { EffectWorkspace } from '../organisms/workspaces/EffectWorkspace';
import { ProgramWorkspace } from '../organisms/workspaces/ProgramWorkspace';
import { StageWorkspace } from '../organisms/workspaces/StageWorkspace';
import type { Workspace } from '../state/uiLayout';
import { useUiStore } from '../state/uiStore';
import { ShellLayout } from '../templates/ShellLayout';

/** Arrange and Perform are one component, so the mixer stays mounted when the view switches. */
function WorkspaceView({ workspace }: { workspace: Workspace }) {
  switch (workspace) {
    case 'arrange':
    case 'perform':
      return <ProgramWorkspace view={workspace} />;
    case 'effect':
      return <EffectWorkspace />;
    case 'monitor':
    case 'patch':
    case 'assign':
      return <StageWorkspace workspace={workspace} />;
    case 'settings':
      return <SettingsPanel />;
  }
}

/** The main screen. The Settings have no docks. */
export function EditorPage() {
  const workspace = useUiStore((s) => s.workspace);
  return (
    <ShellLayout
      transport={<TransportBar />}
      browser={workspace === 'settings' ? null : <BrowserDock />}
      workspace={<WorkspaceView workspace={workspace} />}
      field={<Field />}
      inspector={workspace === 'settings' ? null : <InspectorDock />}
      statusBar={<StatusBar />}
    />
  );
}
