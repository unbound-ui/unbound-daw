pub mod amp_sim;
pub mod analog_tape_dsp;
pub mod audio_clip;
pub mod audio_slicing;
pub mod audio_to_harmony;
pub mod audio_to_midi;
pub mod automation;
pub mod cab_convolver;
pub mod comping_render;
pub mod console_strip_dsp;
pub mod control_room_matrix;
pub mod delivery_export;
pub mod demo;
pub mod demo_songs;
pub mod foley_impact_dsp;
pub mod freeze;
pub mod fx_delay_mod;
pub mod fx_mastering_dynamics;
pub mod fx_pitch_correct;
pub mod fx_reverb_suite;
pub mod groove_pool;
pub mod group_bus_mix;
pub mod headphone_crossfeed;
pub mod kernel;
pub mod loop_seam_dsp;
pub mod mastering_chain;
pub mod midi_fx;
pub mod mod_matrix_rt;
pub mod multisample_voice_dsp;
pub mod nodes;
pub mod numeric_stability;
pub mod offline;
pub mod pdc_graph;
pub mod pedalboard;
pub mod perf_bench;
pub mod phase_vocoder;
pub mod plan;
pub mod registry;
pub mod sampler_matrix;
pub mod sidechain_bus;
pub mod simd_kernels;
pub mod smoother;
pub mod streaming_stem_export;
pub mod stretch;
pub mod sync_audition_dsp;
pub mod telemetry;
pub mod tempo;
pub mod time_stretch;
pub mod vca_mix;
pub mod wav_import;
pub mod waveform;

use thiserror::Error;
use unbound_daw_core::id::PatchNodeId;
use unbound_daw_core::model::ModelError;
use unbound_daw_core::patch::{PatchError, ValueError};
use unbound_daw_core::tempo_map::TempoMapError;
use unbound_daw_core::timebase::TimebaseError;

