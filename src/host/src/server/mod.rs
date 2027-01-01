//! The one port of the host, for the WebSocket of every client and the UI files for a browser on
//! another device. It listens on this computer only, or on every network while remote access is on;
//! a device in the network then reaches the engine only with the code.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an HTTP request comes from any device in the network: no index and no cast may trust it"
)]

mod remote_code;
mod request;
mod ui_files;
mod websocket;

use crate::engine_thread::{ClientId, EngineEvent};
use crate::host_log::{Area, ChangedLine, host_log, spawn_or_log};
use arc_swap::ArcSwapOption;
use lumeton_engine::remote_key::RemoteKey;
use remote_code::Attempts;
use request::{Request, RequestError};
use std::io::{self, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use ui_files::UiFiles;

/// Fixed, so the desktop shell, the content security policy and a typed address can name it.
pub(crate) const PORT: u16 = 9847;

/// For the request to come in and for an answer to go out, so a silent device does not keep its
/// thread.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Counted separately for this computer and the network, so a device in the network can neither use
/// up the threads and file handles of the host nor lock out the UI of this computer.
const MAX_CONNECTIONS: usize = 8;
/// After a failed accept, e.g. without free file handles, so a lasting failure does not keep a core
/// busy.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);
/// How long waking the accepting thread may take.
const WAKE_TIMEOUT: Duration = Duration::from_secs(1);

/// Between two refused requests in host.log, so a device in the network cannot fill the disk.
const REFUSAL_LOG_REST: Duration = Duration::from_secs(1);
/// Of a refused request, in characters. The page it names may be as long as the whole request.
const LONGEST_REFUSAL: usize = 200;

/// Shared by all connection threads.
struct Shared {
    events: Sender<EngineEvent>,
    ui_files: UiFiles,
    /// While `None`, other devices are turned away. Their open connections end when the key they
    /// came in with is no longer this one.
    remote_key: ArcSwapOption<RemoteKey>,
    code_attempts: Attempts,
    next_client: AtomicU64,
    open_connections: Connections<AtomicUsize>,
    refusals: Refusals,
    /// The page of the UI's development server; `None` in the app.
    dev_origin: Option<String>,
}

impl Shared {
    fn has_token(&self, token: Option<&str>) -> bool {
        let key = self.remote_key.load();
        match (key.as_deref(), token) {
            (Some(key), Some(token)) => key.token().matches(token),
            _ => false,
        }
    }
}

/// The lines about refused requests.
#[derive(Default)]
struct Refusals {
    last: Mutex<Option<Instant>>,
}

impl Refusals {
    fn log(&self, refusal: &str) {
        if let Some(line) = self.line(refusal, Instant::now()) {
            host_log(Area::Server, line);
        }
    }

    /// `None` when the last line is too recent.
    fn line(&self, refusal: &str, now: Instant) -> Option<String> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|last| now.saturating_duration_since(last) < REFUSAL_LOG_REST) {
            return None;
        }
        *last = Some(now);
        Some(refusal.chars().take(LONGEST_REFUSAL).collect())
    }
}

#[derive(Default)]
struct Connections<T> {
    from_this_computer: T,
    from_the_network: T,
}

impl<T> Connections<T> {
    fn of(&self, from_this_computer: bool) -> &T {
        if from_this_computer {
            &self.from_this_computer
        } else {
            &self.from_the_network
        }
    }
}

/// One of the [`MAX_CONNECTIONS`]. Dropping it frees the place.
struct ConnectionSlot {
    shared: Arc<Shared>,
    from_this_computer: bool,
}

