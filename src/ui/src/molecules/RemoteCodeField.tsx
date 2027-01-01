import { useState } from 'react';
import { cx } from '../lib/cx';
import type { RemoteCodeAnswer } from '../lib/remoteCode';

const DIGITS = 6;

/** Sends the code at its last digit. Enter sends the same digits again. */
export function RemoteCodeField({
  onCode,
}: {
  /** Gets the digits alone. */
  onCode: (code: string) => Promise<RemoteCodeAnswer>;
}) {
  const [text, setText] = useState('');
  const [sending, setSending] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);

  const send = async (code: string) => {
    if (sending || code.length !== DIGITS) return;
    setSending(true);
    const answer = await onCode(code);
    setSending(false);
    if (answer === 'wrong') setText('');
    setRefusal(refusalText(answer));
  };

  return (
    <form
      className="remote-code"
      onSubmit={(e) => {
        e.preventDefault();
        void send(digitsOf(text));
      }}
    >
      <input
        type="text"
        className="value-field remote-code-field"
        inputMode="numeric"
        enterKeyHint="go"
        autoComplete="off"
        autoFocus
        aria-label="Code"
        value={text}
        readOnly={sending}
        onChange={(e) => {
          const digits = digitsOf(e.target.value);
          if (digits.length > DIGITS) return;
          setText(e.target.value);
          setRefusal(null);
          if (digits !== digitsOf(text)) void send(digits);
        }}
      />
      <p className={cx(refusal !== null && 'remote-code-refusal')}>{refusal ?? 'code'}</p>
    </form>
  );
}

function digitsOf(text: string): string {
  return text.replace(/\D/g, '');
}

function refusalText(answer: RemoteCodeAnswer): string | null {
  if (answer === 'wrong') return 'Wrong code';
  return answer === 'tooSoon' ? 'Too fast, wait a second' : null;
}
