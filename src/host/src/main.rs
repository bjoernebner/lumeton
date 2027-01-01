//! The process `lumeton`: the shell around the engine crate. It owns the threads, the port and
//! every device; the engine decides and computes. The desktop shell starts it and keeps its stdin
//! open; when stdin closes, the process ends.
//!
//! ```text
//! client (the desktop app, or a browser on the network)
//!    |  JSON over WebSocket, port 9847 (127.0.0.1 only; every network with remote access)
//!    v
//! server (server/)        one port for the UI files and the WebSocket, a thread per connection
//!    |  EngineEvent (channel)                 ^  an Outbox per client
//!    v                                        |
//! engine thread           owns the Session alone: show, undo, transport, live state, library, prefs
//!    |  RendererUpdate (channel), live values (atomics)
//!    v                                        ^  newest live frame (triple buffer), wake-up
//! frame thread            the FrameRenderer on fixed deadlines (44 Hz by default), light only,
//!    |                    real-time priority
//!    |  newest frame (triple buffer), wake-up
//!    v
//! DMX output (dmx_output/) a thread per output with a universe, which owns its port alone, at
//!                          real-time priority; one search thread lists the USB devices every
//!                          second, another polls Art-Net nodes while they are wanted
//! audio (audio/)          a short thread decodes; the output thread of cpal follows the transport
//! fixture files           a short thread reads each one of another program for the session
//! MIDI (midi_input/)      a search thread lists the ports every second; a thread per open input
//!                         hands messages and clock beats to the engine thread as EngineEvents
//! Link (link.rs)          a thread while the tempo comes from it hands the beats over the same way
//! ```
//!
//! Only the engine thread touches the session; every other thread reaches it by an `EngineEvent`.

use lumeton_engine::library::{FactoryLibrary, Library, UserLibrary};
use lumeton_engine::prefs::{self, PrefsError, PrefsFile};
use lumeton_engine::session::{FrameRenderer, Session, SessionStart};
use lumeton_engine::source_store::SourceStore;
use std::env;
use std::io::{self, Read, Write};
use std::panic;
use std::path::PathBuf;
use std::process::{self, ExitCode};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

mod audio;
mod caught_panic;
mod dmx_output;
mod engine_thread;
mod frame_thread;
mod host_log;
mod link;
mod midi_input;
mod outbox;
mod real_time_priority;
mod server;

use engine_thread::EngineEvent;
use host_log::{Area, host_log};
use real_time_priority::RealTimePriority;

/// Tells the desktop shell that the prefs file cannot be read, so it offers to reset the settings.
/// The reason is the last line on stderr.
const PREFS_UNREADABLE: u8 = 3;

/// The time to close the devices at the end. The desktop shell kills the host after 2 s.
const STOP_TIME: Duration = Duration::from_millis(1500);

