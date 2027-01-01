//! The Lumeton engine: the show model, its files, compiling it for playback, and every frame of
//! light from the tick to the DMX bytes. Its only user is the binary `lumeton` in `src/host`, which
//! owns the threads, the sockets and the devices.
//!
//! Layers, each built only on those before it (tests aside):
//!
//! ```text
//! value, input_source, flatpak, link -> dmx -> node -> model -> midi -> runtime -> compile
//!   -> persistence -> type_proposal -> gdtf_import, ofl_import, qlc_import, lightkey_import
//!   -> source_file, library, remote_key, prefs, source_store -> protocol -> session
//! ```
//!
//! - `value`: the kinds of value a show computes with; `input_source`: where a message comes from;
//!   `link`: a beat of an Ableton Link session; `dmx`: channels, addresses and universes; `node`:
//!   the node types of an effect graph.
//! - `model`: the show as the user edits it; `midi`: MIDI messages and controller profiles.
//! - `runtime`: the show in the form one frame computes with, and the frame itself; `compile` turns
//!   the model into that form.
//! - `persistence`: files and messages as JSON; `flatpak`: whether Lumeton runs in that sandbox.
//! - `gdtf_import`, `ofl_import`, `qlc_import` and `lightkey_import` read a fixture file,
//!   `type_proposal` makes the fixture type from it, and `source_file` is the way to all of them,
//!   for an import and for what a type takes from its file later; `factory_types` is the tool that
//!   makes the fixture types of the factory library; `library`, `prefs` and `source_store`: the
//!   files on this computer; `remote_key`: what lets a device in the network in.
//! - `protocol`: the messages to and from a client; `session` decides what each one does.
//!
//! An edit: a client sends a command, the session applies it to the model, compiles the active
//! program on the active stage and sends the result to the `session::FrameRenderer`. A frame: the
//! renderer runs the tick, which mixes the tracks and packs the DMX bytes; the host hands them to
//! the outputs and the live frame to the clients.

mod compile;
pub mod dmx;
#[cfg(test)]
mod factory_types;
pub mod flatpak;
mod gdtf_import;
mod input_source;
pub mod library;
mod lightkey_import;
pub mod link;
pub mod midi;
mod model;
mod node;
mod ofl_import;
mod persistence;
pub mod prefs;
pub mod protocol;
mod qlc_import;
pub mod remote_key;
mod runtime;
pub mod session;
mod source_file;
pub mod source_store;
mod type_proposal;
mod value;

#[cfg(test)]
mod tests;
