//! The WebSocket of one client: the handshake, then messages both ways.

use super::request::Request;
use super::respond;
use crate::engine_thread::{ClientId, EngineEvent};
use crate::host_log::{Area, host_log};
use crate::outbox::{self, Next, OutboxReader};
use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use tungstenite::handshake::derive_accept_key;
use tungstenite::protocol::Role;
use tungstenite::{Message, WebSocket};

/// How long to wait for input before looking at the outbox again.
const POLL: Duration = Duration::from_millis(5);
/// A browser answers a ping by itself.
const PING_EVERY: Duration = Duration::from_secs(2);
/// Pings in a row without a sign of life until a client counts as gone, about 10 seconds. Counting
/// pings and not time means a computer that slept does not drop every client.
const PINGS_UNTIL_GONE: u64 = 5;
/// Bytes on their way that give the client one more ping of time, for 32 kB a second. The system
/// takes a whole show at once, and the client can only answer after all of it has arrived.
const BYTES_PER_PING: u64 = 64 * 1024;
/// Live frames that may be on their way. Each is followed by a ping, whose answer says that it
/// arrived. Without a limit the system would queue megabytes for a slow network. Four keep the full
/// rate up to a round trip of 90 ms.
const LIVE_FRAMES_UNDER_WAY: u64 = 4;

/// Runs until either side closes or `allowed` turns false, when remote access ends.
pub(super) fn serve(
    mut stream: TcpStream,
    request: Request,
    client: ClientId,
    events: &Sender<EngineEvent>,
    allowed: impl Fn() -> bool,
) {
    let key = match request.header("sec-websocket-key") {
        Some(key) if request.header("sec-websocket-version") == Some("13") => key,
        _ => {
            respond(
                &mut stream,
                "400 Bad Request",
                "A WebSocket needs Sec-WebSocket-Key and version 13.",
            );
            return;
        }
    };
    let answer = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        derive_accept_key(key.as_bytes())
    );
    if let Err(error) = stream.write_all(answer.as_bytes()) {
        host_log(
            Area::Server,
            format_args!("WebSocket handshake failed: {error}"),
        );
        return;
    }
    // A write must not wait longer than a read either, so this thread notices when the client is
    // gone.
    let timeouts = stream
        .set_read_timeout(Some(POLL))
        .and_then(|()| stream.set_write_timeout(Some(POLL)));
    if let Err(error) = timeouts {
        host_log(
            Area::Server,
            format_args!("WebSocket could not be set up: {error}"),
        );
        return;
    }
    let stream = ClientStream::new(stream);
    let mut socket = WebSocket::from_partially_read(stream, request.after, Role::Server, None);
    let (writer, reader) = outbox::outbox();
    if events
        .send(EngineEvent::Joined {
            client,
            outbox: writer,
        })
        .is_err()
    {
        return;
    }
    if let Err(error) = exchange(&mut socket, client, &reader, events, allowed, Instant::now) {
        host_log(Area::Server, format_args!("Client {client}: {error}"));
    }
    let _ = events.send(EngineEvent::Left { client });
}

/// The connection to a client. It watches for signs of life.
struct ClientStream<S> {
    stream: S,
    /// The network took no more at the last write, so the next write that works is a sign of life.
    full: bool,
    /// Since the last ping.
    sign_of_life: bool,
    /// Since the connection began.
    written: u64,
}

impl<S> ClientStream<S> {
    fn new(stream: S) -> Self {
        Self {
            stream,
            full: false,
            sign_of_life: false,
            written: 0,
        }
    }
}

impl<S: Read> Read for ClientStream<S> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.stream.read(buffer)?;
        self.sign_of_life = true;
        Ok(read)
    }
}

impl<S: Write> Write for ClientStream<S> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.stream.write(bytes);
        match &written {
            Ok(length) => {
                self.sign_of_life |= std::mem::take(&mut self.full);
                self.written += *length as u64;
            }
            Err(error) => self.full |= is_pending(error),
        }
        written
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// What went out before a ping. The answer brings it back and so tells how far the client has read,
/// even if it only answers the last of several pings.
#[derive(Clone, Copy, Default)]
struct PingMark {
    live_frames: u64,
    written: u64,
}

impl PingMark {
    fn of<S>(live_frames: u64, socket: &WebSocket<ClientStream<S>>) -> Self {
        Self {
            live_frames,
            written: socket.get_ref().written,
        }
    }

    fn ping(self) -> Message {
        let mark = [self.live_frames.to_be_bytes(), self.written.to_be_bytes()].concat();
        Message::Ping(mark.into())
    }

    /// The mark that `answer` brings back, limited to what is plausible.
    fn after(self, answer: &[u8], sent: Self) -> Self {
        let (numbers, _) = answer.as_chunks::<8>();
        let &[live_frames, written] = numbers else {
            return self;
        };
        Self {
            live_frames: u64::from_be_bytes(live_frames).clamp(self.live_frames, sent.live_frames),
            written: u64::from_be_bytes(written).clamp(self.written, sent.written),
        }
    }
}

