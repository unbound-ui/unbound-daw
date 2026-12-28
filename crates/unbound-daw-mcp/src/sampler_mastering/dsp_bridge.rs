use std::collections::BTreeSet;
use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::sampler_mastering::{
    MACRO_SLOT_COUNT, MacroBankSpec, MacroCurve, MasteringChainSpec, MasteringPresetKind,
    ProjectSamplerMasteringState, SamplerFilterKind, SamplerMatrixSpec,
};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::mastering_chain::{
    DynamicEqBandConfig, DynamicEqBandKind, DynamicEqConfig, MAX_DYNAMIC_EQ_BANDS,
    MAX_LIMITER_DRIVE_DB, MAX_LIMITER_RELEASE_MS, MIN_DYNAMIC_EQ_ATTACK_MS, MIN_DYNAMIC_EQ_FREQ_HZ,
    MIN_DYNAMIC_EQ_MAX_DELTA_DB, MIN_DYNAMIC_EQ_Q, MIN_DYNAMIC_EQ_RELEASE_MS,
    MIN_DYNAMIC_EQ_STATIC_GAIN_DB, MIN_DYNAMIC_EQ_THRESHOLD_DB, MIN_LIMITER_DRIVE_DB,
    MIN_LIMITER_RELEASE_MS, MacroCurveKind, MacroMapping, MacroSlot as DspMacroSlot, MacroSlotSpec,
    MasteringChain, MasteringChainConfig, MasteringLimiterConfig, MasteringParamId,
    MasteringPresetKind as DspMasteringPresetKind, SidechainCompressorConfig, SidechainSource,
    build_mastering_preset as build_dsp_preset, default_mastering_acoustic_policy,
};
use unbound_daw_dsp::nodes::NoteSource;
use unbound_daw_dsp::sampler_matrix::{
    ChokeGroupId as DspChokeGroupId, CompiledSamplerMatrix, KeyVelocityZone,
    MAX_CHOKE_FADE_MS as DSP_MAX_CHOKE_FADE_MS, MAX_FILTER_CUTOFF_HZ as DSP_MAX_FILTER_CUTOFF_HZ,
    MAX_FILTER_Q as DSP_MAX_FILTER_Q, MAX_SAMPLER_GAIN_DB as DSP_MAX_SAMPLER_GAIN_DB,
    MIN_CHOKE_FADE_MS as DSP_MIN_CHOKE_FADE_MS, MIN_FILTER_CUTOFF_HZ as DSP_MIN_FILTER_CUTOFF_HZ,
    MIN_FILTER_Q as DSP_MIN_FILTER_Q, MIN_SAMPLER_GAIN_DB as DSP_MIN_SAMPLER_GAIN_DB,
    RoundRobinGroup, RoundRobinMode, SamplerAdsrConfig, SamplerFilterConfig, SamplerFilterMode,
    SamplerMatrixEngine, SamplerMatrixPatch, SamplerNoteEvent, SamplerNoteEventKind,
    SamplerPitchTune, SamplerSlot, SamplerSlotSource, WhiteboxDrumKind, render_whitebox_percussion,
};

use crate::error::McpError;
use crate::telemetry_gate::{
    AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport, ExportAcousticSummary,
    analyze_stereo_detailed_report, build_export_acoustic_summary, evaluate_acoustic_gate,
};
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SamplerTriggerNote {
    pub frame: u64,
    pub key: u8,
    pub velocity: u8,
    pub duration_frames: u64,
}

#[derive(Debug, Clone)]
pub struct SamplerMasteringAcousticOptions {
    pub track_id: Option<TrackId>,
    pub sample_rate_hz: u32,
    pub duration_secs: f64,
    pub seed: u64,
    pub trigger_notes: Vec<SamplerTriggerNote>,
    pub policy: Option<AcousticGatePolicy>,
}

