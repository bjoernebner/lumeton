import { Button } from '../../atoms/Button';
import { FoldAllGlyph } from '../../atoms/FoldAllGlyph';
import { RIGHT_COLUMN_W } from '../../lib/rowGeometry';
import { useUiStore } from '../../state/uiStore';

function FollowGlyph() {
  return (
    <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden>
      <path
        d="M12.5 2.5v11M2.5 8h7M7 5l3 3-3 3"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

/** The keys for follow and fold, in the corner above the track heads. */
export function ArrangementKeys({ trackIds }: { trackIds: readonly string[] }) {
  // Shows off while scrolling by hand suspends it, although it stays on.
  const follows = useUiStore((s) => s.followPlayhead && !s.followSuspended);
  const setFollowPlayhead = useUiStore((s) => s.setFollowPlayhead);
  const anyUnfolded = useUiStore((s) => trackIds.some((id) => s.unfoldedTrackIds.has(id)));
  const foldAllTracks = useUiStore((s) => s.foldAllTracks);
  const unfoldAllTracks = useUiStore((s) => s.unfoldAllTracks);
  return (
    <div className="arrangement-corner" style={{ width: RIGHT_COLUMN_W }}>
      <Button
        className="arrangement-tool-key"
        title="Follow playhead"
        pressed={follows}
        onClick={() => setFollowPlayhead(!follows)}
      >
        <FollowGlyph />
        follow
      </Button>
      <Button
        className="arrangement-tool-key"
        title={anyUnfolded ? 'Fold all tracks' : 'Unfold all tracks'}
        disabled={trackIds.length === 0}
        onClick={() => (anyUnfolded ? foldAllTracks() : unfoldAllTracks(trackIds))}
      >
        <FoldAllGlyph fold={anyUnfolded} />
        {anyUnfolded ? 'fold all' : 'unfold all'}
      </Button>
    </div>
  );
}