pub use audio_clip::{
    AudioAssetStore, AudioClipLoadError, CompiledAudioClip, DecodedAudioAsset,
    MAX_AUDIO_CLIP_DURATION_SECS, MAX_AUDIO_CLIP_WAV_BYTES, decode_audio_asset_wav,
    decode_audio_asset_wav_bytes, evaluate_fade_gain, resample_stereo_sinc,
};
pub use automation::{
    AdsrModStage, CompiledAutomationLane, CompiledAutomationLanePatch, CompiledAutomationMatrix,
    CompiledAutomationSegment, CompiledModSource, CompiledModulatedTarget, CompiledModulationRoute,
    CompiledModulator, CompiledParamTarget, compile_automation_lane_patch,
    compile_automation_lane_patch_with_tempo, evaluate_segment_curve,
};
pub use demo::{DEMO_BARS, DEMO_TOTAL_TICKS, build_demo_project};
pub use freeze::{
    BounceRenderConfig, BounceRenderOutput, DEFAULT_FREEZE_RENDER_SEED,
    FREEZE_DEFAULT_SAMPLE_RATE_HZ, FREEZE_RENDER_BLOCK_FRAMES, FREEZE_STEREO_CHANNELS,
    FreezeRenderConfig, FreezeRenderError, FreezeRenderOutput, MAX_NORMALIZE_PEAK_DBFS,
    MAX_TAIL_SECONDS, MIN_NORMALIZE_PEAK_DBFS, NORMALIZE_PEAK_FLOOR_LINEAR, SILENCE_PEAK_THRESHOLD,
    SILENCE_WINDOW_FRAMES, TAIL_FADEOUT_FRAMES, TrackFreezeRenderer, compute_wav_sha256_hex,
    default_freeze_acoustic_policy, default_freeze_sample_rate, encode_stereo_f32_wav_bytes,
    render_bounce_in_place, render_track_freeze,
};
pub use group_bus_mix::{
    CompiledGroupBusNode, CompiledGroupBusPlan, CompiledGroupBusTrack,
    DEFAULT_GROUP_BUS_SMOOTHING_TAU_MS, DEFAULT_MAX_PDC_LATENCY_SAMPLES, GroupBusMixAdapter,
    GroupBusMixConfig, GroupBusMixEngine, GroupBusMixError, GroupBusNodeSpec,
    GroupBusOfflineRenderOutput, GroupBusStemTelemetry, GroupBusTrackSpec, MAX_GROUP_BUS_GAIN_DB,
    MIN_GROUP_BUS_GAIN_DB,
};
pub use kernel::{BlockOutput, KernelEvent, LoopRegion, RenderKernel, SEEK_HARD_FADE_FRAMES};
pub use mastering_chain::{
    DynamicEq, DynamicEqBandConfig, DynamicEqBandKind, DynamicEqConfig,
    HIGH_DYNAMIC_ACOUSTIC_CEILING_DBTP, LIMITER_LOOKAHEAD_FRAMES, MACRO_SLOT_COUNT,
    MAX_DYNAMIC_EQ_BANDS, MAX_MAPPINGS_PER_MACRO, MacroCurveKind, MacroEvaluatedParam,
    MacroMapping, MacroRouter, MacroSlot, MacroSlotSpec, MasteringChain, MasteringChainConfig,
    MasteringChainError, MasteringChainPreset, MasteringChainTelemetry, MasteringLimiter,
    MasteringLimiterConfig, MasteringOfflineRenderOutput, MasteringParamId, MasteringPresetKind,
    STREAMING_BALANCED_CEILING_DBTP, SidechainCompressor, SidechainCompressorConfig,
    SidechainSource, WARM_TAPE_CEILING_DBTP, all_mastering_presets, build_mastering_preset,
    default_mastering_acoustic_policy, render_mastering_offline,
};
pub use nodes::{
    BYPASS_CROSSFADE_FRAMES, Compressor, CompressorParams, DrumKit, DrumKitParams, LEAD_MAX_VOICES,
    NodeProcessor, NoteSource, PAD_MAX_VOICES, PLUCK_MAX_VOICES, POLY_MAX_VOICES, ParametricEq,
    ParametricEqParams, Reverb, ReverbParams, SoftLimiter, SoftLimiterParams, StereoChorus,
    StereoChorusParams, StereoDelay, StereoDelayParams, StereoImager, StereoImagerParams,
    SvfFilter, SvfMode, SvfParams, SynthBass, SynthBassParams, SynthLead, SynthLeadParams,
    SynthPad, SynthPadParams, SynthPluck, SynthPluckParams, SynthPoly, SynthPolyParams, SynthWind,
    SynthWindParams, WIND_MAX_VOICES, Waveform,
};
pub use offline::{
    OfflineRenderConfig, OfflineRenderer, RenderedDetailedStereoBuffer, RenderedStereoBuffer,
    WavFormat, read_wav_stereo,
};
pub use phase_vocoder::{PhaseVocoderConfig, PhaseVocoderStretcher, stretch_stereo_phase_vocoder};
pub use plan::{
    ChannelBlockMeter, CompiledBus, CompiledFrozenBuffer, CompiledFxChain, CompiledNode,
    CompiledRenderPlan, CompiledSend, CompiledSpatialReverbState, CompiledTrack, M6DspTelemetry,
    MAX_M6_TELEMETRY_SLOTS, MODULAR_PORT_PEAK_LEN, MODULAR_SCOPE_PREVIEW_LEN, MasterDcBlocker,
    MidiEventKind, ModularDspTelemetry, ScheduledMidiEvent, SessionSlotTelemetry,
    SpatialReverbDspTelemetry, SpatialReverbEngineMode, SpatialReverbRtParams, TrackLoadMetric,
    equal_power_pan_gains,
};
pub use registry::{
    DspNodeDescriptor, DspNodeRegistry, DspParamMeta, NODE_KIND_DRUM_DESIGNER, NODE_KIND_DRUM_KIT,
    NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO, NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO,
    NODE_KIND_FX_ANALOG_SATURATOR, NODE_KIND_FX_BROADCAST_LOUDNESS_QC,
    NODE_KIND_FX_CHANNEL_VOCODER_STUDIO, NODE_KIND_FX_CHORUS_ENSEMBLE, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_CONTROL_ROOM_MONITOR, NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER,
    NODE_KIND_FX_DJ_STEM_STUDIO, NODE_KIND_FX_DRUM_TRIGGER_STUDIO,
    NODE_KIND_FX_EXPRESSION_MAP_STUDIO, NODE_KIND_FX_FILM_SCORING_CUE,
    NODE_KIND_FX_GUITAR_TAB_STUDIO, NODE_KIND_FX_LOFI_BITCRUSHER, NODE_KIND_FX_MID_SIDE_EQ,
    NODE_KIND_FX_MULTI_PHASER, NODE_KIND_FX_MULTIBAND_COMP,
    NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO, NODE_KIND_FX_MULTITAP_BBD_MOD,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_PITCH_CORRECT, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_REVERB_SUITE, NODE_KIND_FX_SESSION_LAUNCH_STUDIO, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_SPATIAL_STUDIO, NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_FLANGER, NODE_KIND_FX_STEREO_IMAGER,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_FX_SYNC_AUDITION, NODE_KIND_FX_TAPE_CONSOLE_STUDIO,
    NODE_KIND_FX_TAPE_DELAY, NODE_KIND_FX_TRANSIENT_SHAPER,
    NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO, NODE_KIND_INST_MULTISAMPLE_BUILDER, NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO, NODE_KIND_SYNTH_BASS,
    NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO, NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO, NODE_KIND_SYNTH_FM4,
    NODE_KIND_SYNTH_GRANULAR, NODE_KIND_SYNTH_GRANULAR_MORPH, NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PHYS_MODEL,
    NODE_KIND_SYNTH_PHYS_MODEL_STUDIO, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY,
    NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO, NODE_KIND_SYNTH_WAVETABLE, NODE_KIND_SYNTH_WIND,
    NodeCategory, PORT_AUDIO_IN, PORT_AUDIO_OUT, PORT_MIDI_IN, ParamCurve, ParamUnit,
};
pub use sampler_matrix::{
    ChokeGroupId, CompiledLoopRange, CompiledRoundRobinGroup, CompiledSamplerMatrix,
    CompiledSamplerSlot, CompiledZone, KeyVelocityZone, MAX_CHOKE_FADE_MS, MAX_FILTER_CUTOFF_HZ,
    MAX_FILTER_Q, MAX_PITCH_SEMITONES, MAX_SAMPLER_GAIN_DB, MAX_WHITEBOX_DURATION_MS,
    MIN_CHOKE_FADE_MS, MIN_FILTER_CUTOFF_HZ, MIN_FILTER_Q, MIN_PITCH_SEMITONES,
    MIN_SAMPLER_GAIN_DB, MIN_WHITEBOX_DURATION_MS, RoundRobinGroup, RoundRobinMode,
    SAMPLER_MATRIX_MAX_SEND_BUSES, SAMPLER_MATRIX_MAX_VOICES, SamplerAdsrConfig,
    SamplerFilterConfig, SamplerFilterMode, SamplerLoopRange, SamplerMatrixEngine,
    SamplerMatrixError, SamplerMatrixOfflineOutput, SamplerMatrixPatch, SamplerNoteEvent,
    SamplerNoteEventKind, SamplerPitchTune, SamplerSendGain, SamplerSlot, SamplerSlotSource,
    WhiteboxDrumKind, render_whitebox_percussion,
};
pub use smoother::{DENORMAL_FLUSH_THRESHOLD, ParamSmoother, flush_denormal, param_key_hash};
pub use stretch::{
    CrossfadeConfig, DEFAULT_LOG_STEEPNESS, ElasticStretchConfig, ElasticStretchEngine,
    FadeCurveKind, FadeShapeConfig, MAX_LOG_STEEPNESS, MIN_LOG_STEEPNESS, StretchError,
    TransientDetectorConfig, TransientMarker, WarpMap, WarpMarker, apply_fade_envelope_in_place,
    detect_transients, evaluate_clip_envelope, evaluate_crossfade_gains, evaluate_curve_gain,
    render_crossfade_block, render_elastic_offline, splice_clips_with_crossfade,
};
pub use telemetry::{
    AcousticDelta, AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict,
    AcousticPolicyError, AcousticReport, BandAssertion, BandAssertions, BandEnergies,
    BandEnergyDeltas, DetailedAcousticReport, EnvelopeProfile, ExportAcousticSummary,
    ExtendedAcousticFeatures, GateFinding, GateFindingSeverity, GateVerdictStatus,
    KWeightingFilter, PitchEstimate, SILENCE_DBFS, STEM_CPU_BASE_WEIGHT, STEM_CPU_SAVING_RATIO_MAX,
    STEM_FREEZE_RECOMMEND_MIN_NODES, STEM_FREEZE_RECOMMEND_MIN_SAVING_RATIO, SixBandCrossover,
    SpectralBandProfile, StemTelemetryReport, ThreeBandCrossover, analyze_interleaved_stereo,
    analyze_interleaved_stereo_detailed, analyze_project_stems, analyze_stereo_slices,
    analyze_stereo_slices_detailed, analyze_track_stem, compute_acoustic_delta,
    count_active_dsp_nodes, estimate_track_cpu_saving_ratio, linear_to_dbfs, node_kind_cpu_weight,
    recommend_track_freeze, render_and_analyze_project_stems, sort_stem_freeze_recommendations,
};
pub use tempo::TempoIntegrator;
pub use time_stretch::{
    WsolaConfig, WsolaStretcher, clamp_stretch_ratio, resolve_clip_stretch_ratio,
    stretch_stereo_with_mode, stretch_stereo_wsola, wsola_window_len,
};
pub use wav_import::{
    DEFAULT_ANALYSIS_SAMPLE_RATE_HZ, DEFAULT_MAX_REFERENCE_WAV_DURATION_SECS,
    HARD_MAX_REFERENCE_WAV_BYTES, HARD_MAX_REFERENCE_WAV_DURATION_SECS, ImportedReferenceAudio,
    MAX_REFERENCE_WAV_BYTES, MAX_REFERENCE_WAV_CHANNELS, MAX_REFERENCE_WAV_SAMPLE_RATE_HZ,
    MIN_REFERENCE_WAV_DURATION_SECS, MIN_REFERENCE_WAV_SAMPLE_RATE_HZ, ReferenceWavImportConfig,
    WavImportError, import_reference_wav, resample_mono_sinc,
};
pub use waveform::{build_waveform_peaks, query_waveform_envelope};