impl ConnectionSlot {
    fn take(shared: &Arc<Shared>, from_this_computer: bool) -> Option<Self> {
        let open = shared.open_connections.of(from_this_computer);
        let taken = open.try_update(Ordering::SeqCst, Ordering::SeqCst, |open| {
            (open < MAX_CONNECTIONS).then_some(open + 1)
        });
        taken.is_ok().then(|| Self {
            shared: Arc::clone(shared),
            from_this_computer,
        })
    }
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        let open = self.shared.open_connections.of(self.from_this_computer);
        open.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The listening side of the host, owned by the engine thread.
pub(crate) struct Server {
    port: u16,
    shared: Arc<Shared>,
    /// `None` only during a switch between two listeners.
    accepting: Option<Accepting>,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RemoteAccessError {
    /// The host still listens on this computer.
    #[error("Remote access could not start: {0}")]
    NotStarted(io::Error),
    /// The host listens nowhere: connected clients stay, but no new one gets in.
    #[error(
        "Lumeton no longer takes new connections, not even from this computer; restart it to let the UI in again: {0}"
    )]
    NotListening(io::Error),
}

/// The thread that accepts connections, and how to stop it.
struct Accepting {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Server {
    /// Listens on this computer only. `ui_root` is the folder of the built UI.
    pub(crate) fn start(
        port: u16,
        ui_root: PathBuf,
        dev_origin: Option<String>,
        events: Sender<EngineEvent>,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        // With port 0, as in tests, the system chooses one.
        let port = listener.local_addr()?.port();
        let shared = Arc::new(Shared {
            events,
            ui_files: UiFiles::new(ui_root),
            remote_key: ArcSwapOption::empty(),
            code_attempts: Attempts::default(),
            next_client: AtomicU64::new(0),
            open_connections: Connections::default(),
            refusals: Refusals::default(),
            dev_origin,
        });
        let accepting = Some(accept(listener, Arc::clone(&shared))?);
        Ok(Self {
            port,
            shared,
            accepting,
        })
    }

    #[cfg(test)]
    pub(crate) fn port(&self) -> u16 {
        self.port
    }

    pub(crate) fn remote_key(&self) -> Option<Arc<RemoteKey>> {
        self.shared.remote_key.load_full()
    }

    /// Listens on every network for devices that know `key`, or with `None` on this computer only.
    /// The connections of other devices end, those of this computer stay. If the system refuses the
    /// port, the host keeps listening on this computer.
    pub(crate) fn let_in(&mut self, key: Option<RemoteKey>) -> Result<(), RemoteAccessError> {
        self.shared.remote_key.store(None);
        self.stop_accepting();
        let Some(key) = key else {
            return self
                .listen(Ipv4Addr::LOCALHOST)
                .map_err(RemoteAccessError::NotListening);
        };
        match self.listen(Ipv4Addr::UNSPECIFIED) {
            Ok(()) => {
                self.shared.remote_key.store(Some(Arc::new(key)));
                Ok(())
            }
            Err(refused) => match self.listen(Ipv4Addr::LOCALHOST) {
                Ok(()) => Err(RemoteAccessError::NotStarted(refused)),
                Err(again) => Err(RemoteAccessError::NotListening(again)),
            },
        }
    }

    fn listen(&mut self, reach: Ipv4Addr) -> io::Result<()> {
        let listener = TcpListener::bind((reach, self.port))?;
        self.accepting = Some(accept(listener, Arc::clone(&self.shared))?);
        Ok(())
    }