impl Default for SamplerMasteringAcousticOptions {
    fn default() -> Self {
        Self {
            track_id: None,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            duration_secs: 1.0,
            seed: 1,
            trigger_notes: Vec::new(),
            policy: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerMasteringAcousticReport {
    pub sample_rate_hz: u32,
    pub frame_count: usize,
    pub sampler_rendered: bool,
    pub mastering_applied: bool,
    pub sidechain_external_active: bool,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub true_peak_ceiling_dbtp: Option<f64>,
    pub true_peak_within_ceiling: bool,
    pub nan_or_inf_count: u64,
    pub dc_offset_abs: f64,
    pub compressor_peak_gain_reduction_db: f64,
    pub limiter_peak_gain_reduction_db: f64,
    pub sidechain_ducking_delta_db: Option<f64>,
    pub verdict: AcousticGateVerdict,
    pub export_summary: ExportAcousticSummary,
    pub report: DetailedAcousticReport,
}

fn infer_whitebox_drum_kind(name: &str, root_key: u8) -> WhiteboxDrumKind {
    let lower = name.to_ascii_lowercase();
    if lower.contains("kick") || lower.contains("bd") {
        return WhiteboxDrumKind::Kick;
    }
    if lower.contains("snare") || lower.contains("sd") {
        return WhiteboxDrumKind::Snare;
    }
    if lower.contains("open") && lower.contains("hat") {
        return WhiteboxDrumKind::OpenHat;
    }
    if lower.contains("hat") || lower.contains("hh") {
        return WhiteboxDrumKind::ClosedHat;
    }
    if lower.contains("clap") {
        return WhiteboxDrumKind::Clap;
    }
    if lower.contains("rim") {
        return WhiteboxDrumKind::Rim;
    }
    if lower.contains("ride") {
        return WhiteboxDrumKind::Ride;
    }
    if lower.contains("tom") {
        if lower.contains("low") {
            return WhiteboxDrumKind::LowTom;
        }
        if lower.contains("high") {
            return WhiteboxDrumKind::HighTom;
        }
        return WhiteboxDrumKind::MidTom;
    }
    match root_key {
        35 | 36 => WhiteboxDrumKind::Kick,
        38 | 40 => WhiteboxDrumKind::Snare,
        39 => WhiteboxDrumKind::Clap,
        37 => WhiteboxDrumKind::Rim,
        42 | 44 => WhiteboxDrumKind::ClosedHat,
        46 => WhiteboxDrumKind::OpenHat,
        41 | 43 | 45 => WhiteboxDrumKind::LowTom,
        47 | 48 => WhiteboxDrumKind::MidTom,
        50 => WhiteboxDrumKind::HighTom,
        _ => WhiteboxDrumKind::Ride,
    }
}

fn map_filter_mode(kind: SamplerFilterKind) -> SamplerFilterMode {
    match kind {
        SamplerFilterKind::LowPass => SamplerFilterMode::Lowpass,
        SamplerFilterKind::HighPass => SamplerFilterMode::Highpass,
        SamplerFilterKind::BandPass => SamplerFilterMode::Bandpass,
    }
}

fn map_preset_kind(kind: MasteringPresetKind) -> DspMasteringPresetKind {
    match kind {
        MasteringPresetKind::StreamingBalanced => DspMasteringPresetKind::StreamingBalanced,
        MasteringPresetKind::WarmTape => DspMasteringPresetKind::WarmTape,
        MasteringPresetKind::HighDynamicAcoustic => DspMasteringPresetKind::HighDynamicAcoustic,
    }
}

fn map_macro_curve(curve: MacroCurve) -> MacroCurveKind {
    match curve {
        MacroCurve::Linear => MacroCurveKind::Linear,
        MacroCurve::Logarithmic => MacroCurveKind::Logarithmic,
        MacroCurve::Bipolar => MacroCurveKind::Bipolar,
    }
}

fn parse_dsp_param_id(key: &str, band_count: usize) -> Option<MasteringParamId> {
    match key {
        "compressor.threshold_db" => Some(MasteringParamId::CompressorThresholdDb),
        "compressor.ratio" => Some(MasteringParamId::CompressorRatio),
        "compressor.attack_ms" => Some(MasteringParamId::CompressorAttackMs),
        "compressor.release_ms" => Some(MasteringParamId::CompressorReleaseMs),
        "compressor.knee_db" => Some(MasteringParamId::CompressorKneeDb),
        "compressor.makeup_gain_db" => Some(MasteringParamId::CompressorMakeupGainDb),
        "compressor.dry_wet" => Some(MasteringParamId::CompressorDryWet),
        "dynamic_eq.output_gain_db" => Some(MasteringParamId::DynamicEqOutputGainDb),
        "dynamic_eq.dry_wet" => Some(MasteringParamId::DynamicEqDryWet),
        "limiter.drive_db" => Some(MasteringParamId::LimiterDriveDb),
        "limiter.ceiling_dbtp" => Some(MasteringParamId::LimiterCeilingDbtp),
        "limiter.release_ms" => Some(MasteringParamId::LimiterReleaseMs),
        "limiter.tape_warmth" => Some(MasteringParamId::LimiterTapeWarmth),
        other => {
            let rest = other.strip_prefix("dynamic_eq.band")?;
            let (idx_str, field) = rest.split_once('.')?;
            let idx: u8 = idx_str.parse().ok()?;
            if usize::from(idx) >= band_count {
                return None;
            }
            match field {
                "freq_hz" => Some(MasteringParamId::DynamicEqBandFreqHz(idx)),
                "q" => Some(MasteringParamId::DynamicEqBandQ(idx)),
                "static_gain_db" => Some(MasteringParamId::DynamicEqBandStaticGainDb(idx)),
                "threshold_db" => Some(MasteringParamId::DynamicEqBandThresholdDb(idx)),
                "max_dynamic_gain_db" => Some(MasteringParamId::DynamicEqBandMaxDynamicGainDb(idx)),
                _ => None,
            }
        }
    }
}

fn build_dsp_sampler_patch(
    matrix: &SamplerMatrixSpec,
    sample_rate: SampleRate,
) -> Result<SamplerMatrixPatch, McpError> {
    let mut rr_group_ids = BTreeSet::new();
    let mut zones = Vec::with_capacity(matrix.zones.len());

    for zone in &matrix.zones {
        let rr_id = zone.round_robin_group.map(|g| {
            let id = g.get().min(u64::from(u32::MAX)) as u32;
            rr_group_ids.insert(id);
            id
        });
        let choke = match zone.choke_group {
            Some(group) => {
                let raw = group.get().min(u64::from(u16::MAX)) as u16;
                Some(
                    DspChokeGroupId::new(raw.max(1))
                        .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?,
                )
            }
            None => None,
        };
        let drum_kind = infer_whitebox_drum_kind(zone.name.as_str(), zone.root_key);
        let duration_ms = match drum_kind {
            WhiteboxDrumKind::OpenHat | WhiteboxDrumKind::Ride => 360.0,
            WhiteboxDrumKind::Kick | WhiteboxDrumKind::LowTom => 240.0,
            _ => 180.0,
        };
        let whitebox_frames =
            ((duration_ms * 0.001 * f64::from(sample_rate.get())).round() as u64).max(16);
        let resonance_q =
            (0.707 + zone.filter_adsr.resonance * 6.0).clamp(DSP_MIN_FILTER_Q, DSP_MAX_FILTER_Q);
        let cutoff_hz = zone
            .filter_adsr
            .cutoff_hz
            .clamp(DSP_MIN_FILTER_CUTOFF_HZ, DSP_MAX_FILTER_CUTOFF_HZ);
        let gain_db = zone
            .gain_db
            .clamp(DSP_MIN_SAMPLER_GAIN_DB, DSP_MAX_SAMPLER_GAIN_DB);
        let slot = SamplerSlot {
            slot_id: zone.zone_id.get().min(u64::from(u32::MAX)) as u32,
            source: SamplerSlotSource::WhiteboxPercussion {
                kind: drum_kind,
                duration_ms,
            },
            sample_start_frame: 0,
            sample_end_frame: whitebox_frames,
            loop_range: None,
            pitch_tune: SamplerPitchTune {
                semitones: zone.pitch_semitones,
                cents: zone.pitch_cents,
            },
            gain_db,
            pan: zone.pan,
            amp_adsr: SamplerAdsrConfig {
                attack_ms: zone.filter_adsr.attack_ms.clamp(0.0, 200.0),
                decay_ms: zone.filter_adsr.decay_ms.clamp(10.0, 1_500.0),
                sustain_level: zone.filter_adsr.sustain.clamp(0.0, 1.0),
                release_ms: zone.filter_adsr.release_ms.clamp(10.0, 1_500.0),
            },
            filter: SamplerFilterConfig {
                enabled: true,
                mode: map_filter_mode(zone.filter_adsr.filter_kind),
                cutoff_hz,
                resonance_q,
                env_depth_hz: zone.filter_adsr.envelope_amount * 2_000.0,
                env_adsr: SamplerAdsrConfig {
                    attack_ms: zone.filter_adsr.attack_ms.clamp(0.0, 200.0),
                    decay_ms: zone.filter_adsr.decay_ms.clamp(10.0, 1_500.0),
                    sustain_level: zone.filter_adsr.sustain.clamp(0.0, 1.0),
                    release_ms: zone.filter_adsr.release_ms.clamp(10.0, 1_500.0),
                },
            },
            output_sends: Vec::new(),
        };
        zones.push(KeyVelocityZone {
            zone_id: zone.zone_id.get().min(u64::from(u32::MAX)) as u32,
            key_min: zone.key_range.low,
            key_max: zone.key_range.high,
            root_key: zone.root_key,
            pitch_track: false,
            vel_min: zone.velocity_range.low,
            vel_max: zone.velocity_range.high,
            round_robin_group_id: rr_id,
            choke_group: choke,
            slots: vec![slot],
        });
    }

    let round_robin_groups = rr_group_ids
        .into_iter()
        .map(|group_id| RoundRobinGroup {
            group_id,
            mode: RoundRobinMode::Sequential,
        })
        .collect();

    Ok(SamplerMatrixPatch {
        name: matrix.name.as_str().to_string(),
        master_gain_db: 0.0,
        choke_fade_ms: matrix
            .choke_fade_ms
            .clamp(DSP_MIN_CHOKE_FADE_MS, DSP_MAX_CHOKE_FADE_MS),
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 0,
        round_robin_groups,
        zones,
    })
}

fn synthesize_pad_bus(sample_rate_hz: f64, total_frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let t = i as f64 / sample_rate_hz;
        let fade_in = (i as f64 / (0.02 * sample_rate_hz)).min(1.0);
        let fade_out =
            ((total_frames.saturating_sub(1 + i)) as f64 / (0.02 * sample_rate_hz)).min(1.0);
        let env = fade_in * fade_out;
        let s_l = 0.22 * (TAU * 110.0 * t).sin()
            + 0.14 * (TAU * 220.0 * t).sin()
            + 0.08 * (TAU * 329.63 * t).sin();
        let s_r = 0.22 * (TAU * 110.0 * t).sin()
            + 0.14 * (TAU * 220.0 * t + 0.12).sin()
            + 0.08 * (TAU * 330.0 * t + 0.2).sin();
        left.push((s_l * env) as f32);
        right.push((s_r * env) as f32);
    }
    (left, right)
}

fn synthesize_external_sidechain_key(
    sample_rate: SampleRate,
    total_frames: usize,
    seed: RenderSeed,
) -> (Vec<f32>, Vec<f32>) {
    let (kick_l, kick_r) =
        render_whitebox_percussion(WhiteboxDrumKind::Kick, 180.0, sample_rate, seed, 0x5C_0001);
    let mut key_l = vec![0.0_f32; total_frames];
    let mut key_r = vec![0.0_f32; total_frames];
    let step = (sample_rate.get() as usize / 2).max(1);
    let mut pos = 0usize;
    while pos < total_frames {
        let len = kick_l.len().min(total_frames - pos);
        for i in 0..len {
            key_l[pos + i] = (key_l[pos + i] + kick_l[i] * 0.9).clamp(-1.0, 1.0);
            key_r[pos + i] = (key_r[pos + i] + kick_r[i] * 0.9).clamp(-1.0, 1.0);
        }
        pos = pos.saturating_add(step);
    }
    (key_l, key_r)
}

struct BuiltMasteringChain {
    config: MasteringChainConfig,
    macro_specs: Vec<MacroSlotSpec>,
    overrides: Vec<(DspMacroSlot, f64)>,
}

fn build_dsp_mastering_chain_and_macros(
    chain: &MasteringChainSpec,
    macro_bank: Option<&MacroBankSpec>,
    sample_rate: SampleRate,
) -> Result<BuiltMasteringChain, McpError> {
    let base_preset = build_dsp_preset(map_preset_kind(chain.preset), sample_rate)
        .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
    let sample_rate_hz = f64::from(sample_rate.get());
    let max_freq_hz = (sample_rate_hz * 0.5) * 0.95;

    let compressor = match chain.sidechain {
        Some(sc) => SidechainCompressorConfig {
            enabled: !chain.bypass,
            sidechain_source: SidechainSource::External,
            threshold_db: sc.threshold_db,
            ratio: sc.ratio,
            attack_ms: sc.attack_ms,
            release_ms: sc.release_ms,
            knee_db: sc.knee_db,
            makeup_gain_db: 0.0,
            dry_wet: sc.wet_mix,
            sidechain_hpf_hz: 60.0,
            smoothing_tau_ms: 8.0,
        },
        None => {
            let mut cfg = base_preset.config.compressor;
            cfg.enabled = !chain.bypass;
            cfg
        }
    };

    let bands: Vec<DynamicEqBandConfig> = chain
        .dynamic_eq_bands
        .iter()
        .take(MAX_DYNAMIC_EQ_BANDS)
        .enumerate()
        .map(|(idx, band)| {
            let kind = if idx == 0 && band.frequency_hz <= 100.0 {
                DynamicEqBandKind::LowShelf
            } else if band.frequency_hz >= 8_000.0 {
                DynamicEqBandKind::HighShelf
            } else {
                DynamicEqBandKind::Bell
            };
            DynamicEqBandConfig {
                enabled: band.enabled && !chain.bypass,
                kind,
                freq_hz: band.frequency_hz.clamp(MIN_DYNAMIC_EQ_FREQ_HZ, max_freq_hz),
                q: band.q.clamp(MIN_DYNAMIC_EQ_Q, 16.0),
                static_gain_db: band
                    .static_gain_db
                    .clamp(MIN_DYNAMIC_EQ_STATIC_GAIN_DB, 18.0),
                dynamic_threshold_db: band
                    .dynamic_threshold_db
                    .clamp(MIN_DYNAMIC_EQ_THRESHOLD_DB, 0.0),
                max_dynamic_gain_db: band
                    .max_dynamic_gain_db
                    .clamp(MIN_DYNAMIC_EQ_MAX_DELTA_DB, 18.0),
                attack_ms: band.attack_ms.clamp(MIN_DYNAMIC_EQ_ATTACK_MS, 250.0),
                release_ms: band.release_ms.clamp(MIN_DYNAMIC_EQ_RELEASE_MS, 2_000.0),
            }
        })
        .collect();

    let dynamic_eq = DynamicEqConfig {
        enabled: !chain.bypass && !bands.is_empty(),
        bands,
        output_gain_db: 0.0,
        dry_wet: 1.0,
        smoothing_tau_ms: 10.0,
    };

    let limiter = MasteringLimiterConfig {
        enabled: !chain.bypass,
        drive_db: chain
            .saturation_drive_db
            .clamp(MIN_LIMITER_DRIVE_DB, MAX_LIMITER_DRIVE_DB),
        ceiling_dbtp: chain.limiter.true_peak_ceiling_dbtp,
        release_ms: chain
            .limiter
            .release_ms
            .clamp(MIN_LIMITER_RELEASE_MS, MAX_LIMITER_RELEASE_MS),
        tape_warmth: (chain.saturation_drive_db / 12.0).clamp(0.0, 1.0),
        dc_block_enabled: true,
        smoothing_tau_ms: 10.0,
    };

    let config = MasteringChainConfig {
        sample_rate_hz,
        compressor,
        dynamic_eq,
        limiter,
    };
    config
        .validate()
        .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;

    let mut macro_specs = base_preset.macro_specs;
    let mut overrides = Vec::new();
    let band_count = config.dynamic_eq.bands.len();

    if let Some(bank) = macro_bank {
        for (idx, core_slot) in bank.slots.iter().enumerate().take(MACRO_SLOT_COUNT) {
            let dsp_slot = DspMacroSlot::new(idx)
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
            let mapped_bindings: Vec<MacroMapping> = core_slot
                .bindings
                .iter()
                .filter_map(|binding| {
                    let target = parse_dsp_param_id(binding.target_param.as_str(), band_count)?;
                    let (d_min, d_max) = target.domain(sample_rate_hz, band_count).ok()?;
                    let min = binding.min_value.clamp(d_min, d_max);
                    let max = binding.max_value.clamp(min, d_max);
                    Some(MacroMapping {
                        target,
                        min,
                        max,
                        curve: map_macro_curve(binding.curve),
                    })
                })
                .collect();

            if !mapped_bindings.is_empty() {
                if let Some(existing) = macro_specs.iter_mut().find(|s| s.slot == dsp_slot) {
                    existing.label = core_slot.name.as_str().to_string();
                    existing.default_value = core_slot.value;
                    existing.mappings = mapped_bindings;
                } else {
                    macro_specs.push(MacroSlotSpec {
                        slot: dsp_slot,
                        label: core_slot.name.as_str().to_string(),
                        default_value: core_slot.value,
                        mappings: mapped_bindings,
                    });
                }
            }
            if macro_specs.iter().any(|s| s.slot == dsp_slot) {
                overrides.push((dsp_slot, core_slot.value));
            }
        }
    }

    Ok(BuiltMasteringChain {
        config,
        macro_specs,
        overrides,
    })
}

fn default_trigger_events(
    matrix: &SamplerMatrixSpec,
    sample_rate_hz: u32,
) -> Vec<SamplerNoteEvent> {
    let mut events = Vec::new();
    let step_frames = u64::from(sample_rate_hz) / 4;
    for (idx, zone) in matrix.zones.iter().enumerate() {
        let onset = (idx as u64).saturating_mul(step_frames);
        let key = zone.root_key.clamp(zone.key_range.low, zone.key_range.high);
        let vel = u8::midpoint(zone.velocity_range.low, zone.velocity_range.high).max(1);
        events.push(SamplerNoteEvent {
            sample_frame: onset,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: key,
                velocity: vel,
                source: NoteSource::Sequence,
            },
        });
        events.push(SamplerNoteEvent {
            sample_frame: onset.saturating_add(step_frames / 2),
            kind: SamplerNoteEventKind::NoteOff {
                pitch: key,
                source: NoteSource::Sequence,
            },
        });
    }
    events.sort_by_key(|ev| ev.sample_frame);
    events
}

fn rms_db(left: &[f32], right: &[f32]) -> f64 {
    if left.is_empty() {
        return -120.0;
    }
    let mut sum_sq = 0.0_f64;
    for (&l, &r) in left.iter().zip(right.iter()) {
        sum_sq += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
    }
    let mean_sq = sum_sq / (2.0 * left.len() as f64);
    if mean_sq <= 1e-12 {
        -120.0
    } else {
        10.0 * mean_sq.log10()
    }
}

pub fn run_sampler_mastering_acoustic_verification(
    state: &ProjectSamplerMasteringState,
    options: &SamplerMasteringAcousticOptions,
) -> Result<SamplerMasteringAcousticReport, McpError> {
    let sample_rate = SampleRate::new(options.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    if !options.duration_secs.is_finite()
        || options.duration_secs <= 0.0
        || options.duration_secs > 15.0
    {
        return Err(McpError::TelemetryInvalid(
            "duration_secs must be finite and within (0.0, 15.0]".to_string(),
        ));
    }
    let total_frames =
        ((f64::from(sample_rate.get()) * options.duration_secs).round() as usize).max(256);
    let seed = RenderSeed::new(options.seed);

    let selected_matrix = match options.track_id {
        Some(tid) => state.sampler_matrices.get(&tid),
        None => state.sampler_matrices.values().next(),
    };

    let (mut bus_l, mut bus_r, sampler_rendered) = if let Some(matrix) = selected_matrix {
        if !matrix.zones.is_empty() {
            let patch = build_dsp_sampler_patch(matrix, sample_rate)?;
            let assets = AudioAssetStore::new();
            let compiled = CompiledSamplerMatrix::compile(&patch, sample_rate, &assets, seed)
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
            let mut engine = SamplerMatrixEngine::new(compiled);
            let events: Vec<SamplerNoteEvent> = if options.trigger_notes.is_empty() {
                default_trigger_events(matrix, sample_rate.get())
            } else {
                let mut evs = Vec::with_capacity(options.trigger_notes.len() * 2);
                for note in &options.trigger_notes {
                    evs.push(SamplerNoteEvent {
                        sample_frame: note.frame,
                        kind: SamplerNoteEventKind::NoteOn {
                            pitch: note.key,
                            velocity: note.velocity.max(1),
                            source: NoteSource::Sequence,
                        },
                    });
                    evs.push(SamplerNoteEvent {
                        sample_frame: note.frame.saturating_add(note.duration_frames.max(64)),
                        kind: SamplerNoteEventKind::NoteOff {
                            pitch: note.key,
                            source: NoteSource::Sequence,
                        },
                    });
                }
                evs.sort_by_key(|ev| ev.sample_frame);
                evs
            };
            let output = engine
                .render_offline(&events, total_frames)
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
            (output.left, output.right, true)
        } else {
            let (l, r) = synthesize_pad_bus(f64::from(sample_rate.get()), total_frames);
            (l, r, false)
        }
    } else {
        let (l, r) = synthesize_pad_bus(f64::from(sample_rate.get()), total_frames);
        (l, r, false)
    };

    if state
        .mastering_chain
        .as_ref()
        .is_some_and(|c| c.sidechain.is_some())
    {
        let (pad_l, pad_r) = synthesize_pad_bus(f64::from(sample_rate.get()), total_frames);
        for i in 0..total_frames {
            bus_l[i] = (bus_l[i] * 0.5 + pad_l[i] * 0.7).clamp(-1.0, 1.0);
            bus_r[i] = (bus_r[i] * 0.5 + pad_r[i] * 0.7).clamp(-1.0, 1.0);
        }
    }

    let mut mastering_applied = false;
    let mut sidechain_external_active = false;
    let mut compressor_peak_gr_db = 0.0_f64;
    let mut limiter_peak_gr_db = 0.0_f64;
    let mut sidechain_ducking_delta_db = None;
    let mut true_peak_ceiling_dbtp = None;

    let (final_l, final_r) = if let Some(chain_spec) = &state.mastering_chain {
        mastering_applied = true;
        true_peak_ceiling_dbtp = Some(chain_spec.limiter.true_peak_ceiling_dbtp);
        let BuiltMasteringChain {
            config,
            macro_specs,
            overrides,
        } = build_dsp_mastering_chain_and_macros(
            chain_spec,
            state.macro_bank.as_ref(),
            sample_rate,
        )?;
        let mut chain = MasteringChain::new(&config, &macro_specs)
            .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
        for &(slot, value) in &overrides {
            chain
                .set_macro(slot, value)
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
        }

        let mut out_l = vec![0.0_f32; total_frames];
        let mut out_r = vec![0.0_f32; total_frames];

        if chain_spec.sidechain.is_some() {
            sidechain_external_active = true;
            let (key_l, key_r) = synthesize_external_sidechain_key(sample_rate, total_frames, seed);
            chain
                .process_block_f32(
                    &bus_l,
                    &bus_r,
                    Some((&key_l, &key_r)),
                    &mut out_l,
                    &mut out_r,
                )
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;

            let silent_key = vec![0.0_f32; total_frames];
            let mut no_key_chain = MasteringChain::new(&config, &macro_specs)
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
            for &(slot, value) in &overrides {
                no_key_chain
                    .set_macro(slot, value)
                    .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
            }
            let mut ref_l = vec![0.0_f32; total_frames];
            let mut ref_r = vec![0.0_f32; total_frames];
            no_key_chain
                .process_block_f32(
                    &bus_l,
                    &bus_r,
                    Some((&silent_key, &silent_key)),
                    &mut ref_l,
                    &mut ref_r,
                )
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
            let ducked_rms = rms_db(&out_l, &out_r);
            let unducked_rms = rms_db(&ref_l, &ref_r);
            sidechain_ducking_delta_db = Some(ducked_rms - unducked_rms);
        } else {
            chain
                .process_block_f32(&bus_l, &bus_r, None, &mut out_l, &mut out_r)
                .map_err(|err| McpError::TelemetryInvalid(err.to_string()))?;
        }

        let telemetry = chain.telemetry();
        compressor_peak_gr_db = telemetry.compressor_peak_gain_reduction_db;
        limiter_peak_gr_db = telemetry.limiter_peak_gain_reduction_db;
        (out_l, out_r)
    } else {
        (bus_l, bus_r)
    };

    let policy = match &options.policy {
        Some(custom) => {
            custom.validate()?;
            custom.clone()
        }
        None => {
            let mut p = default_mastering_acoustic_policy();
            if let Some(ceiling) = true_peak_ceiling_dbtp {
                p.max_true_peak_dbtp = Some(ceiling.min(-1.0));
            }
            p.min_integrated_lufs = None;
            p.max_integrated_lufs = None;
            p.validate()?;
            p
        }
    };

    let report = analyze_stereo_detailed_report(&final_l, &final_r, sample_rate);
    let verdict = evaluate_acoustic_gate(&report, &policy);
    let export_summary = build_export_acoustic_summary(&report, &verdict);
    let ceiling_limit = true_peak_ceiling_dbtp.or(policy.max_true_peak_dbtp);
    let true_peak_within_ceiling = ceiling_limit
        .map(|ceiling| report.true_peak_dbtp <= ceiling + 0.05)
        .unwrap_or(true);

    Ok(SamplerMasteringAcousticReport {
        sample_rate_hz: sample_rate.get(),
        frame_count: total_frames,
        sampler_rendered,
        mastering_applied,
        sidechain_external_active,
        integrated_lufs: report.integrated_lufs,
        true_peak_dbtp: report.true_peak_dbtp,
        true_peak_ceiling_dbtp: ceiling_limit,
        true_peak_within_ceiling,
        nan_or_inf_count: report.core.nan_inf_count,
        dc_offset_abs: report
            .core
            .dc_offset_l
            .abs()
            .max(report.core.dc_offset_r.abs()),
        compressor_peak_gain_reduction_db: compressor_peak_gr_db,
        limiter_peak_gain_reduction_db: limiter_peak_gr_db,
        sidechain_ducking_delta_db,
        verdict,
        export_summary,
        report,
    })
}
