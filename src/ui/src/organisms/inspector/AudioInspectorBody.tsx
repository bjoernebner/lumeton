import { Button } from '../../atoms/Button';
import { SettingRow } from '../../atoms/SettingRow';
import { WarningMark } from '../../atoms/WarningMark';
import { NumberField } from '../../molecules/NumberField';
import { SettingSection } from '../../molecules/SettingSection';
import { useEngineStore } from '../../state/connectedStores';
import {
  chooseProgramAudio,
  missingAudioTitle,
  showProgramAudioInFolder,
} from '../../state/programAudio';
import { commands } from '../../state/commands';
import { fileLabelFromAudioPath } from '../../lib/audioPath';
import { desktopOnly } from '../../lib/desktopApp';
import type { Program } from '../../protocol/wireTypes';

/**
 * The audio of the active program: its file and where it starts against bar 1. In a browser with remote
 * access the file cannot be changed, because the dialogs would open on the other computer.
 */
export function AudioInspectorBody({ program }: { program: Program }) {
  const audioPath = program.audioPath;
  const missing = useEngineStore((s) => s.programsWithoutAudioFile.includes(program.id));
  const offsetMs = Math.round(program.audioOffsetMs);
  return (
    <div className="setting-form">
      <SettingSection>
        <SettingRow
          label="file"
          glyph={missing ? <WarningMark title={missingAudioTitle(program)} /> : undefined}
          fieldKey={
            audioPath ? (
              // A disabled button gets no pointer events, so the span carries the tooltip.
              <span title={desktopOnly}>
                <Button
                  look="field"
                  title={desktopOnly ? undefined : 'Open containing folder'}
                  disabled={desktopOnly !== undefined}
                  onClick={() => void showProgramAudioInFolder(audioPath)}
                >
                  <svg viewBox="0 0 12 10" width="12" height="10" aria-hidden>
                    <path
                      d="M1 2h3.5l1 1.2H11V9H1z"
                      fill="none"
                      stroke="currentColor"
                      strokeWidth="1.2"
                      strokeLinejoin="round"
                    />
                  </svg>
                </Button>
              </span>
            ) : undefined
          }
        >
          <button
            type="button"
            className="setting-well"
            title={desktopOnly ?? audioPath ?? 'Link audio…'}
            disabled={desktopOnly !== undefined}
            onClick={() => void chooseProgramAudio(program.id)}
          >
            {audioPath ? (
              fileLabelFromAudioPath(audioPath)
            ) : (
              <span className="setting-well-none">none</span>
            )}
          </button>
        </SettingRow>
        <SettingRow
          label="offset"
          title="Where the audio starts against bar 1"
          value={
            <NumberField
              value={offsetMs}
              unit="ms"
              ariaLabel="Start offset in milliseconds"
              onChange={(ms) => commands.setProgramAudioOffsetMs(program.id, ms)}
            />
          }
        />
      </SettingSection>
    </div>
  );
}
