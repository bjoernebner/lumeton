import { Fragment } from 'react';
import { ListRow } from '../../atoms/ListRow';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { siblingNumbers } from '../../lib/siblingNames';
import { SettingSection } from '../../molecules/SettingSection';
import type { Clip, Group, Scene, Program } from '../../protocol/wireTypes';
import { sceneOfClip } from '../../show/clipContent';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { accentColorCss } from '../../theme/colorPalette';
import { openClip } from '../track/openClip';

/** The group of the scene and the clips that play it. */
export function SceneInspectorBody({ group, scene }: { group: Group; scene: Scene }) {
  return (
    <div className="setting-form">
      <SettingSection>
        <SettingRow label="group">
          <SettingText>{group.name}</SettingText>
        </SettingRow>
      </SettingSection>
      <PlayedInSection group={group} scene={scene} />
    </div>
  );
}

interface PlayingClip {
  readonly trackId: string;
  readonly clip: Clip;
  readonly onPad: boolean;
}

/** Fixed or on a key. */
function clipsPlaying(program: Program, group: Group, scene: Scene): PlayingClip[] {
  const track = program.tracks.find((item) => item.groupId === group.id);
  if (!track) return [];
  const picks = (clip: Clip) => {
    const setting = sceneOfClip(clip)?.sceneId;
    if (!setting) return false;
    return 'value' in setting
      ? setting.value === scene.id
      : setting.curve.keys.some((key) => key.value === scene.id);
  };
  return [
    ...track.arrangementClips.map((placed) => ({ clip: placed.clip, onPad: false })),
    ...track.performClips.flatMap((placed) => (placed ? [{ clip: placed.clip, onPad: true }] : [])),
  ]
    .filter(({ clip }) => picks(clip))
    .map((played) => ({ ...played, trackId: track.id }));
}

/** While the show plays, clips of other programs cannot be opened, because that would start their program. */
function PlayedInSection({ group, scene }: { group: Group; scene: Scene }) {
  const programs = useEngineStore((s) => s.show.programs);
  const activeProgramId = useEngineStore((s) => s.session.activeProgramId);
  const playing = useLiveStore((s) => s.playing);
  const programNumbers = siblingNumbers(programs);
  const byProgram = programs
    .map((program) => ({ program, clips: clipsPlaying(program, group, scene) }))
    .filter(({ clips }) => clips.length > 0);
  if (byProgram.length === 0) return null;
  const open = (program: Program, played: PlayingClip) =>
    openClip({
      programId: program.id,
      trackId: played.trackId,
      clipId: played.clip.id,
      onPad: played.onPad,
    });
  return (
    <SettingSection head="played in">
      {byProgram.map(({ program, clips }) => {
        const blocked = program.id !== activeProgramId && playing;
        return (
          <Fragment key={program.id}>
            <div className="list-rows-heading" title={program.name}>
              <NameWithSuffix
                name={program.name}
                number={programNumbers.get(program.id)}
                shortens
              />
            </div>
            <ul className="list-rows" aria-label={`Clips in ${program.name}`}>
              {clips.map((played) => (
                <ListRow
                  key={played.clip.id}
                  name={played.clip.name}
                  accent={accentColorCss(group.color)}
                  title={
                    blocked
                      ? `Stop playback to switch to ${program.name}`
                      : `Open ${played.clip.name} in ${played.onPad ? 'perform' : 'arrange'}`
                  }
                  onClick={blocked ? undefined : () => open(program, played)}
                />
              ))}
            </ul>
          </Fragment>
        );
      })}
    </SettingSection>
  );
}
