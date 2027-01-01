import { useEffect, useRef, useState } from 'react';
import { Button } from '../../atoms/Button';
import { documentTitle } from '../../lib/documentTitle';
import { ModalDialog } from '../../molecules/ModalDialog';
import { useEngineStore } from '../../state/connectedStores';
import { saveShowWithDialog } from '../../state/fileDialogs';
import {
  dropUnsavedQuestion,
  isOpenQuestion,
  useUnsavedQuestion,
  type LeavingShow,
  type UnsavedQuestion,
} from '../../state/unsavedChanges';

const LEAVING_WORDS: Record<LeavingShow, string> = {
  close: 'closing Lumeton',
  new: 'starting a new show',
  open: 'opening another show',
};

/** Asks before unsaved changes would be lost. */
export function UnsavedChangesDialog() {
  const question = useUnsavedQuestion((s) => s.question);
  // Without the engine the question must go, or it would come back with the next connection and block new
  // ones.
  useEffect(() => dropUnsavedQuestion, []);
  return question && <Question question={question} />;
}

/**
 * `Save` goes on once the file is written. If saving fails the question stays and shows the error, because
 * the next step may be `Discard`.
 */
function Question({ question }: { question: UnsavedQuestion }) {
  const path = useEngineStore((s) => s.session.path);
  const [failure, setFailure] = useState<string | null>(null);
  const saving = useRef(false);
  const goOn = () => {
    dropUnsavedQuestion();
    question.proceed();
  };
  const save = async () => {
    if (saving.current) return;
    saving.current = true;
    setFailure(null);
    const outcome = await saveShowWithDialog();
    saving.current = false;
    // The question was answered while the file dialog was open.
    if (!isOpenQuestion(question)) return;
    switch (outcome.kind) {
      case 'saved':
        goOn();
        break;
      case 'cancelled':
        dropUnsavedQuestion();
        break;
      case 'failed':
        setFailure(outcome.reason);
        break;
    }
  };
  return (
    <ModalDialog
      title="Unsaved Changes"
      onClose={dropUnsavedQuestion}
      actions={
        <>
          <Button look="text" onClick={goOn}>
            Discard
          </Button>
          <Button look="text" onClick={dropUnsavedQuestion}>
            Cancel
          </Button>
          <Button look="text" className="is-main" onClick={() => void save()}>
            Save
          </Button>
        </>
      }
    >
      <p className="modal-dialog-text">
        {`Save the changes to ${documentTitle(path)} before ${LEAVING_WORDS[question.leaving]}?`}
      </p>
      {failure && <p className="modal-dialog-text is-error">{failure}</p>}
    </ModalDialog>
  );
}