    /// Closes the listener too, so the port is free for the next.
    fn stop_accepting(&mut self) {
        let Some(accepting) = self.accepting.take() else {
            return;
        };
        accepting.stop.store(true, Ordering::SeqCst);
        // The thread waits for a client, so this connection wakes it.
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        match TcpStream::connect_timeout(&address, WAKE_TIMEOUT) {
            // A panic there has ended the process already.
            Ok(_) => drop(accepting.thread.join()),
            Err(error) => host_log(
                Area::Server,
                format_args!("The host could not stop listening: {error}"),
            ),
        }
    }
}

/// Each connection gets its own thread. Fails when the system gives no thread to accept on.
fn accept(listener: TcpListener, shared: Arc<Shared>) -> io::Result<Accepting> {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let started = thread::Builder::new()
        .name("server accept".into())
        .spawn(move || {
            // A lasting failure would write the same line ten times a second.
            let mut failure = ChangedLine::default();
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    return;
                }
                let stream = match stream {
                    Ok(stream) => {
                        failure.clear();
                        stream
                    }
                    Err(error) => {
                        failure.write(
                            Area::Server,
                            format_args!("The host could not accept a connection: {error}"),
                        );
                        thread::sleep(ACCEPT_RETRY);
                        continue;
                    }
                };
                // An unknown peer counts as one from the network.
                let from_this_computer =
                    stream.peer_addr().is_ok_and(|peer| peer.ip().is_loopback());
                let Some(slot) = ConnectionSlot::take(&shared, from_this_computer) else {
                    turn_away(stream);
                    continue;
                };
                let number = shared.next_client.fetch_add(1, Ordering::SeqCst);
                let cannot = format!("Connection {number} got no thread");
                spawn_or_log(
                    Area::Server,
                    format!("client {number}"),
                    &cannot,
                    move || {
                        connection(stream, number, &slot.shared);
                    },
                );
            }
        });
    Ok(Accepting {
        stop,
        thread: started?,
    })
}

fn connection(stream: TcpStream, number: u64, shared: &Shared) {
    let Ok(peer) = stream.peer_addr() else {
        return;
    };
    // Only the loopback counts as this computer. A browser here that uses the network address
    // counts as another device.
    let client = ClientId {
        number,
        on_this_computer: peer.ip().is_loopback(),
    };
    answer(stream, peer, client, shared);
}

/// A WebSocket for a client of the engine, the exchange of the code, or a file of the UI.
fn answer(mut stream: TcpStream, peer: SocketAddr, client: ClientId, shared: &Shared) {
    let from_this_computer = client.on_this_computer;
    if !from_this_computer && shared.remote_key.load().is_none() {
        return;
    }
    let timeouts = stream
        .set_read_timeout(Some(REQUEST_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(REQUEST_TIMEOUT)));
    if let Err(error) = timeouts {
        host_log(
            Area::Server,
            format_args!("A connection from {peer} could not be set up: {error}"),
        );
        return;
    }
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    let request = match Request::read(&mut stream, deadline) {
        Ok(request) => request,
        // A device that connects and says nothing is no error.
        Err(RequestError::Closed) => return,
        Err(error) => {
            shared
                .refusals
                .log(&format!("A request from {peer} was refused: {error}"));
            respond(&mut stream, "400 Bad Request", &error.to_string());
            return;
        }
    };
    if !request::names_host_by_address(request.host()) {
        // A website could point its name at this computer to reach the engine (DNS rebinding), so
        // only addresses are accepted.
        let refusal = format!(
            "Lumeton answers to the address of this computer, not to the name {}.",
            request.host()
        );
        respond(&mut stream, "403 Forbidden", &refusal);
        return;
    }
    let takes_code = request.path == remote_code::PATH;
    if !request.wants_websocket() && !takes_code {
        ui_files::serve(&mut stream, &request, &shared.ui_files);
        return;
    }
    let dev_origin = shared.dev_origin.as_deref();
    if !request::origin_may_connect(
        request.origin(),
        request.host(),
        from_this_computer,
        dev_origin,
    ) {
        let origin = request.origin().unwrap_or_default();
        shared.refusals.log(&format!(
            "A request was refused, because it came from the page {origin}"
        ));
        respond(
            &mut stream,
            "403 Forbidden",
            "Only the Lumeton UI may connect to the engine.",
        );
        return;
    }
    let token = remote_code::token(&request).map(str::to_string);
    // Asked again while the client is connected, so a new key ends the clients of the old one.
    let may_connect = || from_this_computer || shared.has_token(token.as_deref());
    if takes_code {
        let (may_connect, key) = (may_connect(), shared.remote_key.load_full());
        remote_code::serve(
            &mut stream,
            request,
            may_connect,
            key.as_deref(),
            &shared.code_attempts,
            deadline,
        );
        return;
    }
    if !may_connect() {
        respond(&mut stream, "403 Forbidden", "Lumeton needs the code.");
        return;
    }
    websocket::serve(stream, request, client, &shared.events, may_connect);
}

