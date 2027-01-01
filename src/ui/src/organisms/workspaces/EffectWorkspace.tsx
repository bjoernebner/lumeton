import { Button } from '../../atoms/Button';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { commands } from '../../state/commands';
import { useOpenEffect, useOpenLibraryEffect } from '../../state/useShowViews';
import { NodeEditor } from '../node-editor/NodeEditor';

/** The graph of the open effect, or of a library effect as read-only, which can be imported from here. */
export function EffectWorkspace() {
  const openEffect = useOpenEffect();
  const libraryEffect = useOpenLibraryEffect();
  const effect = libraryEffect ?? openEffect;
  return (
    <main className="workspace workspace-effect" aria-label="Effect">
      {effect ? (
        <NodeEditor
          key={`graph-${effect.id}`}
          effect={effect}
          readOnly={libraryEffect !== undefined}
          toolbar={
            <>
              <WorkspaceBarTitle
                kind="effect"
                symbol={<TypeSymbol type={effect.type} />}
                name={effect.name}
              />
              {libraryEffect ? (
                <span className="workspace-bar-state">library · read only</span>
              ) : null}
            </>
          }
          toolbarEnd={
            libraryEffect ? (
              <Button
                look="text"
                title="Copy the effect into the show and edit the copy"
                onClick={() => commands.importOpenLibraryEffect(libraryEffect.id)}
              >
                Import to Show
              </Button>
            ) : undefined
          }
        />
      ) : null}
    </main>
  );
}
