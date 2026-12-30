use crate::BLOCK_FRAMES;
use crate::smoother::flush_denormal;
use crate::sync_audition_dsp::{
    AuditionTelemetry, DEFAULT_BPM, DEFAULT_FADE_MS, DEFAULT_LUFS, LaunchQuantizeMode, MAX_BPM,
    MAX_FADE_MS, MAX_TOTAL_GAIN_DB, MIN_BPM, MIN_FADE_MS, MIN_TOTAL_GAIN_DB, SyncAuditionEngine,
    SyncAuditionError, SyncAuditionParams, sanitize_sample,
};

const DEFAULT_MAX_SOURCE_FRAMES: usize = 192_000;

const fn param_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const HASH_SYNC_BPM_ENABLED: u64 = param_hash("sync_bpm_enabled");
const HASH_SYNC_KEY_ENABLED: u64 = param_hash("sync_key_enabled");
const HASH_SOURCE_BPM: u64 = param_hash("source_bpm");
const HASH_PROJECT_BPM: u64 = param_hash("project_bpm");
const HASH_SOURCE_KEY_PC: u64 = param_hash("source_key_pc");
const HASH_PROJECT_KEY_PC: u64 = param_hash("project_key_pc");
const HASH_SOURCE_LUFS: u64 = param_hash("source_lufs");
const HASH_TARGET_LUFS: u64 = param_hash("target_lufs");
const HASH_GAIN_TRIM_DB: u64 = param_hash("gain_trim_db");
const HASH_LOUDNESS_MATCH_ENABLED: u64 = param_hash("loudness_match_enabled");
const HASH_LOOP_ENABLED: u64 = param_hash("loop_enabled");
const HASH_FADE_MS: u64 = param_hash("fade_ms");
const HASH_QUANTIZE_MODE: u64 = param_hash("quantize_mode");
const HASH_AUDITION_MIX: u64 = param_hash("audition_mix");

#[must_use]
pub const fn quantize_mode_from_index(index: u16) -> Option<LaunchQuantizeMode> {
    match index {
        0 => Some(LaunchQuantizeMode::Immediate),
        1 => Some(LaunchQuantizeMode::NextBeat),
        2 => Some(LaunchQuantizeMode::NextBar),
        _ => None,
    }
}

#[must_use]
pub const fn quantize_mode_to_index(mode: LaunchQuantizeMode) -> u16 {
    match mode {
        LaunchQuantizeMode::Immediate => 0,
        LaunchQuantizeMode::NextBeat => 1,
        LaunchQuantizeMode::NextBar => 2,
    }
}