fn main() -> ExitCode {
    end_process_on_panic();
    // This process has admin rights, so it starts nothing else.
    #[cfg(windows)]
    if env::args_os()
        .skip(1)
        .eq([dmx_output::ASSIGN_WINUSB_ARGUMENT])
    {
        process::exit(dmx_output::assign_winusb().cast_signed());
    }
    let options = match Options::parse() {
        Ok(options) => options,
        Err(message) => {
            host_log(Area::Start, &message);
            return ExitCode::from(2);
        }
    };

    let (session, renderer, not_opened) = match start_session(&options) {
        Ok(started) => started,
        Err(StartFailure::Prefs(error)) => {
            host_log(Area::Start, &error);
            return ExitCode::from(PREFS_UNREADABLE);
        }
        Err(StartFailure::Other(message)) => {
            host_log(Area::Start, &message);
            return ExitCode::from(1);
        }
    };

    let (events, received) = mpsc::channel();
    if let Some(reason) = not_opened {
        host_log(Area::Start, &reason);
        // The engine thread does not run yet, so this is the first event it takes.
        let _ = events.send(EngineEvent::ShowNotOpened(reason));
    }
    let server = match server::Server::start(
        server::PORT,
        options.ui.clone(),
        options.dev_origin.clone(),
        events.clone(),
    ) {
        Ok(server) => server,
        Err(error) => {
            host_log(
                Area::Start,
                format_args!(
                    "The host could not listen on port {} of this computer: {error}",
                    server::PORT
                ),
            );
            return ExitCode::from(1);
        }
    };
    tell_shell(StartStep::Listening);
    let engine_events = events.clone();
    let assets = options.assets;
    let dmx_events = events.clone();
    let priority_events = events.clone();
    let real_time_priority = RealTimePriority::of_system(move || {
        // Fails only when the engine thread has stopped.
        let _ = priority_events.send(EngineEvent::WithoutRealTimePriority);
    });
    let (dmx_frames, dmx_outputs, art_net) =
        dmx_output::start(Arc::clone(&real_time_priority), move |event| {
            // Fails only when the engine thread has stopped.
            let _ = dmx_events.send(EngineEvent::DmxOutput(event));
        });
    let midi_events = events.clone();
    let midi_messages = events.clone();
    let midi_clock_beats = events.clone();
    let midi_inputs = midi_input::start(
        move |ports| {
            // Fails only when the engine thread has stopped.
            let _ = midi_events.send(EngineEvent::MidiPorts(ports));
        },
        Arc::new(move |input, message| {
            // Fails only when the engine thread has stopped.
            let _ = midi_messages.send(EngineEvent::MidiReceived { input, message });
        }),
        Arc::new(move |input, beat| {
            // Fails only when the engine thread has stopped.
            let _ = midi_clock_beats.send(EngineEvent::MidiClockBeat { input, beat });
        }),
    );
    let link_beats = events.clone();
    let link = link::LinkInput::new(Arc::new(move |beat| {
        // Fails only when the engine thread has stopped.
        let _ = link_beats.send(EngineEvent::LinkBeat(beat));
    }));
    let engine = thread::Builder::new().name("engine".into()).spawn(move || {
        let devices = engine_thread::Devices {
            dmx_outputs,
            art_net,
            midi_inputs,
            link,
            server,
        };
        engine_thread::run(session, devices, assets, &received, engine_events);
    });
    let frame_events = events.clone();
    let engine_behind = Arc::new(AtomicBool::new(false));
    let announced_behind = Arc::clone(&engine_behind);
    let frame_announcer = thread::Builder::new()
        .name("frame announcer".into())
        .spawn(move || frame_thread::announce_frames(&announced_behind, &frame_events));
    let (engine, frame_announcer) = match (engine, frame_announcer) {
        (Ok(engine), Ok(frame_announcer)) => (engine, frame_announcer.thread().clone()),
        (Err(error), _) | (_, Err(error)) => {
            host_log(
                Area::Start,
                format_args!("The host got no thread to run on: {error}"),
            );
            return ExitCode::from(1);
        }
    };
    let failure_events = events.clone();
    let frames = thread::Builder::new().name("frame".into()).spawn(move || {
        frame_thread::run_frames(
            renderer,
            &frame_announcer,
            dmx_frames,
            &real_time_priority,
            &engine_behind,
            &failure_events,
        );
    });
    if let Err(error) = frames {
        host_log(
            Area::Start,
            format_args!("The host got no thread to run on: {error}"),
        );
        return ExitCode::from(1);
    }
    wait_for_stdin_to_close();
    // Wait for the DMX outputs to close, so the fixtures get no signal instead of the last frame. A
    // device that hangs must not keep the process alive, so the wait has a limit.
    if events.send(EngineEvent::Stop).is_ok() {
        let given_up = Instant::now() + STOP_TIME;
        while !engine.is_finished() {
            if Instant::now() >= given_up {
                host_log(
                    Area::Start,
                    "Lumeton ends without waiting longer for its devices to close.",
                );
                return ExitCode::SUCCESS;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    ExitCode::SUCCESS
}

/// Ends the whole host after a panic on any thread. Otherwise only that thread would die, and light
/// or commands would stop while the process runs on. The desktop shell notices the exit and tells
/// the user. Only a panic while computing a light frame or reading an audio file is caught.
fn end_process_on_panic() {
    let report = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        report(info);
        if caught_panic::catches_panics_here() {
            caught_panic::note_caught_panic(info);
        } else {
            process::abort();
        }
    }));
}

/// If the show cannot be opened, a new one starts, and the third value says why.
fn start_session(
    options: &Options,
) -> Result<(Session, FrameRenderer, Option<String>), StartFailure> {
    let env = session_start(options).map_err(StartFailure::Prefs)?;
    let mut not_opened = None;
    if let Some(path) = options.open_path.as_deref() {
        tell_shell(StartStep::OpeningShow);
        match Session::open(path, env.clone()) {
            Ok((session, renderer)) => return Ok((session, renderer, None)),
            Err(error) => {
                not_opened = Some(format!("Lumeton started with a new show. {error}"));
            }
        }
    }
    let (session, renderer) =
        Session::new(env).map_err(|error| StartFailure::Other(error.to_string()))?;
    Ok((session, renderer, not_opened))
}

enum StartFailure {
    Prefs(PrefsError),
    Other(String),
}

/// What the window shows until the editor is up.
#[derive(Debug, Clone, Copy)]
enum StartStep {
    LoadingFixtures,
    OpeningShow,
    /// Clients can connect.
    Listening,
}

/// One word per line on stdout, which `START_STEPS` in the desktop shell reads. The shell may read it
/// late, so the time for host.log is taken here.
fn tell_shell(step: StartStep) {
    let word = match step {
        StartStep::LoadingFixtures => "loadingFixtures",
        StartStep::OpeningShow => "openingShow",
        StartStep::Listening => "listening",
    };
    host_log(Area::Start, word);
    // Without stdout the shell is gone.
    let _ = writeln!(io::stdout(), "{word}");
}

