use std::f64::consts::TAU;
use std::ops::Range;

use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::instrument_builder::{
    AutoSamplerScanPlan, InstrumentBuilderDocument, InstrumentBuilderError, KeyzoneEntry, ZoneId,
    ZoneLoopMode, ZoneLoopSpec, ZoneTriggerKind, compile_autosampler_jobs,
};

use crate::RenderSeed;
use crate::loop_seam_dsp::{
    BestLoopResult, LoopSeamDspError, LoopSeamWorkspace, LoopSearchConfig, SeamOverlaySnapshot,
    SilenceTrimBounds, YinPitchResult, ZeroCrossSlope,
};
use crate::multisample_voice_dsp::{
    MultisampleVoiceEngine, ResampleQuality, RtZoneDescriptor, SvfFilterMode, VoiceEngineConfig,
    VoiceEngineTelemetry, VoicePlayMode, sanitize_output_f32,
};
use crate::smoother::param_key_hash;

pub const DEFAULT_SAMPLE_BANK_COUNT: usize = 4;
pub const DEFAULT_SAMPLE_BANK_FRAMES: usize = 8192;
const RT_CHUNK_FRAMES: usize = 128;

const HASH_RESAMPLE_QUALITY: u64 = param_key_hash("resample_quality");
const HASH_PLAY_MODE: u64 = param_key_hash("play_mode");
const HASH_FILTER_MODE: u64 = param_key_hash("filter_mode");
const HASH_GLIDE_TIME_MS: u64 = param_key_hash("glide_time_ms");
const HASH_AMP_ATTACK_MS: u64 = param_key_hash("amp_attack_ms");
const HASH_AMP_HOLD_MS: u64 = param_key_hash("amp_hold_ms");
const HASH_AMP_DECAY_MS: u64 = param_key_hash("amp_decay_ms");
const HASH_AMP_SUSTAIN: u64 = param_key_hash("amp_sustain");
const HASH_AMP_RELEASE_MS: u64 = param_key_hash("amp_release_ms");
const HASH_FILTER_CUTOFF_HZ: u64 = param_key_hash("filter_cutoff_hz");
const HASH_FILTER_RESONANCE_Q: u64 = param_key_hash("filter_resonance_q");
const HASH_FILTER_ENV_AMOUNT: u64 = param_key_hash("filter_env_amount");
const HASH_LFO1_RATE_HZ: u64 = param_key_hash("lfo1_rate_hz");
const HASH_MASTER_GAIN_DB: u64 = param_key_hash("master_gain_db");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[derive(Debug, Clone, PartialEq)]
pub struct OfflineAutoSampleCaptureReport {
    pub job_index: u16,
    pub midi_key: u8,
    pub velocity: u8,
    pub trim_bounds: SilenceTrimBounds,
    pub yin_pitch: YinPitchResult,
    pub best_loop: BestLoopResult,
    pub seam_overlay: SeamOverlaySnapshot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfflineAutoSamplerBatchOutput {
    pub document: InstrumentBuilderDocument,
    pub reports: Vec<OfflineAutoSampleCaptureReport>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutoSamplerPipelineError {
    Core(InstrumentBuilderError),
    Dsp(LoopSeamDspError),
    InvalidSampleRate(f64),
}

impl From<InstrumentBuilderError> for AutoSamplerPipelineError {
    fn from(value: InstrumentBuilderError) -> Self {
        Self::Core(value)
    }
}

impl From<LoopSeamDspError> for AutoSamplerPipelineError {
    fn from(value: LoopSeamDspError) -> Self {
        Self::Dsp(value)
    }
}

fn midi_key_to_hz(midi_key: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(midi_key) - 69.0) / 12.0)
}