pub const BLOCK_FRAMES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderSeed(u64);

impl RenderSeed {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub const fn from_seed(seed: RenderSeed) -> Self {
        Self {
            state: seed.0 ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub const fn derive(seed: RenderSeed, salt: u64) -> Self {
        Self {
            state: seed.0 ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f64_unit(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    pub fn next_f64_bipolar(&mut self) -> f64 {
        self.next_f64_unit() * 2.0 - 1.0
    }
}

#[derive(Debug, Error)]
pub enum DspError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Patch(#[from] PatchError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    TempoMap(#[from] TempoMapError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error("unsupported node kind '{0}'")]
    UnsupportedNodeKind(String),
    #[error("invalid parameter '{param}' on node {}", node_id.get())]
    InvalidParamValue { node_id: PatchNodeId, param: String },
    #[error("invalid loop range: start {start} must be strictly less than end {end}")]
    InvalidLoopRange { start: u64, end: u64 },
    #[error("invalid render range: start {start} must be strictly less than end {end}")]
    InvalidRenderRange { start: u64, end: u64 },
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("wav error: {0}")]
    Wav(String),
}
pub mod microtonal_synth_dsp;

pub mod adaptive_music_rt_dsp;
pub mod binaural_hrtf_dsp;
pub mod film_cue_audio_dsp;
pub mod partitioned_ir_reverb_dsp;

pub mod ambisonics_hoa_dsp;
pub mod expression_map_rt_dsp;
pub mod guitar_strum_articulation_dsp;

pub mod dj_stem_remix_dsp;
pub mod drum_trigger_engine_dsp;
pub mod ebu_r128_meter_dsp;
pub mod modal_resonator_dsp;
pub mod session_launch_engine_dsp;
pub mod surface_takeover_dsp;
pub mod tape_console_dsp;
pub mod truepeak_limiter_dsp;
pub mod vocal_harmony_engine_dsp;

pub mod ab_mix_compare_dsp;
pub mod acoustic_drum_kit_dsp;
pub mod analog_filterbank_dsp;
pub mod channel_vocoder_talkbox_dsp;
pub mod disk_stream_engine_dsp;
pub mod elastic_quantize;
pub mod electric_piano_dsp;
pub mod fm_additive_synth_dsp;
pub mod granular_morph_dsp;
pub mod hybrid_spatial_reverb_dsp;
pub mod modular_cv_modules_dsp;
pub mod modular_rack_engine_dsp;
pub mod multiband_adaa_saturator_dsp;
pub mod multitap_bbd_mod_dsp;
pub mod peak_builder_dsp;
pub mod polyrhythm_midi_gen_dsp;
pub mod polyrhythm_studio_adapter;
pub mod recording_dsp;
pub mod spectral_dynamics_dsp;
pub mod stream_prefetch_dsp;
pub mod tonewheel_rotary_dsp;
pub mod vocal_formant_psola_dsp;
pub mod waveguide_string_dsp;

pub mod adr_cue_beep_rt_dsp;
pub mod audio_restoration_dsp;
pub mod auto_ducking_dsp;
pub mod broadcast_voice_dsp;
pub mod demo_project_bootstrap;
pub mod deterministic_replay_cert;
pub mod drum_slicer_dsp;
pub mod drum_synth_kit_dsp;
pub mod forensic_enf_enhance_rt_dsp;
pub mod hydro_passive_sonar_rt_dsp;
pub mod ice_bubble_cryoseism_rt_dsp;
pub mod mastering_compliance_dsp;
pub mod mastering_match_dsp;
pub mod orchestral_stage_dsp;
pub mod realtime_load_shedder;
pub mod spectral_inpaint_dsp;
pub mod studio_chain_router_dsp;
pub mod vocal_align_dsp;
pub mod vocal_clean_dsp;
pub mod whitebox_extension_sdk;