/// Alternates between writing and reading until either side closes or the client is gone. `now` is
/// the clock.
fn exchange<S: Read + Write>(
    socket: &mut WebSocket<ClientStream<S>>,
    client: ClientId,
    reader: &OutboxReader,
    events: &Sender<EngineEvent>,
    allowed: impl Fn() -> bool,
    now: impl Fn() -> Instant,
) -> Result<(), Box<tungstenite::Error>> {
    // The first live frame follows the greeting, so an answered ping means the client has the whole
    // show. Only then can it count as gone, because a slow network may take long for the greeting.
    let mut live_sent: u64 = 0;
    // As of the last answer.
    let mut arrived = PingMark::default();
    let mut answers_pings = false;
    let mut next_ping = now();
    let mut pings_without_sign = 0;
    loop {
        if !allowed() {
            return Ok(());
        }
        if live_sent > 0 && now() >= next_ping {
            next_ping = now() + PING_EVERY;
            let sign_of_life = std::mem::take(&mut socket.get_mut().sign_of_life);
            if sign_of_life || !answers_pings {
                pings_without_sign = 0;
            } else if pings_without_sign
                >= PINGS_UNTIL_GONE + (socket.get_ref().written - arrived.written) / BYTES_PER_PING
            {
                host_log(
                    Area::Server,
                    format_args!("Client {client} no longer answers and was disconnected."),
                );
                return Ok(());
            }
            pings_without_sign += 1;
            let mark = PingMark::of(live_sent, socket);
            is_out(socket.write(mark.ping()))?;
        }
        // The next message leaves the outbox only after the one before is out.
        let mut room = is_out(socket.flush())?;
        while room {
            match reader.next() {
                Next::Message(text) => {
                    room = is_out(socket.write(Message::text(text)))? && is_out(socket.flush())?;
                }
                Next::Closed => return Ok(()),
                Next::Empty => {
                    // Live frames replace each other in the outbox, so the next one to go is always
                    // the newest.
                    if live_sent - arrived.live_frames < LIVE_FRAMES_UNDER_WAY
                        && let Some(live) = reader.newest_live()
                    {
                        live_sent += 1;
                        is_out(socket.write(Message::text(live)))?;
                        let mark = PingMark::of(live_sent, socket);
                        is_out(socket.write(mark.ping()))?;
                        is_out(socket.flush())?;
                    }
                    break;
                }
            }
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                let message = EngineEvent::Message {
                    client,
                    text: text.to_string(),
                };
                if events.send(message).is_err() {
                    return Ok(());
                }
            }
            Ok(Message::Close(_))
            | Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                return Ok(());
            }
            Ok(Message::Pong(answer)) => {
                answers_pings = true;
                arrived = arrived.after(&answer, PingMark::of(live_sent, socket));
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(error)) if is_pending(&error) => {}
            Err(error) => return Err(Box::new(error)),
        }
    }
}

/// False while the network is slow and the rest waits in the buffer of the socket.
fn is_out(sent: tungstenite::Result<()>) -> Result<bool, Box<tungstenite::Error>> {
    match sent {
        Ok(()) => Ok(true),
        Err(tungstenite::Error::Io(error)) if is_pending(&error) => Ok(false),
        Err(error) => Err(Box::new(error)),
    }
}