fn synthesize_default_harmonic_bank(
    root_key: u8,
    sample_rate_hz: f64,
    frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    let freq = midi_key_to_hz(root_key);
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for idx in 0..frames {
        let t = idx as f64 / sample_rate_hz;
        let phase = TAU * freq * t;
        let base = 0.56 * phase.sin() + 0.24 * (2.0 * phase).sin() + 0.12 * (3.0 * phase).sin();
        let stereo_detune = 0.04 * (phase * 1.0012).sin();
        left.push(sanitize_output_f32((base + stereo_detune) as f32));
        right.push(sanitize_output_f32((base - stereo_detune) as f32));
    }
    (left, right)
}

fn build_default_banks_and_zones(
    sample_rate_hz: f64,
) -> (
    [Vec<f32>; DEFAULT_SAMPLE_BANK_COUNT],
    [Vec<f32>; DEFAULT_SAMPLE_BANK_COUNT],
    Vec<RtZoneDescriptor>,
) {
    let roots: [u8; DEFAULT_SAMPLE_BANK_COUNT] = [48, 60, 72, 84];
    let ranges: [(u8, u8); DEFAULT_SAMPLE_BANK_COUNT] = [(0, 53), (54, 65), (66, 77), (78, 127)];
    let (l0, r0) =
        synthesize_default_harmonic_bank(roots[0], sample_rate_hz, DEFAULT_SAMPLE_BANK_FRAMES);
    let (l1, r1) =
        synthesize_default_harmonic_bank(roots[1], sample_rate_hz, DEFAULT_SAMPLE_BANK_FRAMES);
    let (l2, r2) =
        synthesize_default_harmonic_bank(roots[2], sample_rate_hz, DEFAULT_SAMPLE_BANK_FRAMES);
    let (l3, r3) =
        synthesize_default_harmonic_bank(roots[3], sample_rate_hz, DEFAULT_SAMPLE_BANK_FRAMES);
    let banks_l = [l0, l1, l2, l3];
    let banks_r = [r0, r1, r2, r3];

    let sr_u32 = sample_rate_hz.round().clamp(8000.0, 384_000.0) as u32;
    let mut zones = Vec::with_capacity(DEFAULT_SAMPLE_BANK_COUNT);
    for (idx, (&root, &(low_k, high_k))) in roots.iter().zip(ranges.iter()).enumerate() {
        zones.push(RtZoneDescriptor {
            sample_bank_index: idx as u16,
            sample_rate_hz: sr_u32,
            root_key: root,
            low_key: low_k,
            high_key: high_k,
            low_vel: 1,
            high_vel: 127,
            rr_index: 0,
            rr_total: 1,
            keyswitch_group: 0,
            is_release_trigger: false,
            tune_cents: 0,
            gain_linear: 1.0,
            pan: 0.0,
            start_frame: 0,
            end_frame: DEFAULT_SAMPLE_BANK_FRAMES,
            loop_enabled: true,
            loop_start: 1024,
            loop_end: 6144,
            loop_crossfade: 256,
        });
    }
    (banks_l, banks_r, zones)
}

pub fn synthesize_autosampler_capture_mono(
    midi_key: u8,
    velocity: u8,
    sample_rate_hz: f64,
    pre_roll_frames: usize,
    sustain_frames: usize,
    tail_frames: usize,
    detune_cents: f64,
) -> Vec<f32> {
    let total = pre_roll_frames
        .saturating_add(sustain_frames)
        .saturating_add(tail_frames);
    let mut out = vec![0.0_f32; total];
    let amp = (f64::from(velocity.max(1)) / 127.0) * 0.72;
    let freq = midi_key_to_hz(midi_key) * 2.0_f64.powf(detune_cents / 1200.0);
    let attack_frames = ((sample_rate_hz * 0.008) as usize).max(16);
    for idx in 0..sustain_frames {
        let env = if idx < attack_frames {
            idx as f64 / attack_frames as f64
        } else {
            1.0
        };
        let t = idx as f64 / sample_rate_hz;
        let phase = TAU * freq * t;
        let wave = 0.65 * phase.sin() + 0.25 * (2.0 * phase).sin() + 0.10 * (3.0 * phase).sin();
        out[pre_roll_frames + idx] = sanitize_output_f32((amp * env * wave) as f32);
    }
    for idx in 0..tail_frames {
        let decay = (-4.5 * idx as f64 / tail_frames.max(1) as f64).exp();
        let t = (sustain_frames + idx) as f64 / sample_rate_hz;
        let phase = TAU * freq * t;
        let wave = 0.65 * phase.sin() + 0.25 * (2.0 * phase).sin();
        out[pre_roll_frames + sustain_frames + idx] =
            sanitize_output_f32((amp * decay * wave) as f32);
    }
    out
}

