import { useAllGroups } from '../../state/useShowViews';
import { Fragment } from 'react';
import { ListRow } from '../../atoms/ListRow';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { siblingNumbers } from '../../lib/siblingNames';
import { SettingSection } from '../../molecules/SettingSection';
import { clipsPlayingEffect } from '../../show/trackClips';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { accentColorCss } from '../../theme/colorPalette';
import { openClip } from '../track/openClip';

/**
 * Every clip that plays the effect, by program. A click opens the clip. While the show plays, clips of other
 * programs cannot be opened, because that would start their program.
 */
export function EffectUsedBySection({ effectId }: { effectId: string }) {
  const programs = useEngineStore((s) => s.show.programs);
  const groups = useAllGroups();
  const activeProgramId = useEngineStore((s) => s.session.activeProgramId);
  const playing = useLiveStore((s) => s.playing);
  const users = clipsPlayingEffect(programs, effectId);
  if (users.length === 0) return null;
  const programNumbers = siblingNumbers(programs);
  const byProgram = programs
    .map((program) => ({ program, clips: users.filter((user) => user.program.id === program.id) }))
    .filter(({ clips }) => clips.length > 0);
  return (
    <SettingSection head="used by">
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
            <ul className="list-rows effect-used-by" aria-label={`Clips in ${program.name}`}>
              {clips.map(({ track, clip, padRow }) => {
                const group = groups.find((item) => item.id === track.groupId);
                if (!group) return null;
                return (
                  <ListRow
                    key={clip.id}
                    name={clip.name}
                    value={`${padRow === null ? 'arrange' : `pad ${padRow + 1}`} · ${group.name}`}
                    accent={accentColorCss(group.color)}
                    title={
                      blocked
                        ? `Stop playback to switch to ${program.name}`
                        : `Open ${clip.name} in ${padRow === null ? 'arrange' : 'perform'}`
                    }
                    onClick={
                      blocked
                        ? undefined
                        : () =>
                            openClip({
                              programId: program.id,
                              trackId: track.id,
                              clipId: clip.id,
                              onPad: padRow !== null,
                            })
                    }
                  />
                );
              })}
            </ul>
          </Fragment>
        );
      })}
    </SettingSection>
  );
}
