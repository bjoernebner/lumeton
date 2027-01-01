use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};

/// A client this far behind is stuck. It is dropped and gets everything anew when it reconnects.
const ORDERED_LIMIT: usize = 256;

/// One outbox per client, written by the engine thread and read by the connection thread. Ordered
/// messages are never dropped. A live frame replaces the one before, because it holds the whole
/// live state.
pub(crate) struct OutboxWriter {
    ordered: SyncSender<String>,
    live: Arc<Mutex<Option<String>>>,
}

pub(crate) struct OutboxReader {
    ordered: Receiver<String>,
    live: Arc<Mutex<Option<String>>>,
}

pub(crate) enum Next {
    Message(String),
    Empty,
    /// The engine dropped this client or stopped.
    Closed,
}

#[derive(Debug)]
pub(crate) struct Overflow;

pub(crate) fn outbox() -> (OutboxWriter, OutboxReader) {
    let (ordered_tx, ordered_rx) = mpsc::sync_channel(ORDERED_LIMIT);
    let live = Arc::new(Mutex::new(None));
    (
        OutboxWriter {
            ordered: ordered_tx,
            live: Arc::clone(&live),
        },
        OutboxReader {
            ordered: ordered_rx,
            live,
        },
    )
}

impl OutboxWriter {
    /// Fails when the client is too far behind or its connection has closed.
    pub(crate) fn send(&self, text: String) -> Result<(), Overflow> {
        match self.ordered.try_send(text) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => Err(Overflow),
        }
    }

    pub(crate) fn send_live(&self, text: String) {
        // A poisoned slot still holds a whole string.
        *self.live.lock().unwrap_or_else(PoisonError::into_inner) = Some(text);
    }
}

impl OutboxReader {
    /// Ordered messages go out before any live frame.
    pub(crate) fn next(&self) -> Next {
        match self.ordered.try_recv() {
            Ok(text) => Next::Message(text),
            Err(TryRecvError::Disconnected) => Next::Closed,
            Err(TryRecvError::Empty) => Next::Empty,
        }
    }

    /// The newest live frame, once.
    pub(crate) fn newest_live(&self) -> Option<String> {
        self.live
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_frame_replaces_the_one_before_and_no_ordered_message() {
        let (writer, reader) = outbox();
        writer.send_live("live 1".into());
        writer.send("ack".into()).unwrap();
        writer.send_live("live 2".into());
        assert!(matches!(reader.next(), Next::Message(text) if text == "ack"));
        assert_eq!(reader.newest_live().as_deref(), Some("live 2"));
        assert_eq!(reader.newest_live(), None);
    }

    #[test]
    fn a_full_outbox_overflows_instead_of_dropping_messages() {
        let (writer, _reader) = outbox();
        for _ in 0..ORDERED_LIMIT {
            writer.send("show".into()).unwrap();
        }
        assert!(writer.send("show".into()).is_err());
    }

    #[test]
    fn the_reader_sees_when_the_engine_drops_the_client() {
        let (writer, reader) = outbox();
        drop(writer);
        assert!(matches!(reader.next(), Next::Closed));
    }
}