pub fn run_offline_autosampler_pipeline(
    plan: &AutoSamplerScanPlan,
    sample_rate_hz: f64,
    detune_cents: f64,
) -> Result<OfflineAutoSamplerBatchOutput, AutoSamplerPipelineError> {
    if !sample_rate_hz.is_finite() || !(8000.0..=384_000.0).contains(&sample_rate_hz) {
        return Err(AutoSamplerPipelineError::InvalidSampleRate(sample_rate_hz));
    }
    let jobs = compile_autosampler_jobs(plan)?;
    let mut workspace = LoopSeamWorkspace::new();
    let mut doc = InstrumentBuilderDocument {
        instrument_name_zh: plan.instrument_name_zh.clone(),
        scan_plan: plan.clone(),
        ..InstrumentBuilderDocument::default()
    };
    let mut reports = Vec::with_capacity(jobs.len());

    let pre_roll_frames = ((sample_rate_hz * 0.012) as usize).max(256);
    let sustain_frames = ((sample_rate_hz * 0.25) as usize).max(8192);
    let tail_frames = ((sample_rate_hz * 0.04) as usize).max(1024);

    for job in &jobs {
        let captured = synthesize_autosampler_capture_mono(
            job.midi_key,
            job.velocity,
            sample_rate_hz,
            pre_roll_frames,
            sustain_frames,
            tail_frames,
            detune_cents,
        );
        let trim_bounds = LoopSeamWorkspace::trim_silence_bounds(
            &captured,
            sample_rate_hz,
            plan.auto_trim_silence_db,
            (plan.auto_trim_silence_db - 12.0).max(-96.0),
            64,
        )?;
        let trimmed = &captured[trim_bounds.start_frame..trim_bounds.end_frame];
        let yin_start = trimmed
            .len()
            .min(512)
            .min(trimmed.len().saturating_sub(2048));
        let yin_end = (yin_start + 4096).min(trimmed.len());
        let yin_pitch = workspace.detect_pitch_yin(
            &trimmed[yin_start..yin_end],
            sample_rate_hz,
            40.0,
            2400.0,
        )?;

        let desired_start = (trimmed.len() / 5).max(512);
        let desired_end = ((trimmed.len() * 3) / 4).min(trimmed.len().saturating_sub(512));
        let loop_cfg = LoopSearchConfig {
            desired_start_frame: desired_start,
            desired_end_frame: desired_end.max(desired_start + 1024),
            search_radius_frames: 512,
            xcorr_half_window: 256,
            crossfade_frames: 128,
            slope: ZeroCrossSlope::Rising,
        };
        let best_loop = workspace.find_best_loop(trimmed, &loop_cfg)?;
        let seam_overlay = LoopSeamWorkspace::build_seam_overlay_snapshot(
            trimmed,
            best_loop.loop_start_frame,
            best_loop.loop_end_frame,
            best_loop.crossfade_frames,
        )?;

        let zone_id_raw = u64::from(job.job_index) + 1;
        let zone_id = ZoneId(zone_id_raw);
        let fine_tune = if plan.auto_yin_tune && yin_pitch.voiced {
            yin_pitch.fine_tune_cents.clamp(-100, 100)
        } else {
            0
        };
        let root_key = if plan.auto_yin_tune && yin_pitch.voiced {
            yin_pitch.nearest_midi_key.min(127)
        } else {
            job.midi_key
        };

        doc.zones.insert(
            zone_id,
            KeyzoneEntry {
                id: zone_id,
                label_zh: format!("自动采样 音高{} 力度{}", job.midi_key, job.velocity),
                asset_id: AudioAssetId::new(2000 + zone_id_raw),
                sample_rel_path: job.suggested_filename.clone(),
                root_key,
                low_key: job.low_key,
                high_key: job.high_key,
                low_vel: job.low_vel,
                high_vel: job.high_vel,
                round_robin_group: 0,
                round_robin_index: job.round_robin_index.max(1),
                round_robin_total: plan.round_robin_takes.max(1),
                trigger_kind: if job.is_release_take {
                    ZoneTriggerKind::Release
                } else {
                    ZoneTriggerKind::Attack
                },
                keyswitch_group: None,
                tune_cents: fine_tune,
                volume_db: 0.0,
                pan: 0.0,
                loop_spec: ZoneLoopSpec {
                    mode: if plan.auto_detect_loop && !job.is_release_take {
                        ZoneLoopMode::LoopSustain
                    } else {
                        ZoneLoopMode::OneShot
                    },
                    sample_start_frame: trim_bounds.start_frame as u64,
                    sample_end_frame: trim_bounds.end_frame as u64,
                    loop_start_frame: best_loop.loop_start_frame as u64,
                    loop_end_frame: best_loop.loop_end_frame as u64,
                    crossfade_frames: best_loop.crossfade_frames as u32,
                    seam_correlation: best_loop.seam_correlation,
                },
            },
        );

        reports.push(OfflineAutoSampleCaptureReport {
            job_index: job.job_index,
            midi_key: job.midi_key,
            velocity: job.velocity,
            trim_bounds,
            yin_pitch,
            best_loop,
            seam_overlay,
        });
    }

    doc.validate()?;
    Ok(OfflineAutoSamplerBatchOutput {
        document: doc,
        reports,
    })
}

