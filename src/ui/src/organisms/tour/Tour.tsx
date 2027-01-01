import { useEffect } from 'react';
import { Button } from '../../atoms/Button';
import { cx } from '../../lib/cx';
import { factoryEntryId, libraryFolderRowKey } from '../../lib/libraryTrees';
import type { Group, Track } from '../../protocol/wireTypes';
import { groupSourceType, type SourceType } from '../../show/clipContent';
import { isEffectGroup } from '../../show/groupTypes';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { trackPerform } from '../../state/liveStore';
import { leaveTour } from '../../state/tour';
import type { TourStep } from '../../state/uiSlices/tourSlice';
import { NO_FILTER } from '../../state/uiSlices/browserSlice';
import { useUiStore } from '../../state/uiStore';
import { useActiveProgram, useAllGroups } from '../../state/useShowViews';
import { accentColorCss } from '../../theme/colorPalette';
import { TourDrag, TourFrame } from './TourMarks';
import { tourPlaces, type TourPlace } from './tourPlaces';
import { stepDue, TOUR_BARS, TOUR_STEPS } from './tourSteps';

/** Mounted only in `perform`, so the tour waits while another workspace shows, until its last card. */
export function Tour() {
  const tour = useUiStore((s) => s.tour);
  const endTour = useUiStore((s) => s.endTour);
  const showId = useEngineStore((s) => s.show.id);
  const running = tour?.kind === 'running' ? tour : null;
  // The user opened another show meanwhile.
  const left = running !== null && running.showId !== showId;
  useEffect(() => {
    if (left) endTour();
  }, [left, endTour]);
  return running && !left ? <RunningTour reached={running.step} /> : null;
}

interface PlayedTrack {
  readonly track: Track;
  readonly group: Group;
}

const hasClip = ({ track }: PlayedTrack) => track.performClips.some((placed) => placed !== null);

function RunningTour({ reached }: { reached: TourStep }) {
  const program = useActiveProgram();
  const groups = useAllGroups();
  const goTo = useUiStore((s) => s.goToTourStep);
  const tracksOf = (type: SourceType): PlayedTrack[] =>
    program.tracks.flatMap((track) => {
      const group = groups.find((item) => item.id === track.groupId);
      return group && groupSourceType(group) === type ? [{ track, group }] : [];
    });
  const dim = tracksOf('dim');
  const color = tracksOf('color');
  const dimPlays = usePlays(dim);
  const colorPlays = usePlays(color);
  const step = stepDue(reached, {
    dimPlaced: dim.some(hasClip),
    dimPlays,
    colorPlays,
    speedTurned: groups.some((group) => isEffectGroup(group) && group.content.mix.speed !== 1),
  });
  useEffect(() => goTo(step), [goTo, step]);
  useEffect(() => arrangeFor(step), [step]);
  // The last card points to other workspaces, so whoever goes to one is done.
  useEffect(() => {
    if (step !== 'outlook') return undefined;
    return () => {
      const { workspace, endTour } = useUiStore.getState();
      if (workspace !== 'perform') endTour();
    };
  }, [step]);

  const { bars, title, text, effect } = TOUR_STEPS[step];
  const played = step === 'color' || step === 'speed' ? color : dim;
  const withClip = played.find(hasClip);
  const target = withClip ?? played[0];
  const effectId = useEngineStore((s) =>
    effect ? factoryEntryId(s, 'effect', effect.folder, effect.name) : undefined,
  );
  const toDrag =
    effect && effectId && target && !withClip ? { id: effectId, name: effect.name, target } : null;

  return (
    <>
      <section className="tour-card" aria-label="Tour">
        <div className="tour-bars" aria-hidden>
          {TOUR_BARS.map((bar) => (
            <span key={bar} className={cx('tour-bar', bar <= bars && 'is-lit')} />
          ))}
        </div>
        <h2 className="tour-card-title">{title}</h2>
        <p className="tour-text">{text}</p>
        <div className="tour-keys">
          {step === 'light' ? (
            <Button look="text" className="is-main" onClick={() => goTo('color')}>
              Next
            </Button>
          ) : null}
          {step === 'outlook' ? (
            <Button look="text" className="is-main" onClick={leaveTour}>
              Done
            </Button>
          ) : (
            <Button look="text" className="tour-skip" onClick={leaveTour}>
              Skip
            </Button>
          )}
        </div>
      </section>
      {placesOf(step, target, toDrag?.id).map((place) => (
        <TourFrame key={place.selector} place={place} />
      ))}
      {toDrag ? (
        <TourDrag
          key={toDrag.id}
          from={tourPlaces.libraryEntry(toDrag.id)}
          to={tourPlaces.freePad(toDrag.target.track.id)}
          name={toDrag.name}
          color={accentColorCss(toDrag.target.group.color)}
        />
      ) : null}
    </>
  );
}

function usePlays(tracks: readonly PlayedTrack[]): boolean {
  return useLiveStore((s) =>
    tracks.some(({ track }) => (trackPerform(s, track.id)?.row ?? null) !== null),
  );
}

function placesOf(
  step: TourStep,
  target: PlayedTrack | undefined,
  effectId: string | undefined,
): readonly TourPlace[] {
  if (step === 'light') return [tourPlaces.preview];
  if (step === 'outlook') return [tourPlaces.tab('arrange'), tourPlaces.tab('patch')];
  if (!target) return [];
  if (step === 'speed') return [tourPlaces.speed(target.group.id)];
  if (effectId === undefined) return [tourPlaces.startCell(target.track.id)];
  return [tourPlaces.libraryEntry(effectId), tourPlaces.freePad(target.track.id)];
}

/** For a drag only the folder of its effect is open, else `dim` pushes `color` out of the list. */
function arrangeFor(step: TourStep) {
  if (step === 'outlook') return;
  const ui = useUiStore.getState();
  ui.setInspectorOpen(true);
  ui.setPreviewCornerView('monitor');
  const folder = TOUR_STEPS[step].effect?.folder;
  if (!folder) return;
  ui.setBrowserOpen(true);
  ui.setEffectFilter(NO_FILTER);
  ui.showImportInBrowser('effects');
  ui.setBrowserList('effects', 'factory');
  ui.unfoldBrowserSection('effects');
  const key = (name: string) => libraryFolderRowKey('factory', 'effect', name);
  ui.foldBrowserRows(['dim', 'color'].map(key));
  ui.expandBrowserRows([key(folder)]);
}
