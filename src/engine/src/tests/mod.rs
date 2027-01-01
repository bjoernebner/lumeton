//! The behavior and snapshot tests. They live inside the crate, so the engine can keep its modules
//! private and the compiler reports unused code.

pub(crate) mod common;
mod counting_allocator;

mod blind_mix;
mod checks_on_a_dark_stage;
mod clip_mode;
mod color_and_temperature_controls;
mod color_kinds;
mod daw;
mod dmx_patch;
mod effect_files;
mod effect_preview;
mod factory_types;
mod fixture_check;
mod fixture_dimmers;
mod fixture_files;
mod frame_thread;
mod fx_chain;
mod gdtf_import;
mod generic_capabilities;
mod group_tracks;
mod head_aim;
mod markers;
mod midi_controller;
mod mixer_knobs;
mod moving_heads;
mod ofl_import;
mod old_files;
mod parts_on_stage;
mod patch_edits;
mod perform_launch;
mod program_control;
mod reference_show_light;
mod source_store;
mod stage_choice;
mod stage_fixture_types;
mod stage_preview;
mod track_light;
mod wire_protocol;
mod wire_snapshots;
mod zone_light;