pub struct MultisampleBuilderProcessor {
    sample_rate_hz: f64,
    engine: MultisampleVoiceEngine,
    config: VoiceEngineConfig,
    seed: RenderSeed,
    banks_l: [Vec<f32>; DEFAULT_SAMPLE_BANK_COUNT],
    banks_r: [Vec<f32>; DEFAULT_SAMPLE_BANK_COUNT],
    scratch_l: [f32; RT_CHUNK_FRAMES],
    scratch_r: [f32; RT_CHUNK_FRAMES],
    bypass: bool,
    last_telemetry: VoiceEngineTelemetry,
}

impl std::fmt::Debug for MultisampleBuilderProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MultisampleBuilderProcessor")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("config", &self.config)
            .field("bypass", &self.bypass)
            .field("last_telemetry", &self.last_telemetry)
            .finish()
    }
}

impl Clone for MultisampleBuilderProcessor {
    fn clone(&self) -> Self {
        let mut cloned = Self::new(self.sample_rate_hz, self.seed);
        cloned.config = self.config;
        let _ = cloned.engine.set_config(self.config);
        cloned.banks_l = self.banks_l.clone();
        cloned.banks_r = self.banks_r.clone();
        cloned.bypass = self.bypass;
        cloned.last_telemetry = self.last_telemetry;
        cloned
    }
}