/// The desktop shell keeps stdin open. When it goes away, even if it was killed, the host ends too.
fn wait_for_stdin_to_close() {
    let mut buffer = [0_u8; 256];
    let mut stdin = io::stdin().lock();
    while matches!(stdin.read(&mut buffer), Ok(read) if read > 0) {}
}

fn session_start(options: &Options) -> Result<SessionStart, PrefsError> {
    let prefs_path = options.config.join("prefs.json");
    let PrefsFile {
        prefs,
        console,
        remote_key,
    } = prefs::read_file(&prefs_path)?.unwrap_or_default();
    tell_shell(StartStep::LoadingFixtures);
    let library = Library::new(
        FactoryLibrary::open(&options.assets.join("library")),
        UserLibrary::new(options.user_library.clone()),
    );
    Ok(SessionStart {
        prefs,
        console,
        remote_key,
        prefs_path,
        library,
        sources: SourceStore::new(options.sources.clone()),
        assets: options.assets.clone(),
        new_id: Uuid::new_v4,
    })
}

fn usage() -> String {
    format!(
        "Usage: lumeton --assets DIR --ui DIR --config DIR --user-library DIR --sources DIR [--open PATH] [--dev-origin URL]
  --assets        the assets that ship with the app (factory library, demo audio); only read
  --ui            the built UI a browser on another device gets; only read
  --config        the folder for prefs.json
  --user-library  the user's own library, a folder they can see; made at start
  --sources       the store of the files fixture types were imported from; made on first import
  --dev-origin    the page of the UI's development server, e.g. http://127.0.0.1:5173, which may
                  then reach the engine from this computer; never set by the app
Serves the UI and its WebSocket on port {port}, on every network while remote access is on,
else on this computer only, and runs until stdin closes.",
        port = server::PORT
    )
}

/// The desktop shell passes every folder, so the host reads no environment variables and never
/// searches for files.
struct Options {
    assets: PathBuf,
    ui: PathBuf,
    config: PathBuf,
    user_library: PathBuf,
    sources: PathBuf,
    open_path: Option<PathBuf>,
    /// The address of the UI's development server.
    dev_origin: Option<String>,
}

impl Options {
    fn parse() -> Result<Self, String> {
        let mut assets = None;
        let mut ui = None;
        let mut config = None;
        let mut user_library = None;
        let mut sources = None;
        let mut open_path = None;
        let mut dev_origin = None;
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--assets" => assets = Some(folder_argument(&mut args, "--assets")?),
                "--ui" => ui = Some(folder_argument(&mut args, "--ui")?),
                "--config" => config = Some(folder_argument(&mut args, "--config")?),
                "--user-library" => {
                    user_library = Some(folder_argument(&mut args, "--user-library")?);
                }
                "--sources" => sources = Some(folder_argument(&mut args, "--sources")?),
                "--open" => {
                    let path = args
                        .next()
                        .map(PathBuf::from)
                        .ok_or_else(|| "Missing path after --open.".to_string())?;
                    // A relative path would depend on where the host was started.
                    if !path.is_absolute() {
                        return Err(format!(
                            "Path after --open is not absolute: {}",
                            path.display()
                        ));
                    }
                    open_path = Some(path);
                }
                "--dev-origin" => {
                    let origin = args
                        .next()
                        .ok_or_else(|| "Missing page after --dev-origin.".to_string())?;
                    dev_origin = Some(origin);
                }
                "--help" | "-h" => return Err(usage()),
                other => return Err(format!("Unknown argument: {other}")),
            }
        }
        let assets = assets.ok_or_else(|| format!("Missing --assets.\n{}", usage()))?;
        if !assets.is_dir() {
            return Err(format!(
                "Assets folder {} does not exist.",
                assets.display()
            ));
        }
        let ui = ui.ok_or_else(|| format!("Missing --ui.\n{}", usage()))?;
        if !ui.is_dir() {
            return Err(format!("UI folder {} does not exist.", ui.display()));
        }
        Ok(Self {
            assets,
            ui,
            config: config.ok_or_else(|| format!("Missing --config.\n{}", usage()))?,
            user_library: user_library
                .ok_or_else(|| format!("Missing --user-library.\n{}", usage()))?,
            sources: sources.ok_or_else(|| format!("Missing --sources.\n{}", usage()))?,
            open_path,
            dev_origin,
        })
    }
}

fn folder_argument(args: &mut impl Iterator<Item = String>, name: &str) -> Result<PathBuf, String> {
    args.next()
        .map(PathBuf::from)
        .ok_or_else(|| format!("Missing folder after {name}."))
}
