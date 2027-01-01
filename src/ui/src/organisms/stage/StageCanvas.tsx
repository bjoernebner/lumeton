import { useEffect, useRef, useState, type DragEventHandler, type ReactNode } from 'react';
import { usePointerOver } from '../../hooks/usePointerOver';
import { isTypingTarget, ShortcutLayer, useShortcut } from '../../keyboard/shortcuts';
import { cx } from '../../lib/cx';
import { isKeyCommand, KEY_COMMANDS } from '../../lib/keyCommands';
import { useEngineStore } from '../../state/connectedStores';
import type { StageContent } from './stageContent';
import type { StageInteraction } from './stageInteraction';
import { StageScene } from './stageScene';

/**
 * The element the 3D scene draws into. `keys` stand in its top left corner. They and the axis cross show only
 * under the pointer or with the keyboard on a key, except for a key that `stands`. `Home` shows the whole
 * stage only while the pointer is over it; elsewhere `Home` stops the transport.
 */
export function StageCanvas({
  content,
  interaction,
  onScene,
  onDragOver,
  onDrop,
  keys,
}: {
  content: StageContent;
  /** A new object builds a new scene. */
  interaction: StageInteraction;
  onScene: (scene: StageScene | null) => void;
  onDragOver?: DragEventHandler;
  onDrop?: DragEventHandler;
  keys?: ReactNode;
}) {
  const hostRef = useRef<HTMLDivElement>(null);
  const tagsRef = useRef<HTMLDivElement>(null);
  const keysRef = useRef<HTMLDivElement>(null);
  const [scene, setScene] = useState<StageScene | null>(null);
  const [noWebGl, setNoWebGl] = useState(false);
  const pointerOver = usePointerOver(hostRef);

  // Later content goes through `setContent`, so it does not build a new scene.
  const firstContent = useRef(content);
  useEffect(() => {
    const host = hostRef.current;
    const tags = tagsRef.current;
    if (!host || !tags) return;
    const created = StageScene.create(
      { host, tags, keys: keysRef.current },
      firstContent.current,
      interaction,
    );
    setScene(created);
    onScene(created);
    setNoWebGl(created === null);
    return () => created?.dispose();
  }, [interaction, onScene]);

  useEffect(() => scene?.setContent(content), [scene, content]);
  const showPublishCount = useEngineStore((s) => s.showPublishCount);
  useEffect(() => scene?.endDraft(), [scene, showPublishCount]);

  useShortcut(
    ShortcutLayer.center,
    (e) => {
      if (!scene || !pointerOver || isTypingTarget(e.target)) return false;
      if (isKeyCommand(e, KEY_COMMANDS.frameSelection)) scene.frameSelection();
      else if (isKeyCommand(e, KEY_COMMANDS.showWholeStage)) scene.showWhole();
      else return false;
      return true;
    },
    // A stage to watch has no camera to move.
    { enabled: interaction.kind !== 'watch' },
  );

  return (
    <div
      ref={hostRef}
      className={cx('stage3d', pointerOver && 'is-under-pointer')}
      onDragOver={onDragOver}
      onDrop={onDrop}
    >
      <div ref={tagsRef} className="stage3d-tags" />
      {keys ? (
        <div ref={keysRef} className="view-corner is-top-left">
          {keys}
        </div>
      ) : null}
      {noWebGl ? (
        <p className="stage3d-empty">
          The 3D stage needs WebGL, which this computer does not offer.
        </p>
      ) : null}
    </div>
  );
}