/// Runs on the accepting thread, so it must not wait: what the socket does not take at once is
/// lost.
fn turn_away(mut stream: TcpStream) {
    if stream.set_nonblocking(true).is_ok() {
        respond(
            &mut stream,
            "503 Service Unavailable",
            "Lumeton has too many connections open right now.",
        );
    }
}

fn respond(stream: &mut TcpStream, status: &str, text: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        text.len()
    );
    // The device may be gone already.
    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(text.as_bytes()));
}

#[cfg(test)]
mod tests {
    use super::remote_code::tests::key;
    use super::*;
    use crate::engine_thread;
    use lumeton_engine::library::{FactoryLibrary, Library, UserLibrary};
    use lumeton_engine::prefs::{ConsoleState, Prefs};
    use lumeton_engine::session::{Session, SessionStart};
    use lumeton_engine::source_store::SourceStore;
    use std::io::Read;
    use std::sync::mpsc;
    use tungstenite::WebSocket;
    use tungstenite::stream::MaybeTlsStream;
    use uuid::Uuid;

    type Client = WebSocket<MaybeTlsStream<TcpStream>>;

    /// An engine thread behind the server on a free port, without frames or audio. The UI folder
    /// holds one page.
    pub(super) struct TestHost {
        pub(super) port: u16,
        pub(super) events: mpsc::Sender<EngineEvent>,
        _folder: tempfile::TempDir,
    }

    impl TestHost {
        pub(super) fn url(&self) -> String {
            format!("ws://127.0.0.1:{}", self.port)
        }
    }

    pub(super) fn host() -> TestHost {
        // These tests never write files; after the folder is gone, a write would fail.
        let folder = tempfile::tempdir().unwrap();
        let ui = folder.path().join("ui");
        std::fs::create_dir_all(&ui).unwrap();
        std::fs::write(ui.join("index.html"), "<title>Lumeton</title>").unwrap();
        let env = SessionStart {
            prefs: Prefs::default(),
            console: ConsoleState::default(),
            remote_key: None,
            prefs_path: folder.path().join("prefs.json"),
            library: Library::new(
                FactoryLibrary::default(),
                UserLibrary::new(folder.path().join("library")),
            ),
            sources: SourceStore::new(folder.path().join("sources")),
            assets: folder.path().join("assets"),
            new_id: Uuid::new_v4,
        };
        let (session, _renderer) = Session::new(env).unwrap();
        let (events, received) = mpsc::channel();
        let server = Server::start(0, ui, None, events.clone()).unwrap();
        let port = server.port();
        let engine_events = events.clone();
        let assets = folder.path().join("assets");
        let dmx_outputs = crate::dmx_output::tests::outputs_without_devices();
        thread::spawn(move || {
            let devices = engine_thread::Devices {
                dmx_outputs,
                art_net: crate::dmx_output::ArtNetSearch::without_devices(),
                midi_inputs: crate::midi_input::MidiInputs::without_devices(),
                link: crate::link::LinkInput::new(Arc::new(|_| {})),
                server,
            };
            engine_thread::run(session, devices, assets, &received, engine_events);
        });
        TestHost {
            port,
            events,
            _folder: folder,
        }
    }

