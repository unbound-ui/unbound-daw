use assert_no_alloc::AllocDisabler;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

mod dsp_kernel;
mod e3_automation_mod;
mod e3_phys_telemetry;
mod e4_wav_import;
mod e5_audio_clip_waveform;
mod e6_dsp_modular_parity;
mod e6_tempo_map;
mod e6_wsola;
mod e7_phase_vocoder;
mod e8_w1_dsp_freeze_bounce;
mod e8_w1_dsp_stem_telemetry;
mod m1_freeze_bypass;
mod m2_consolidate_wiring;
mod m2_dsp_group_bus_mix;
mod m2_dsp_stretch;
mod m3_dsp_mastering_chain;
mod m3_dsp_sampler_matrix;
mod m4_dsp_delivery_export;
mod m4_dsp_perf_bench;
mod m6_dsp_groove_pool;
mod m7_drum_designer;
mod m7_factory_fx_chains_acoustic;
mod m7_fm_synth;
mod m7_granular;
mod m7_wavetable;
mod mixer_bus_routing;
mod offline_wav_gate;
mod registry_and_telemetry;
mod whitebox_instruments_and_fx;
