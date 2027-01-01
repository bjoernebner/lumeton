import { useEffect, useRef } from 'react';
import { Button } from '../../atoms/Button';
import { leaveTour, openDemoShow, startTourOn } from '../../state/tour';
import { useUiStore } from '../../state/uiStore';

const ASSETS = import.meta.env.BASE_URL;

/** The names are those in the factory library. */
const STAGES = [
  {
    name: 'Band on Stands',
    lamps: '12 lamps, left, right and behind',
    picture: 'band-on-stands',
  },
  {
    name: 'Mobile DJ',
    lamps: '4 moving heads, 4 uplights, 2 pixel bars',
    picture: 'mobile-dj',
  },
  {
    name: 'Live Club',
    lamps: '21 lamps, 8 of them moving heads',
    picture: 'live-club',
  },
] as const;

export function TourStart() {
  const offered = useUiStore((s) => s.tour?.kind === 'offered');
  return offered ? <StartDialog /> : null;
}

function StartDialog() {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    // Else the first stage has the focus and shows the ring.
    dialog?.focus();
    return () => dialog?.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className="tour-start"
      aria-label="Make your first light"
      tabIndex={-1}
      onKeyDown={(e) => {
        // Chromium closes a dialog on the second Escape even when `cancel` is prevented.
        e.stopPropagation();
        if (e.key === 'Escape') e.preventDefault();
      }}
      onKeyUp={(e) => e.stopPropagation()}
    >
      <img
        className="tour-start-logo"
        src={`${ASSETS}brand/lumeton-wordmark-outlined.svg`}
        alt=""
      />
      <h2 className="tour-start-title">Make your first light</h2>
      <p className="tour-text">Pick a stage. It is only drawn, so you need no lamps yet.</p>
      <div className="tour-stages">
        {STAGES.map((stage) => (
          <Button key={stage.name} className="tour-stage" onClick={() => startTourOn(stage.name)}>
            <img src={`${ASSETS}tour/${stage.picture}.webp`} alt="" />
            <span className="tour-stage-name">{stage.name}</span>
            <span className="tour-stage-lamps">{stage.lamps}</span>
          </Button>
        ))}
      </div>
      <div className="tour-keys">
        <Button look="text" onClick={openDemoShow}>
          Open Demo Show
        </Button>
        <Button look="text" className="tour-skip" onClick={leaveTour}>
          Skip
        </Button>
      </div>
    </dialog>
  );
}