#[derive(Debug, Clone)]
pub struct SyncAuditionProcessor {
    sample_rate_hz: f64,
    engine: SyncAuditionEngine,
    params: SyncAuditionParams,
    audition_mix: f32,
    last_telemetry: AuditionTelemetry,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

impl SyncAuditionProcessor {
    #[inline(never)]
    #[must_use]
    pub fn new_boxed(sample_rate_hz: f64) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz))
    }

    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        Self::new_with_capacity(sample_rate_hz, DEFAULT_MAX_SOURCE_FRAMES)
    }

    #[must_use]
    pub fn new_with_capacity(sample_rate_hz: f64, max_source_frames: usize) -> Self {
        let safe_sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let params = SyncAuditionParams {
            sync_bpm_enabled: true,
            sync_key_enabled: false,
            source_bpm: DEFAULT_BPM,
            project_bpm: DEFAULT_BPM,
            source_key_pc: 0,
            project_key_pc: 0,
            source_lufs: DEFAULT_LUFS,
            target_lufs: DEFAULT_LUFS,
            gain_trim_db: 0.0,
            loudness_match_enabled: true,
            loop_enabled: true,
            fade_ms: DEFAULT_FADE_MS,
            quantize_mode: LaunchQuantizeMode::Immediate,
        };
        let mut engine =
            SyncAuditionEngine::new(BLOCK_FRAMES, max_source_frames.max(1), safe_sr as f32);
        engine.update_params(params);
        Self {
            sample_rate_hz: safe_sr,
            engine,
            params,
            audition_mix: 1.0,
            last_telemetry: AuditionTelemetry::default(),
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn params(&self) -> SyncAuditionParams {
        self.params
    }

    #[must_use]
    pub const fn audition_mix(&self) -> f32 {
        self.audition_mix
    }

    #[must_use]
    pub const fn telemetry_snapshot(&self) -> AuditionTelemetry {
        self.last_telemetry
    }

    #[must_use]
    pub fn limiter_ceiling_linear(&self) -> f32 {
        self.engine.limiter_ceiling_linear()
    }

    pub fn load_stereo_slice(
        &mut self,
        left: &[f32],
        right: &[f32],
    ) -> Result<(), SyncAuditionError> {
        self.engine.load_stereo_slice(left, right)
    }

    pub fn trigger(&mut self, transport_beat_pos: f64, beats_per_bar: f64) {
        self.engine
            .trigger(self.params, transport_beat_pos, beats_per_bar);
    }

    pub fn stop(&mut self) {
        self.engine.stop();
    }

    pub fn set_params(&mut self, params: SyncAuditionParams) {
        self.params = params;
        self.engine.update_params(params);
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if !bpm.is_finite() {
            return;
        }
        self.params.project_bpm = (bpm as f32).clamp(MIN_BPM, MAX_BPM);
        self.engine.update_params(self.params);
    }

    pub fn set_audition_mix(&mut self, mix: f32) {
        if mix.is_finite() {
            self.audition_mix = mix.clamp(0.0, 1.0);
        }
    }

    pub fn reset(&mut self) {
        self.engine.stop();
        self.last_telemetry = AuditionTelemetry::default();
        self.scratch_l = [0.0; BLOCK_FRAMES];
        self.scratch_r = [0.0; BLOCK_FRAMES];
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        let updated = match param_hash {
            HASH_SYNC_BPM_ENABLED => {
                self.params.sync_bpm_enabled = value >= 0.5;
                true
            }
            HASH_SYNC_KEY_ENABLED => {
                self.params.sync_key_enabled = value >= 0.5;
                true
            }
            HASH_SOURCE_BPM => {
                self.params.source_bpm = v.clamp(MIN_BPM, MAX_BPM);
                true
            }
            HASH_PROJECT_BPM => {
                self.params.project_bpm = v.clamp(MIN_BPM, MAX_BPM);
                true
            }
            HASH_SOURCE_KEY_PC => {
                self.params.source_key_pc = v.round().clamp(0.0, 11.0) as u8;
                true
            }
            HASH_PROJECT_KEY_PC => {
                self.params.project_key_pc = v.round().clamp(0.0, 11.0) as u8;
                true
            }
            HASH_SOURCE_LUFS => {
                self.params.source_lufs = v.clamp(-48.0, 0.0);
                true
            }
            HASH_TARGET_LUFS => {
                self.params.target_lufs = v.clamp(-36.0, -5.0);
                true
            }
            HASH_GAIN_TRIM_DB => {
                self.params.gain_trim_db = v.clamp(MIN_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);
                true
            }
            HASH_LOUDNESS_MATCH_ENABLED => {
                self.params.loudness_match_enabled = value >= 0.5;
                true
            }
            HASH_LOOP_ENABLED => {
                self.params.loop_enabled = value >= 0.5;
                true
            }
            HASH_FADE_MS => {
                self.params.fade_ms = v.clamp(MIN_FADE_MS, MAX_FADE_MS);
                true
            }
            HASH_AUDITION_MIX => {
                self.audition_mix = v.clamp(0.0, 1.0);
                return true;
            }
            _ => false,
        };
        if updated {
            self.engine.update_params(self.params);
        }
        updated
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        if param_hash == HASH_QUANTIZE_MODE
            && let Some(mode) = quantize_mode_from_index(index)
        {
            self.params.quantize_mode = mode;
            self.engine.update_params(self.params);
            return true;
        }
        false
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let safe_end = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= safe_end {
            return;
        }
        let wet = self.audition_mix;
        let dry = 1.0 - wet;
        let mut cursor = start;
        while cursor < safe_end {
            let chunk = (safe_end - cursor).min(BLOCK_FRAMES);
            let telemetry = self
                .engine
                .process_block(&mut self.scratch_l[..chunk], &mut self.scratch_r[..chunk]);
            self.last_telemetry = telemetry;
            for i in 0..chunk {
                let idx = cursor + i;
                let dry_l = sanitize_sample(in_l[idx] as f32);
                let dry_r = sanitize_sample(in_r[idx] as f32);
                let wet_l = sanitize_sample(self.scratch_l[i]);
                let wet_r = sanitize_sample(self.scratch_r[i]);
                let mix_l = f64::from(dry_l * dry + wet_l * wet);
                let mix_r = f64::from(dry_r * dry + wet_r * wet);
                out_l[idx] = flush_denormal(mix_l);
                out_r[idx] = flush_denormal(mix_r);
            }
            cursor += chunk;
        }
    }

    pub fn process_range_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let safe_end = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= safe_end {
            return;
        }
        let wet = self.audition_mix;
        let dry = 1.0 - wet;
        let mut cursor = start;
        while cursor < safe_end {
            let chunk = (safe_end - cursor).min(BLOCK_FRAMES);
            let telemetry = self
                .engine
                .process_block(&mut self.scratch_l[..chunk], &mut self.scratch_r[..chunk]);
            self.last_telemetry = telemetry;
            for i in 0..chunk {
                let idx = cursor + i;
                let dry_l = sanitize_sample(in_l[idx]);
                let dry_r = sanitize_sample(in_r[idx]);
                let wet_l = sanitize_sample(self.scratch_l[i]);
                let wet_r = sanitize_sample(self.scratch_r[i]);
                out_l[idx] = sanitize_sample(dry_l * dry + wet_l * wet);
                out_r[idx] = sanitize_sample(dry_r * dry + wet_r * wet);
            }
            cursor += chunk;
        }
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.process_range_f32(in_l, in_r, out_l, out_r, 0, frames);
    }
}
