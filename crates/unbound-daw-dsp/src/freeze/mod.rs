mod engine;
mod step;
mod tail;
mod wav_codec;

use std::sync::Arc;

use thiserror::Error;
use unbound_daw_core::freeze::{BounceInPlaceOptions, FreezeAssetMeta};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::SampleRate;

use crate::audio_clip::AudioAssetStore;
use crate::registry::DspNodeRegistry;
use crate::telemetry::{
    AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict, AcousticPolicyError,
    DetailedAcousticReport, ExportAcousticSummary, GateFinding, SILENCE_DBFS,
};
use crate::{DspError, RenderSeed};

pub use engine::{render_bounce_in_place, render_track_freeze};
pub use wav_codec::{compute_wav_sha256_hex, encode_stereo_f32_wav_bytes};

pub const FREEZE_DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const FREEZE_STEREO_CHANNELS: u16 = 2;
pub const FREEZE_RENDER_BLOCK_FRAMES: usize = 256;
pub const SILENCE_WINDOW_FRAMES: usize = 2_048;
pub const SILENCE_PEAK_THRESHOLD: f32 = 1e-5;
pub const TAIL_FADEOUT_FRAMES: usize = 64;
pub const MAX_TAIL_SECONDS: f32 = 30.0;
pub const MIN_NORMALIZE_PEAK_DBFS: f32 = -60.0;
pub const MAX_NORMALIZE_PEAK_DBFS: f32 = 0.0;
pub const NORMALIZE_PEAK_FLOOR_LINEAR: f64 = 1e-9;
pub const DEFAULT_FREEZE_RENDER_SEED: RenderSeed = RenderSeed::new(0xE8F0_0043_0000_0001);

pub fn default_freeze_sample_rate() -> SampleRate {
    match SampleRate::new(FREEZE_DEFAULT_SAMPLE_RATE_HZ) {
        Ok(sr) => sr,
        Err(_) => unreachable!(),
    }
}

pub fn default_freeze_acoustic_policy() -> AcousticGatePolicy {
    AcousticGatePolicy {
        profile: AcousticGateProfile::Custom,
        min_rms_dbfs: Some(SILENCE_DBFS),
        max_dc_offset: Some(0.05),
        max_true_peak_dbtp: None,
        min_integrated_lufs: None,
        max_integrated_lufs: None,
        max_clip_sample_count: Some(0),
        max_clip_ratio: None,
        max_nan_inf: Some(0),
        max_step_delta: None,
        band_assertions: None,
    }
}

#[derive(Debug, Error)]
pub enum FreezeRenderError {
    #[error(transparent)]
    Dsp(#[from] DspError),
    #[error(transparent)]
    AcousticPolicy(#[from] AcousticPolicyError),
    #[error("track {} not found in project", track_id.get())]
    TrackNotFound { track_id: TrackId },
    #[error("invalid tail_seconds {tail_seconds}: must be finite and within 0.0..=30.0")]
    InvalidTailSeconds { tail_seconds: f32 },
    #[error("invalid range_ticks: start {start} must be strictly less than end {end}")]
    InvalidRangeTicks { start: u64, end: u64 },
    #[error("invalid normalize_peak_dbfs {target_dbfs}: must be finite and within -60.0..=0.0")]
    InvalidNormalizePeakDbfs { target_dbfs: f32 },
    #[error("rendered audio failed acoustic gate with {} finding(s)", findings.len())]
    AcousticGateRejected { findings: Vec<GateFinding> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FreezeRenderConfig {
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub tail_seconds: f32,
    pub asset_id: AudioAssetId,
    pub acoustic_policy: AcousticGatePolicy,
    pub enforce_acoustic_gate: bool,
}

impl FreezeRenderConfig {
    pub fn new(asset_id: AudioAssetId) -> Self {
        Self {
            sample_rate: default_freeze_sample_rate(),
            seed: DEFAULT_FREEZE_RENDER_SEED,
            tail_seconds: 2.0,
            asset_id,
            acoustic_policy: default_freeze_acoustic_policy(),
            enforce_acoustic_gate: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FreezeRenderOutput {
    pub sample_rate: SampleRate,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub wav_bytes: Vec<u8>,
    pub asset_meta: FreezeAssetMeta,
    pub acoustic_report: DetailedAcousticReport,
    pub acoustic_verdict: AcousticGateVerdict,
    pub acoustic_summary: ExportAcousticSummary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceRenderConfig {
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub asset_id: AudioAssetId,
    pub acoustic_policy: AcousticGatePolicy,
    pub enforce_acoustic_gate: bool,
}

impl BounceRenderConfig {
    pub fn new(asset_id: AudioAssetId) -> Self {
        Self {
            sample_rate: default_freeze_sample_rate(),
            seed: DEFAULT_FREEZE_RENDER_SEED,
            asset_id,
            acoustic_policy: default_freeze_acoustic_policy(),
            enforce_acoustic_gate: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BounceRenderOutput {
    pub sample_rate: SampleRate,
    pub start_frame: u64,
    pub content_frames: u64,
    pub tail_frames: u64,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub wav_bytes: Vec<u8>,
    pub asset_meta: FreezeAssetMeta,
    pub applied_gain_linear: f64,
    pub acoustic_report: DetailedAcousticReport,
    pub acoustic_verdict: AcousticGateVerdict,
    pub acoustic_summary: ExportAcousticSummary,
}

pub struct TrackFreezeRenderer;

impl TrackFreezeRenderer {
    pub fn render_freeze(
        project: &Arc<Project>,
        track_id: TrackId,
        config: &FreezeRenderConfig,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<FreezeRenderOutput, FreezeRenderError> {
        render_track_freeze(project, track_id, config, registry, assets)
    }

    pub fn render_bounce(
        project: &Arc<Project>,
        options: &BounceInPlaceOptions,
        config: &BounceRenderConfig,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<BounceRenderOutput, FreezeRenderError> {
        render_bounce_in_place(project, options, config, registry, assets)
    }
}