impl MultisampleBuilderProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64, seed: RenderSeed) -> Self {
        let safe_sr =
            if sample_rate_hz.is_finite() && (8000.0..=384_000.0).contains(&sample_rate_hz) {
                sample_rate_hz
            } else {
                48_000.0
            };
        let mut engine = MultisampleVoiceEngine::new(safe_sr, seed).unwrap_or_else(|_| {
            match MultisampleVoiceEngine::new(48_000.0, seed) {
                Ok(e) => e,
                Err(_) => unreachable!(),
            }
        });
        let config = VoiceEngineConfig::default();
        let _ = engine.set_config(config);
        let (banks_l, banks_r, zones) = build_default_banks_and_zones(safe_sr);
        let _ = engine.load_zones(&zones);
        Self {
            sample_rate_hz: safe_sr,
            engine,
            config,
            seed,
            banks_l,
            banks_r,
            scratch_l: [0.0; RT_CHUNK_FRAMES],
            scratch_r: [0.0; RT_CHUNK_FRAMES],
            bypass: false,
            last_telemetry: VoiceEngineTelemetry::default(),
        }
    }

    #[must_use]
    #[inline(never)]
    pub fn new_boxed(sample_rate_hz: f64, seed: RenderSeed) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz, seed))
    }

    pub fn reset(&mut self) {
        self.engine.reset(self.seed);
        self.last_telemetry = VoiceEngineTelemetry::default();
    }

    pub fn load_custom_zones(&mut self, zones: &[RtZoneDescriptor]) -> bool {
        self.engine.load_zones(zones).is_ok()
    }

    pub fn note_on(&mut self, midi_key: u8, velocity: u8) {
        self.engine.note_on(midi_key.min(127), velocity, 0);
    }

    pub fn note_off(&mut self, midi_key: u8) {
        self.engine.note_off(midi_key.min(127), 64, 0);
    }

    pub fn all_notes_off(&mut self) {
        for key in 0..=127u8 {
            self.engine.note_off(key, 64, 0);
        }
    }

    pub fn set_pitch_bend(&mut self, semitones: f32) {
        if semitones.is_finite() {
            self.engine.set_pitch_bend(semitones.clamp(-24.0, 24.0));
        }
    }

    pub fn set_mod_wheel(&mut self, value_norm: f32) {
        if value_norm.is_finite() {
            self.engine.set_mod_wheel(value_norm.clamp(0.0, 1.0));
        }
    }

    pub fn set_aftertouch(&mut self, value_norm: f32) {
        if value_norm.is_finite() {
            self.engine.set_aftertouch(value_norm.clamp(0.0, 1.0));
        }
    }

    pub fn set_keyswitch_group(&mut self, group: u8) {
        self.engine.set_keyswitch_group(group);
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        usize::from(self.last_telemetry.active_voice_count)
    }

    #[must_use]
    pub const fn telemetry_snapshot(&self) -> VoiceEngineTelemetry {
        self.last_telemetry
    }

    #[must_use]
    pub const fn config(&self) -> &VoiceEngineConfig {
        &self.config
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        match param_hash {
            HASH_GLIDE_TIME_MS => self.config.glide_time_ms = v.clamp(0.0, 2000.0),
            HASH_AMP_ATTACK_MS => self.config.amp_env.attack_ms = v.clamp(0.0, 5000.0),
            HASH_AMP_HOLD_MS => self.config.amp_env.hold_ms = v.clamp(0.0, 5000.0),
            HASH_AMP_DECAY_MS => self.config.amp_env.decay_ms = v.clamp(0.0, 10_000.0),
            HASH_AMP_SUSTAIN => self.config.amp_env.sustain_level = v.clamp(0.0, 1.0),
            HASH_AMP_RELEASE_MS => self.config.amp_env.release_ms = v.clamp(0.5, 10_000.0),
            HASH_FILTER_CUTOFF_HZ => self.config.filter.cutoff_hz = v.clamp(20.0, 20_000.0),
            HASH_FILTER_RESONANCE_Q => self.config.filter.resonance_q = v.clamp(0.5, 18.0),
            HASH_FILTER_ENV_AMOUNT => {
                self.config.filter.env_amount_semitones = v.clamp(-96.0, 96.0);
            }
            HASH_LFO1_RATE_HZ => self.config.lfo1_rate_hz = v.clamp(0.01, 40.0),
            HASH_MASTER_GAIN_DB => self.config.master_gain_db = v.clamp(-36.0, 12.0),
            HASH_BYPASS => {
                self.bypass = value >= 0.5;
                return true;
            }
            _ => return false,
        }
        self.engine.set_config(self.config).is_ok()
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        match param_hash {
            HASH_RESAMPLE_QUALITY => {
                self.config.quality = match index {
                    0 => ResampleQuality::Hermite4Point,
                    _ => ResampleQuality::BandLimitedSinc8Tap,
                };
            }
            HASH_PLAY_MODE => {
                self.config.play_mode = match index {
                    0 => VoicePlayMode::Poly,
                    1 => VoicePlayMode::Mono,
                    _ => VoicePlayMode::LegatoGlide,
                };
            }
            HASH_FILTER_MODE => {
                self.config.filter.mode = match index {
                    0 => SvfFilterMode::LowPass,
                    1 => SvfFilterMode::HighPass,
                    2 => SvfFilterMode::BandPass,
                    3 => SvfFilterMode::Notch,
                    _ => SvfFilterMode::Bypass,
                };
            }
            _ => return false,
        }
        self.engine.set_config(self.config).is_ok()
    }

    pub fn process_range_f32(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let clamped_end = end.min(out_l.len()).min(out_r.len());
        if start >= clamped_end {
            return;
        }
        if self.bypass {
            for idx in start..clamped_end {
                out_l[idx] = 0.0;
                out_r[idx] = 0.0;
            }
            return;
        }
        let bank_l_refs: [&[f32]; DEFAULT_SAMPLE_BANK_COUNT] = [
            self.banks_l[0].as_slice(),
            self.banks_l[1].as_slice(),
            self.banks_l[2].as_slice(),
            self.banks_l[3].as_slice(),
        ];
        let bank_r_refs: [&[f32]; DEFAULT_SAMPLE_BANK_COUNT] = [
            self.banks_r[0].as_slice(),
            self.banks_r[1].as_slice(),
            self.banks_r[2].as_slice(),
            self.banks_r[3].as_slice(),
        ];
        let telemetry = self.engine.process_block(
            &bank_l_refs,
            &bank_r_refs,
            &mut out_l[start..clamped_end],
            &mut out_r[start..clamped_end],
        );
        for idx in start..clamped_end {
            out_l[idx] = sanitize_output_f32(out_l[idx]);
            out_r[idx] = sanitize_output_f32(out_r[idx]);
        }
        self.last_telemetry = telemetry;
    }

    pub fn process_range(&mut self, out_l: &mut [f64], out_r: &mut [f64], range: Range<usize>) {
        let start = range.start;
        let end = range.end.min(out_l.len()).min(out_r.len());
        if start >= end {
            return;
        }
        if self.bypass {
            for idx in start..end {
                out_l[idx] = 0.0;
                out_r[idx] = 0.0;
            }
            return;
        }
        let bank_l_refs: [&[f32]; DEFAULT_SAMPLE_BANK_COUNT] = [
            self.banks_l[0].as_slice(),
            self.banks_l[1].as_slice(),
            self.banks_l[2].as_slice(),
            self.banks_l[3].as_slice(),
        ];
        let bank_r_refs: [&[f32]; DEFAULT_SAMPLE_BANK_COUNT] = [
            self.banks_r[0].as_slice(),
            self.banks_r[1].as_slice(),
            self.banks_r[2].as_slice(),
            self.banks_r[3].as_slice(),
        ];
        let mut cursor = start;
        while cursor < end {
            let chunk = (end - cursor).min(RT_CHUNK_FRAMES);
            let telemetry = self.engine.process_block(
                &bank_l_refs,
                &bank_r_refs,
                &mut self.scratch_l[..chunk],
                &mut self.scratch_r[..chunk],
            );
            for offset in 0..chunk {
                out_l[cursor + offset] = f64::from(sanitize_output_f32(self.scratch_l[offset]));
                out_r[cursor + offset] = f64::from(sanitize_output_f32(self.scratch_r[offset]));
            }
            self.last_telemetry = telemetry;
            cursor += chunk;
        }
    }
}
