use assert_no_alloc::AllocDisabler;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

mod cpal_and_adapter;
mod e3_automation_mod_phys_gate;
mod e4_midi_input;
mod e5_midi_record_and_audio_clip;
mod e6_audio_capture_and_midi_hotplug;
mod e7_bridge_modular_parity;
mod m1_freeze_bypass_realtime;
mod m4_audio_rt_budget;
mod m6_wave3_audio_rt;
mod m7_audio_telemetry_fft;
mod m8_hardware_prefs;
mod m9_hotplug;
mod m9_rt_soak_and_alloc;
mod realtime_bridge_and_null_clock;
mod w2_analog_filterbank_rt;
mod w2_broadcast_loudness_rt;
mod w2_control_room_rt;
mod w2_control_surface_rt;
mod w2_disk_stream_rt;
mod w2_drum_trigger_rt;
mod w2_film_scoring_rt;
mod w2_guitar_tab_rt;
mod w2_instrument_builder_rt;
mod w2_microtonal_tuning_rt;
mod w2_session_launch_rt;
mod w2_sound_library_rt;
mod w2_spatial_studio_rt;
mod w2_tonewheel_organ_rt;