    pub(super) fn connect(url: &str) -> Client {
        let (mut socket, _) = tungstenite::connect(url).unwrap();
        if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
        }
        socket
    }

    pub(super) fn read_type(socket: &mut Client, wanted: &str) -> String {
        let needle = format!("\"type\":\"{wanted}\"");
        loop {
            let text = socket.read().unwrap().to_text().unwrap().to_string();
            if text.contains(&needle) {
                return text;
            }
        }
    }

    /// Returns the whole answer.
    fn ask(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    fn upgrade(origin: &str) -> String {
        format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n{origin}\r\n"
        )
    }

    #[test]
    fn a_flood_of_refused_requests_writes_one_short_line_a_second() {
        let refusals = Refusals::default();
        let start = Instant::now();
        let long = "x".repeat(16_000);
        let lines = |from: u64, to: u64| {
            (from..to)
                .filter_map(|ms| refusals.line(&long, start + Duration::from_millis(ms)))
                .collect::<Vec<_>>()
        };
        let first = lines(0, 1_000);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].len(), LONGEST_REFUSAL);
        assert_eq!(lines(1_000, 2_000).len(), 1);
    }

    #[test]
    fn devices_of_the_network_that_hold_every_place_leave_this_computer_its_own() {
        let folder = tempfile::tempdir().unwrap();
        let (events, _engine) = mpsc::channel();
        let server = Server::start(0, folder.path().to_path_buf(), None, events).unwrap();
        let taken = || ConnectionSlot::take(&server.shared, false);
        let _network: Vec<ConnectionSlot> =
            (0..MAX_CONNECTIONS).map(|_| taken().unwrap()).collect();
        assert!(taken().is_none());
        assert!(ConnectionSlot::take(&server.shared, true).is_some());
    }

    #[test]
    fn past_eight_connections_a_device_is_turned_away_until_one_closes() {
        let host = host();
        let open = || TcpStream::connect((Ipv4Addr::LOCALHOST, host.port)).unwrap();
        let mut held: Vec<TcpStream> = (0..MAX_CONNECTIONS).map(|_| open()).collect();
        // Read before sending, so an unread request cannot cut off the answer.
        let mut ninth = open();
        ninth
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut answer = String::new();
        ninth.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 503 "), "{answer}");

        held.pop();
        // The closed connection frees its place once its thread notices.
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let mut tenth = open();
            tenth
                .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                .unwrap();
            // The request stays unread, so the system may reset the connection.
            let mut answer = String::new();
            let _ = tenth.read_to_string(&mut answer);
            if answer.starts_with("HTTP/1.1 200 ") {
                break;
            }
            assert!(Instant::now() < until, "{answer}");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn the_port_gives_the_ui_to_a_browser_and_the_engine_only_to_the_ui() {
        let host = host();
        let page = ask(host.port, "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        assert!(page.starts_with("HTTP/1.1 200 OK\r\n"), "{page}");
        assert!(page.ends_with("<title>Lumeton</title>"), "{page}");
        for (request, status) in [
            (upgrade(""), "101"),
            (upgrade("Origin: lumeton://desktop\r\n"), "101"),
            (upgrade("Origin: file://\r\n"), "403"),
            (upgrade("Origin: http://127.0.0.1\r\n"), "101"),
            (upgrade("Origin: https://example.com\r\n"), "403"),
            (
                "GET / HTTP/1.1\r\nHost: lumeton.example.com\r\n\r\n".to_string(),
                "403",
            ),
        ] {
            let answer = ask_head(host.port, &request);
            assert!(
                answer.starts_with(&format!("HTTP/1.1 {status} ")),
                "{request}: {answer}"
            );
        }
    }

    /// Only the first line, because an accepted WebSocket stays open.
    fn ask_head(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut head = [0_u8; 64];
        let read = stream.read(&mut head).unwrap();
        String::from_utf8_lossy(&head[..read]).into_owned()
    }

    /// What a device in the network hears. The connection itself comes from this computer.
    fn ask_from_the_network(shared: &Arc<Shared>, request: &str) -> TcpStream {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut device = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        device
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let (stream, peer) = listener.accept().unwrap();
        let client = ClientId {
            number: 7,
            on_this_computer: false,
        };
        let shared = Arc::clone(shared);
        thread::spawn(move || answer(stream, peer, client, &shared));
        device.write_all(request.as_bytes()).unwrap();
        device
    }

    fn head(device: &mut TcpStream) -> String {
        let mut head = [0_u8; 512];
        let read = device.read(&mut head).unwrap();
        String::from_utf8_lossy(&head[..read]).into_owned()
    }

    #[test]
    fn a_device_in_the_network_reaches_the_engine_only_with_the_token_it_got_for_the_code() {
        let folder = tempfile::tempdir().unwrap();
        let (events, engine) = mpsc::channel();
        let mut server = Server::start(0, folder.path().to_path_buf(), None, events).unwrap();
        server.let_in(Some(key("048291", 'a'))).unwrap();
        let shared = Arc::clone(&server.shared);
        let joined = || matches!(engine.try_recv(), Ok(EngineEvent::Joined { .. }));

        let wrong_token = format!("Cookie: lumeton-remote-token={}\r\n", "b".repeat(64));
        let code_as_token = "Cookie: lumeton-remote-token=048291\r\n";
        for headers in [
            "",
            "Origin: http://127.0.0.1\r\n",
            &wrong_token,
            code_as_token,
        ] {
            let answer = head(&mut ask_from_the_network(&shared, &upgrade(headers)));
            assert!(answer.starts_with("HTTP/1.1 403 "), "{headers}: {answer}");
            assert!(!joined(), "{headers}");
        }

        let code = |origin: &str| {
            format!(
                "POST /remote-code HTTP/1.1\r\nHost: 127.0.0.1\r\n{origin}Content-Length: 6\r\n\r\n048291"
            )
        };
        // A website the browser of a device has open.
        let elsewhere = code("Origin: https://example.com\r\n");
        let answer = head(&mut ask_from_the_network(&shared, &elsewhere));
        assert!(answer.starts_with("HTTP/1.1 403 "), "{answer}");
        let answer = head(&mut ask_from_the_network(&shared, &code("")));
        assert!(answer.starts_with("HTTP/1.1 204 "), "{answer}");
        let cookie = answer
            .lines()
            .find_map(|line| line.strip_prefix("Set-Cookie: "))
            .unwrap();
        let (token, attributes) = cookie.split_once(';').unwrap();
        for attribute in ["HttpOnly", "SameSite=Strict", "Path=/"] {
            assert!(attributes.contains(attribute), "{attributes}");
        }

        let with_token = upgrade(&format!("Cookie: theme=dark; {token}\r\n"));
        let mut device = ask_from_the_network(&shared, &with_token);
        let answer = head(&mut device);
        assert!(answer.starts_with("HTTP/1.1 101 "), "{answer}");
        assert!(matches!(
            engine.recv_timeout(Duration::from_secs(5)),
            Ok(EngineEvent::Joined { .. })
        ));

        // The next code ends the connection, and its token is worthless.
        server.let_in(None).unwrap();
        server.let_in(Some(key("048291", 'c'))).unwrap();
        assert!(matches!(
            engine.recv_timeout(Duration::from_secs(5)),
            Ok(EngineEvent::Left { .. })
        ));
        let answer = head(&mut ask_from_the_network(&shared, &with_token));
        assert!(answer.starts_with("HTTP/1.1 403 "), "{answer}");
    }

    #[test]
    fn remote_access_listens_on_every_network_or_stays_on_this_computer_with_the_reason() {
        let (events, _received) = mpsc::channel();
        let folder = tempfile::tempdir().unwrap();
        let mut server = Server::start(0, folder.path().to_path_buf(), None, events).unwrap();
        let port = server.port();
        server.let_in(Some(key("048291", 'a'))).unwrap();
        assert!(server.remote_key().is_some());
        TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        server.let_in(None).unwrap();
        assert_eq!(server.remote_key(), None);

        // Another program has the port. Linux does not give it every network while the server listens on this
        // computer, but there one other address is enough to block it.
        let address = if cfg!(target_os = "linux") {
            Ipv4Addr::new(127, 0, 0, 2)
        } else {
            Ipv4Addr::UNSPECIFIED
        };
        let taken = TcpListener::bind((address, port)).unwrap();
        let error = server.let_in(Some(key("048291", 'a'))).unwrap_err();
        assert!(
            matches!(&error, RemoteAccessError::NotStarted(refused) if refused.kind() == io::ErrorKind::AddrInUse),
            "{error}"
        );
        assert_eq!(server.remote_key(), None);
        TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        drop(taken);
    }
}
