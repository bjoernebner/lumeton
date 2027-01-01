import { RemoteCodeField } from '../molecules/RemoteCodeField';
import { useConnectionStore } from '../state/connectedStores';

/** Shown while no engine is connected. */
export function ConnectionPage() {
  const startLine = useConnectionStore((s) => s.startLine);
  const attemptFailed = useConnectionStore((s) => s.attemptFailed);
  const enterCode = useConnectionStore((s) => s.enterCode);
  return (
    <main className="connection-page">
      <img src={`${import.meta.env.BASE_URL}brand/lumeton-wordmark-outlined.svg`} alt="Lumeton" />
      {enterCode ? (
        <RemoteCodeField onCode={enterCode} />
      ) : (
        <p>
          {attemptFailed
            ? 'no connection, retrying'
            : startLine === null
              ? 'connecting…'
              : startLine}
        </p>
      )}
    </main>
  );
}
