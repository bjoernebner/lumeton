use super::fixture_file::FixtureFileJob;
use super::{Outgoing, Session, SessionError};
use crate::library::MovedLibraryEntry;
use crate::protocol::{Ack, ServerMessage, encode};
use std::fmt::Display;
use uuid::Uuid;

#[derive(Debug, Default)]
pub(super) struct Applied {
    /// A side effect for the status bar.
    pub(super) message: Option<String>,
    /// What the command left out and why, for the Log.
    pub(super) log: Vec<String>,
    /// The entry that is new in the library.
    pub(super) library_entry_id: Option<Uuid>,
    /// Replaces the ack for a command that reads something.
    pub(super) answer: Option<String>,
    /// Passed on to the host.
    pub(super) host: Option<HostRequest>,
}

impl Applied {
    pub(super) fn answered(answer: String) -> Self {
        Self {
            answer: Some(answer),
            ..Self::default()
        }
    }

    pub(super) fn with_log(mut self, log: Vec<String>) -> Self {
        self.log = log;
        self
    }

    fn into_reply(self, request_id: String) -> Reply {
        match self.answer {
            Some(answer) => Reply::Answer(answer),
            None => Reply::Ack(Ack {
                request_id,
                ok: true,
                error: None,
                message: self.message,
                log: self.log,
                library_entry_id: self.library_entry_id,
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reply {
    Ack(Ack),
    Error {
        message: String,
    },
    /// The encoded message for a command that reads something.
    Answer(String),
    /// A console message that acted; the live frames show it. Or a command that waits for a file and
    /// is answered later.
    None,
}

/// [`Handled`] before encoding.
#[derive(Debug)]
pub(crate) struct Response {
    pub(crate) reply: Reply,
    pub(crate) news: News,
    pub(crate) host: Option<HostRequest>,
}

#[derive(Debug)]
pub struct Handled {
    /// The reply to the sender comes first.
    pub messages: Vec<Outgoing>,
    pub host: Option<HostRequest>,
}

/// A request that only the host can act on, because the session never touches devices or the
/// system.
#[derive(Debug)]
pub enum HostRequest {
    AllowUsbAccess,
    /// Whether the client shows the DMX output settings.
    LookForArtNet {
        looking: bool,
    },
    /// To run on a thread of its own. Its result goes to [`Session::finish_fixture_file`].
    ReadFixtureFile(FixtureFileJob),
}

/// What the clients have not heard yet. Whoever changes the show or the library sets it here, and
/// every way into the session ends by sending it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct News {
    pub(crate) show: bool,
    pub(crate) library: bool,
    /// Goes out with the library.
    pub(crate) moved: Vec<MovedLibraryEntry>,
    /// Encoded messages in the order they came up.
    pub(crate) lines: Vec<String>,
}

impl News {
    /// A Log line for a problem that no sender waits for.
    pub(super) fn report(&mut self, error: &dyn Display) {
        let message = error.to_string();
        self.lines.push(encode(&ServerMessage::Error {
            message: &message,
            to_everyone: true,
        }));
    }
}

impl Session {
    /// Answers a command, with what everyone has to hear of it. One that waits for a file is
    /// answered when the host has read it.
    pub(super) fn response_to(
        &mut self,
        request_id: String,
        result: Result<Applied, SessionError>,
    ) -> Response {
        let (reply, host) = match result {
            Ok(mut applied) => {
                let host = applied.host.take();
                let waits = matches!(host, Some(HostRequest::ReadFixtureFile(_)));
                let reply = if waits {
                    Reply::None
                } else {
                    applied.into_reply(request_id)
                };
                (reply, host)
            }
            Err(error) => (
                Reply::Ack(Ack::rejected(request_id, error.to_string())),
                None,
            ),
        };
        self.response(reply, host)
    }

    pub(super) fn response(&mut self, reply: Reply, host: Option<HostRequest>) -> Response {
        Response {
            reply,
            news: std::mem::take(&mut self.news),
            host,
        }
    }

    pub(super) fn handled(&self, response: Response) -> Handled {
        let reply = match response.reply {
            Reply::Ack(ack) => Some(encode(&ServerMessage::Ack(&ack))),
            Reply::Error { message } => Some(encode(&ServerMessage::Error {
                message: &message,
                to_everyone: false,
            })),
            Reply::Answer(text) => Some(text),
            Reply::None => None,
        };
        let mut messages: Vec<Outgoing> = reply.map(Outgoing::to_sender).into_iter().collect();
        messages.extend(self.messages_of(response.news));
        Handled {
            messages,
            host: response.host,
        }
    }

    /// For the ways into the session without a sender.
    pub(super) fn tell_everyone(&mut self) -> Vec<Outgoing> {
        let news = std::mem::take(&mut self.news);
        self.messages_of(news)
    }

    /// The lines first, then library and show, each once.
    pub(super) fn messages_of(&self, news: News) -> Vec<Outgoing> {
        let mut messages: Vec<Outgoing> =
            news.lines.into_iter().map(Outgoing::to_everyone).collect();
        if news.library {
            messages.push(Outgoing::to_everyone(
                self.library_message(None, &news.moved),
            ));
        }
        if news.show {
            messages.push(Outgoing::to_everyone(self.show_message()));
        }
        messages
    }
}
