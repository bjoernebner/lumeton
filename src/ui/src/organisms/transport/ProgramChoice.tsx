import { useRef, useState } from 'react';
import { MenuItem } from '../../atoms/MenuItem';
import { MenuRule } from '../../atoms/MenuRule';
import { indexAfterMove, useSortableList } from '../../hooks/useSortableList';
import { useTypeAhead } from '../../hooks/useTypeAhead';
import { isTypingTarget, ShortcutLayer, useShortcut } from '../../keyboard/shortcuts';
import { EDIT_KEYS, isEditKey, PROGRAM_KEYS } from '../../lib/keyCommands';
import { cx } from '../../lib/cx';
import { desktopOnly } from '../../lib/desktopApp';
import { PROGRAM_MIME } from '../../lib/dragTypes';
import { siblingNumbers } from '../../lib/siblingNames';
import { BrowserRow } from '../../molecules/BrowserRow';
import { ChoiceList, ChoiceMark } from '../../molecules/ChoiceList';
import { rowMenu } from '../../molecules/rowMenu';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { chooseProgramAudio, missingAudioTitle } from '../../state/programAudio';
import { useUiStore } from '../../state/uiStore';
import { useActiveProgram, useDeleteBlockedReason } from '../../state/useShowViews';

/**
 * The active program and the list of all programs in show order. The number of a program is that of the MIDI
 * program change that selects it. Typing a name or a number jumps to a program, a drag changes the order.
 */
export function ProgramChoice() {
  const programs = useEngineStore((s) => s.show.programs);
  const active = useActiveProgram();
  const numbers = siblingNumbers(programs);
  return (
    <ChoiceList
      name={active.name}
      number={numbers.get(active.id)}
      title={`Program (${PROGRAM_KEYS.previous.cap}, ${PROGRAM_KEYS.next.cap})`}
      ariaLabel="Program"
      className="transport-place"
    >
      {(close) => <ProgramRows numbers={numbers} onPick={close} />}
    </ChoiceList>
  );
}

function ProgramRows({
  numbers,
  onPick,
}: {
  numbers: ReadonlyMap<string, number>;
  onPick: () => void;
}) {
  const programs = useEngineStore((s) => s.show.programs);
  const activeProgramId = useEngineStore((s) => s.session.activeProgramId);
  const withoutAudioFile = useEngineStore((s) => s.programsWithoutAudioFile);
  const inlineRenameId = useUiStore((s) => s.inlineRenameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const deleteBlockedReason = useDeleteBlockedReason();
  // The row of the context menu. The Delete key acts on it too.
  const [markedProgramId, setMarkedProgramId] = useState<string | null>(null);
  useShortcut(ShortcutLayer.menu, (e) => {
    if (!isEditKey(e, EDIT_KEYS.delete) || isTypingTarget(e.target) || !markedProgramId)
      return false;
    if (deleteBlockedReason(markedProgramId) === null) commands.removeProgram(markedProgramId);
    setMarkedProgramId(null);
    return true;
  });
  const sortable = useSortableList({
    count: programs.length,
    accepts: (types) => (types.includes(PROGRAM_MIME) ? 'move' : null),
    onDrop: (e, gap) => {
      const programId = e.dataTransfer.getData(PROGRAM_MIME);
      const from = programs.findIndex((item) => item.id === programId);
      const to = indexAfterMove(from, gap);
      if (from >= 0 && from !== to) commands.moveProgram(programId, to);
    },
  });
  const listRef = useRef<HTMLUListElement>(null);
  useTypeAhead((text) => {
    const byNumber = programs.findIndex((_, at) => String(at + 1) === text);
    const byName = programs.findIndex((program) => program.name.toLowerCase().startsWith(text));
    const index = byNumber === -1 ? byName : byNumber;
    // Without a match the index is -1, and nothing gets the focus.
    listRef.current?.children[index]?.querySelector('button')?.focus();
  });
  const numberWidth = `${String(programs.length).length}ch`;
  return (
    <>
      <ul ref={listRef} className="tree-list" {...sortable.list}>
        {programs.map((program, index) => {
          const isActive = program.id === activeProgramId;
          const audioMissing = withoutAudioFile.includes(program.id);
          return (
            <li key={program.id} className={cx(sortable.rowClass(index))} {...sortable.row(index)}>
              <BrowserRow
                leading={
                  <>
                    <ChoiceMark chosen={isActive} />
                    <span className="choice-list-number" style={{ minWidth: numberWidth }}>
                      {index + 1}
                    </span>
                  </>
                }
                selected={program.id === markedProgramId}
                label={program.name}
                labelNumber={numbers.get(program.id)}
                warning={audioMissing ? missingAudioTitle(program) : null}
                onSelect={() => {
                  commands.setActiveProgram(program.id);
                  onPick();
                }}
                rightClickSelects={false}
                onMenuOpen={() => setMarkedProgramId(program.id)}
                onRename={(name) => commands.renameProgram(program.id, name)}
                menuItems={rowMenu({
                  duplicate: () => commands.duplicateProgram(program.id),
                  extras: audioMissing
                    ? [
                        {
                          label: 'Locate Audio File…',
                          onSelect: () => void chooseProgramAudio(program.id),
                          disabled: desktopOnly !== undefined,
                          title: desktopOnly,
                        },
                      ]
                    : [],
                  remove: () => commands.removeProgram(program.id),
                  removeBlockedBy: deleteBlockedReason(program.id),
                  removeByKey: true,
                })}
                renaming={inlineRenameId === program.id}
                onRenameStart={() => startInlineRename(program.id)}
                onRenameDone={clearInlineRename}
                draggable
                onDragStart={(e) => {
                  e.dataTransfer.setData(PROGRAM_MIME, program.id);
                  e.dataTransfer.effectAllowed = 'move';
                }}
              />
            </li>
          );
        })}
      </ul>
      <MenuRule />
      <MenuItem onSelect={commands.addProgram}>+ program</MenuItem>
    </>
  );
}