/// A read timeout is `WouldBlock` on Unix and `TimedOut` on Windows.
fn is_pending(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{connect, host, read_type};
    use super::*;

    #[test]
    fn a_client_is_greeted_and_gets_an_ack() {
        let host = host();
        let mut socket = connect(&host.url());
        for wanted in ["catalog", "library", "show", "audio"] {
            read_type(&mut socket, wanted);
        }
        socket
            .send(Message::text(
                r#"{"formatVersion":1,"type":"command","requestId":"u","op":"session.undo","body":{}}"#,
            ))
            .unwrap();
        let ack = read_type(&mut socket, "ack");
        assert!(ack.contains("\"requestId\":\"u\""));
        assert!(ack.contains("\"ok\":true"));
    }

    #[test]
    fn every_client_sees_a_show_change_and_only_the_sender_gets_the_ack() {
        let host = host();
        let mut editor = connect(&host.url());
        let mut viewer = connect(&host.url());
        read_type(&mut editor, "audio");
        read_type(&mut viewer, "audio");
        editor
            .send(Message::text(
                r#"{"formatVersion":1,"type":"command","requestId":"n","op":"show.new","body":{}}"#,
            ))
            .unwrap();
        read_type(&mut editor, "ack");
        read_type(&mut editor, "show");
        let first = viewer.read().unwrap().to_text().unwrap().to_string();
        assert!(first.contains("\"type\":\"show\""), "{first}");
    }

    #[test]
    fn every_client_reads_the_line_about_real_time_priority_once() {
        let host = host();
        // The desktop shell first connects once to test the port; the UI comes after it.
        let mut connected = connect(&host.url());
        read_type(&mut connected, "audio");
        host.events
            .send(EngineEvent::WithoutRealTimePriority)
            .unwrap();
        let line = read_type(&mut connected, "error");
        assert!(line.contains("runs without real-time priority"), "{line}");

        let mut later = connect(&host.url());
        let line = read_type(&mut later, "error");
        assert!(line.contains("runs without real-time priority"), "{line}");
        for client in [&mut connected, &mut later] {
            client.send(Message::text("no message")).unwrap();
            let next = read_type(client, "error");
            assert!(!next.contains("real-time priority"), "{next}");
        }
    }

    /// A simulated network: what the device sends at each look, and how many bytes the network
    /// takes at each write.
    struct TestNetwork<Send, Take> {
        device_sends: Send,
        takes: Take,
        carried: Vec<u8>,
    }

    impl<Send: FnMut() -> Vec<u8>, Take> Read for TestNetwork<Send, Take> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let sent = (self.device_sends)();
            if sent.is_empty() {
                return Err(ErrorKind::WouldBlock.into());
            }
            buffer[..sent.len()].copy_from_slice(&sent);
            Ok(sent.len())
        }
    }

    impl<Send, Take: FnMut() -> usize> Write for TestNetwork<Send, Take> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let length = (self.takes)().min(bytes.len());
            if length == 0 {
                return Err(ErrorKind::WouldBlock.into());
            }
            self.carried.extend_from_slice(&bytes[..length]);
            Ok(length)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The answer of a browser to the ping after live frame `number`, masked with zeros.
    fn pong(number: u64) -> Vec<u8> {
        let mark = [number.to_be_bytes(), [0; 8]].concat();
        [&[0x8A, 0x90, 0, 0, 0, 0], &mark[..]].concat()
    }

    /// Runs until the client is gone or `end` seconds have passed; each look takes a tenth of a
    /// second. Returns the seconds and what the network carried.
    fn exchange_over(
        device_sends: impl FnMut() -> Vec<u8>,
        takes: impl FnMut() -> usize,
        reader: &OutboxReader,
        end: f64,
    ) -> (f64, Vec<u8>) {
        let network = TestNetwork {
            device_sends,
            takes,
            carried: Vec::new(),
        };
        let start = Instant::now();
        let looks = std::cell::Cell::new(0);
        let passed = || Duration::from_millis(100) * looks.get();
        let mut socket = WebSocket::from_raw_socket(ClientStream::new(network), Role::Server, None);
        let client = ClientId {
            number: 1,
            on_this_computer: false,
        };
        let (events, _received) = std::sync::mpsc::channel();
        exchange(
            &mut socket,
            client,
            reader,
            &events,
            || passed().as_secs_f64() < end,
            || {
                looks.set(looks.get() + 1);
                start + passed()
            },
        )
        .unwrap();
        let carried = std::mem::take(&mut socket.get_mut().stream.carried);
        (passed().as_secs_f64(), carried)
    }

    #[test]
    fn a_client_is_gone_seconds_after_its_last_sign_of_life_but_not_before_it_has_the_show() {
        for answers_the_first_ping in [true, false] {
            let (writer, reader) = outbox::outbox();
            writer.send("show".into()).unwrap();
            writer.send_live("live".into());
            let mut answer = answers_the_first_ping.then(|| pong(1));
            let device_sends = || answer.take().unwrap_or_default();
            let (seconds, _) = exchange_over(device_sends, || usize::MAX, &reader, 60.0);
            assert_eq!(seconds < 15.0, answers_the_first_ping, "{seconds} s");
            assert!(seconds > 8.0, "{seconds} s");
        }
    }

    #[test]
    fn a_client_a_slow_network_still_carries_a_show_to_is_not_gone() {
        // (size of the show, whether the system takes it at once, seconds on its way)
        for (show, whole, on_its_way) in [(400, false, 60.0), (1 << 20, true, 32.0)] {
            let (writer, reader) = outbox::outbox();
            writer.send_live("live".into());
            let mut answer = Some(pong(1));
            let mut writes = 0;
            // The first frame is out, then the show follows; only a byte gets through now and then.
            let takes = || {
                writes += 1;
                if writes == 1 {
                    writer.send("x".repeat(show)).unwrap();
                }
                if whole || writes == 1 {
                    return usize::MAX;
                }
                usize::from(writes % 5 == 0)
            };
            let device_sends = || answer.take().unwrap_or_default();
            let (seconds, _) = exchange_over(device_sends, takes, &reader, on_its_way);
            assert!(
                seconds >= on_its_way,
                "{show} bytes: gone after {seconds} s"
            );
        }
    }

    #[test]
    fn a_client_on_a_slow_network_gets_the_newest_live_frame_and_not_those_it_missed() {
        let (writer, reader) = outbox::outbox();
        writer.send_live("live 0.".into());
        // The system takes every byte, but the frames arrive much later.
        let mut looks = 0;
        let device_sends = || {
            looks += 1;
            writer.send_live(format!("live {looks}."));
            if looks == 50 { pong(4) } else { Vec::new() }
        };
        let (_, carried) = exchange_over(device_sends, || usize::MAX, &reader, 9.0);
        let carried = String::from_utf8_lossy(&carried);
        let frames: Vec<&str> = carried
            .split("live ")
            .skip(1)
            .filter_map(|frame| frame.split('.').next())
            .collect();
        assert_eq!(frames[..5], ["0", "1", "2", "3", "50"], "{carried:?}");
    }
}
