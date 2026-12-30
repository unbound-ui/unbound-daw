use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::foley_layer_model::{
    builtin_foley_presets, FoleyLayerRole, FoleyStudioDocument, ParamJitterRange,
    RandomDistributionKind, ResolvedFoleyVariation, FOLEY_LAYER_COUNT, MAX_FOLEY_VARIATIONS,
};
use unbound_daw_core::foley_ucs_batch::{
    build_foley_batch_schedule, evaluate_batch_loudness_consistency, format_ucs_filename,
    lookup_ucs_category, BatchNormalizeMode, ConsistencyVerdict, FoleyBatchConsistencyReport,
    FoleyBatchError, FoleyBatchRenderJob, FoleyBatchScheduleConfig, UcsNamingRequest,
    VariationAcousticMeasurement,
};
use unbound_daw_dsp::foley_impact_dsp::{
    db_to_linear, BrickwallLimiterConfig, FoleyDspError, FoleyImpactDspConfig, FoleyImpactEngine,
    FoleyImpactTelemetry, LayerPhaseConfig, LayerToneConfig, MultibandTransientConfig,
    PhaseAlignEstimate, SubImpactSynthConfig, FOLEY_DSP_LAYER_COUNT, MAX_PHASE_SHIFT_SAMPLES,
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ,
};

use crate::views::foley_timeline_canvas_ui::{
    FoleyTimelineCanvasAction, FoleyTimelineCanvasState, FOLEY_OFFSET_MAX_MS, FOLEY_OFFSET_MIN_MS,
    FOLEY_SNAP_THRESHOLD_MS,
};
use crate::views::foley_variation_panel_ui::{
    FoleyVariationPanelAction, FoleyVariationPanelState, RangeSliderVm, VariationMatrixCellVm,
    MAX_DISPLAYED_MATRIX_VARIATIONS,
};

const DEFAULT_FOLEY_SAMPLE_RATE_HZ: f64 = 48_000.0;
const PITCH_JITTER_MIN: f64 = -24.0;
const PITCH_JITTER_MAX: f64 = 24.0;
const GAIN_JITTER_MIN: f64 = -18.0;
const GAIN_JITTER_MAX: f64 = 12.0;
const TIME_JITTER_MIN: f64 = -40.0;
const TIME_JITTER_MAX: f64 = 40.0;
const FILTER_JITTER_MIN: f64 = -3.0;
const FILTER_JITTER_MAX: f64 = 3.0;
const NO_PENDING_VARIATION: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoleyTelemetrySnapshot {
    pub layer_peak_linear: [f32; FOLEY_DSP_LAYER_COUNT],
    pub output_sample_peak_dbfs: f32,
    pub output_true_peak_dbtp: f32,
    pub limiter_gain_reduction_db: f32,
    pub sub_synth_active: bool,
}

impl Default for FoleyTelemetrySnapshot {
    fn default() -> Self {
        Self {
            layer_peak_linear: [0.0; FOLEY_DSP_LAYER_COUNT],
            output_sample_peak_dbfs: -120.0,
            output_true_peak_dbtp: -120.0,
            limiter_gain_reduction_db: 0.0,
            sub_synth_active: false,
        }
    }
}

impl From<FoleyImpactTelemetry> for FoleyTelemetrySnapshot {
    fn from(value: FoleyImpactTelemetry) -> Self {
        Self {
            layer_peak_linear: value.layer_peak_linear,
            output_sample_peak_dbfs: sanitize_f32_or(value.output_sample_peak_dbfs, -120.0),
            output_true_peak_dbtp: sanitize_f32_or(value.output_true_peak_dbtp, -120.0),
            limiter_gain_reduction_db: sanitize_f32_or(value.limiter_gain_reduction_db, 0.0)
                .max(0.0),
            sub_synth_active: value.sub_synth_active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingFoleyAuditionTrigger {
    pub variation_index: u16,
    pub derived_seed: u64,
    pub sub_velocity: f32,
}

pub struct FoleyLockFreeBridge {
    layer_peak_bits: [AtomicU32; FOLEY_DSP_LAYER_COUNT],
    output_sample_peak_bits: AtomicU32,
    output_true_peak_bits: AtomicU32,
    limiter_gr_bits: AtomicU32,
    sub_synth_active: AtomicBool,
    pending_variation_index: AtomicU32,
    pending_derived_seed: AtomicU64,
    pending_sub_velocity_bits: AtomicU32,
}

impl Default for FoleyLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl FoleyLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            layer_peak_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            output_sample_peak_bits: AtomicU32::new((-120.0_f32).to_bits()),
            output_true_peak_bits: AtomicU32::new((-120.0_f32).to_bits()),
            limiter_gr_bits: AtomicU32::new(0.0_f32.to_bits()),
            sub_synth_active: AtomicBool::new(false),
            pending_variation_index: AtomicU32::new(NO_PENDING_VARIATION),
            pending_derived_seed: AtomicU64::new(0),
            pending_sub_velocity_bits: AtomicU32::new(1.0_f32.to_bits()),
        }
    }

    pub fn publish_telemetry(&self, telemetry: FoleyImpactTelemetry) {
        let snap = FoleyTelemetrySnapshot::from(telemetry);
        for (slot, &peak) in self
            .layer_peak_bits
            .iter()
            .zip(snap.layer_peak_linear.iter())
        {
            let clean = sanitize_f32_or(peak, 0.0).clamp(0.0, 16.0);
            slot.store(clean.to_bits(), Ordering::Release);
        }
        self.output_sample_peak_bits
            .store(snap.output_sample_peak_dbfs.to_bits(), Ordering::Release);
        self.output_true_peak_bits
            .store(snap.output_true_peak_dbtp.to_bits(), Ordering::Release);
        self.limiter_gr_bits
            .store(snap.limiter_gain_reduction_db.to_bits(), Ordering::Release);
        self.sub_synth_active
            .store(snap.sub_synth_active, Ordering::Release);
    }

    #[must_use]
    pub fn read_telemetry(&self) -> FoleyTelemetrySnapshot {
        let mut layer_peak_linear = [0.0_f32; FOLEY_DSP_LAYER_COUNT];
        for (dst, src) in layer_peak_linear
            .iter_mut()
            .zip(self.layer_peak_bits.iter())
        {
            *dst = f32::from_bits(src.load(Ordering::Acquire));
        }
        FoleyTelemetrySnapshot {
            layer_peak_linear,
            output_sample_peak_dbfs: f32::from_bits(
                self.output_sample_peak_bits.load(Ordering::Acquire),
            ),
            output_true_peak_dbtp: f32::from_bits(
                self.output_true_peak_bits.load(Ordering::Acquire),
            ),
            limiter_gain_reduction_db: f32::from_bits(self.limiter_gr_bits.load(Ordering::Acquire)),
            sub_synth_active: self.sub_synth_active.load(Ordering::Acquire),
        }
    }

    pub fn request_audition_trigger(
        &self,
        variation_index: u16,
        derived_seed: u64,
        sub_velocity: f32,
    ) {
        let vel = sanitize_f32_or(sub_velocity, 1.0).clamp(0.0, 1.0);
        self.pending_derived_seed
            .store(derived_seed, Ordering::Release);
        self.pending_sub_velocity_bits
            .store(vel.to_bits(), Ordering::Release);
        self.pending_variation_index
            .store(u32::from(variation_index), Ordering::Release);
    }

    #[must_use]
    pub fn take_pending_audition_trigger(&self) -> Option<PendingFoleyAuditionTrigger> {
        let raw_idx = self
            .pending_variation_index
            .swap(NO_PENDING_VARIATION, Ordering::AcqRel);
        if raw_idx == NO_PENDING_VARIATION {
            return None;
        }
        let variation_index = raw_idx.min(u32::from(u16::MAX)) as u16;
        let derived_seed = self.pending_derived_seed.load(Ordering::Acquire);
        let sub_velocity = f32::from_bits(self.pending_sub_velocity_bits.load(Ordering::Acquire));
        Some(PendingFoleyAuditionTrigger {
            variation_index,
            derived_seed,
            sub_velocity,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FoleyBridgeEvent {
    SyncDspConfig(Box<FoleyImpactDspConfig>),
    TriggerAudition {
        variation_index: u16,
        derived_seed: u64,
        sub_velocity: f64,
    },
    RequestAutoPhaseAlign {
        layer_index: u8,
    },
    RequestBatchRenderExport {
        jobs: Vec<FoleyBatchRenderJob>,
        config: FoleyBatchScheduleConfig,
    },
    PersistDocument,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FoleyBridgeDispatchOutcome {
    pub document_changed: bool,
    pub events: Vec<FoleyBridgeEvent>,
}

pub struct FoleyStudioBridge {
    document: FoleyStudioDocument,
    sample_rate_hz: f64,
    selected_layer_index: usize,
    active_variation_index: u16,
    transient_snap_enabled: bool,
    batch_config: FoleyBatchScheduleConfig,
    transient_config: MultibandTransientConfig,
    limiter_config: BrickwallLimiterConfig,
    last_consistency_report: Option<FoleyBatchConsistencyReport>,
    lock_free: FoleyLockFreeBridge,
}

impl Default for FoleyStudioBridge {
    fn default() -> Self {
        Self::new_default()
    }
}

impl FoleyStudioBridge {
    #[must_use]
    pub fn new_default() -> Self {
        let doc = builtin_foley_presets()
            .into_iter()
            .next()
            .unwrap_or_else(fallback_foley_document);
        Self::from_document(doc, DEFAULT_FOLEY_SAMPLE_RATE_HZ)
    }

    #[must_use]
    pub fn from_document(document: FoleyStudioDocument, sample_rate_hz: f64) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate_hz);
        Self {
            document,
            sample_rate_hz: safe_sr,
            selected_layer_index: 0,
            active_variation_index: 0,
            transient_snap_enabled: true,
            batch_config: default_batch_schedule_config(safe_sr),
            transient_config: MultibandTransientConfig::default(),
            limiter_config: BrickwallLimiterConfig::default(),
            last_consistency_report: None,
            lock_free: FoleyLockFreeBridge::new(),
        }
    }

    #[must_use]
    pub fn document(&self) -> &FoleyStudioDocument {
        &self.document
    }

    #[must_use]
    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub fn selected_layer_index(&self) -> usize {
        self.selected_layer_index
    }

    #[must_use]
    pub fn active_variation_index(&self) -> u16 {
        self.active_variation_index
    }

    #[must_use]
    pub fn transient_snap_enabled(&self) -> bool {
        self.transient_snap_enabled
    }

    #[must_use]
    pub fn batch_config(&self) -> FoleyBatchScheduleConfig {
        self.batch_config
    }

    #[must_use]
    pub fn lock_free(&self) -> &FoleyLockFreeBridge {
        &self.lock_free
    }

    #[must_use]
    pub fn last_consistency_report(&self) -> Option<&FoleyBatchConsistencyReport> {
        self.last_consistency_report.as_ref()
    }

    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f64) {
        let safe_sr = sanitize_sample_rate(sample_rate_hz);
        self.sample_rate_hz = safe_sr;
        self.batch_config.sample_rate_hz = safe_sr.round().clamp(8_000.0, 384_000.0) as u32;
    }

    pub fn set_transient_config(&mut self, config: MultibandTransientConfig) {
        self.transient_config = config;
    }

    pub fn set_limiter_config(&mut self, config: BrickwallLimiterConfig) {
        self.limiter_config = config;
    }

    pub fn replace_document(&mut self, document: FoleyStudioDocument) {
        self.document = document;
        self.active_variation_index = 0;
        self.last_consistency_report = None;
    }

    #[must_use]
    pub fn build_dsp_config(
        &self,
        variation: Option<&ResolvedFoleyVariation>,
    ) -> FoleyImpactDspConfig {
        let sample_rate_hz = sanitize_sample_rate(self.sample_rate_hz);
        let mut effective_offsets_ms = [0.0_f64; FOLEY_LAYER_COUNT];
        for idx in 0..FOLEY_LAYER_COUNT {
            effective_offsets_ms[idx] = match variation {
                Some(var) => var.layers[idx].effective_offset_ms,
                None => self.document.layers[idx].offset_ms,
            };
        }
        let min_offset_ms = effective_offsets_ms
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(f64::INFINITY, f64::min);
        let base_offset_ms = if min_offset_ms.is_finite() {
            min_offset_ms
        } else {
            0.0
        };

        let mut layers = [LayerPhaseConfig::default(); FOLEY_DSP_LAYER_COUNT];
        for (idx, role) in FoleyLayerRole::ALL.iter().enumerate() {
            let spec = &self.document.layers[idx];
            let (audible, gain_db, offset_ms, polarity_invert) = match variation {
                Some(var) => {
                    let inst = &var.layers[idx];
                    (
                        inst.active && self.document.effective_layer_audible(*role),
                        inst.effective_gain_db,
                        inst.effective_offset_ms,
                        inst.polarity_invert,
                    )
                }
                None => (
                    self.document.effective_layer_audible(*role),
                    spec.gain_db,
                    spec.offset_ms,
                    spec.polarity_invert,
                ),
            };
            let rel_ms = (sanitize_f64_or(offset_ms, 0.0) - base_offset_ms).max(0.0);
            let delay_samples_frac =
                ((rel_ms * 0.001) * sample_rate_hz).clamp(0.0, MAX_PHASE_SHIFT_SAMPLES as f64);
            let gain_linear = if audible {
                db_to_linear(sanitize_f64_or(gain_db, 0.0).clamp(-60.0, 24.0)).clamp(0.0, 16.0)
            } else {
                0.0
            };
            layers[idx] = LayerPhaseConfig {
                delay_samples_frac,
                polarity_invert,
                gain_linear,
                pan: sanitize_f64_or(spec.pan, 0.0).clamp(-1.0, 1.0),
            };
        }

        let sub_layer = &self.document.layers[FoleyLayerRole::SubImpact.as_index()];
        let sub_audible = self
            .document
            .effective_layer_audible(FoleyLayerRole::SubImpact);
        let sub_gain_db = match variation {
            Some(var) => var.layers[FoleyLayerRole::SubImpact.as_index()].effective_gain_db,
            None => sub_layer.gain_db,
        };
        let sub_synth = SubImpactSynthConfig {
            enabled: sub_audible,
            start_freq_hz: sanitize_f64_or(self.document.sub_start_hz, 140.0).clamp(20.0, 500.0),
            end_freq_hz: sanitize_f64_or(self.document.sub_end_hz, 40.0).clamp(15.0, 300.0),
            pitch_decay_ms: sanitize_f64_or(self.document.sub_pitch_decay_ms, 60.0)
                .clamp(10.0, 400.0),
            attack_ms: sanitize_f64_or(sub_layer.fade_in_ms, 2.0).clamp(0.5, 20.0),
            amp_decay_ms: sanitize_f64_or(self.document.sub_amp_decay_ms, 350.0)
                .clamp(40.0, 1_500.0),
            harmonic_drive: sanitize_f64_or(self.document.sub_harmonic_drive, 0.35).clamp(0.0, 1.0),
            click_mix: 0.15,
            gain_db: sanitize_f64_or(sub_gain_db, -3.0).clamp(-60.0, 12.0),
        };

        FoleyImpactDspConfig {
            sample_rate_hz,
            layers,
            transient: self.transient_config,
            sub_synth,
            limiter: self.limiter_config,
        }
    }

    #[must_use]
    pub fn build_layer_tone_configs(
        &self,
        variation: Option<&ResolvedFoleyVariation>,
    ) -> [LayerToneConfig; FOLEY_DSP_LAYER_COUNT] {
        let max_cutoff = self.sample_rate_hz * 0.45;
        let mut tones = [LayerToneConfig::default(); FOLEY_DSP_LAYER_COUNT];
        for (idx, dst) in tones.iter_mut().enumerate() {
            let spec = &self.document.layers[idx];
            let (cutoff_hz, pitch_semitones) = match variation {
                Some(var) => (
                    var.layers[idx].effective_filter_cutoff_hz,
                    var.layers[idx].effective_pitch_semitones,
                ),
                None => (spec.filter_cutoff_hz, 0.0),
            };
            let clamped_cutoff = sanitize_f64_or(cutoff_hz, 18_000.0).clamp(20.0, max_cutoff);
            *dst = LayerToneConfig {
                hpf_enabled: false,
                hpf_cutoff_hz: 30.0_f64.min(max_cutoff),
                lpf_enabled: clamped_cutoff < max_cutoff * 0.98,
                lpf_cutoff_hz: clamped_cutoff,
                pitch_semitones: sanitize_f64_or(pitch_semitones, 0.0).clamp(-24.0, 24.0),
            };
        }
        tones
    }

    pub fn apply_dsp_to_engine(
        &self,
        engine: &mut FoleyImpactEngine,
        variation: Option<&ResolvedFoleyVariation>,
    ) -> Result<(), FoleyDspError> {
        let dsp_cfg = self.build_dsp_config(variation);
        engine.set_config(dsp_cfg)?;
        let tones = self.build_layer_tone_configs(variation);
        for (idx, tone) in tones.into_iter().enumerate() {
            engine.set_layer_tone(idx, tone)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn build_ucs_naming_request(&self) -> UcsNamingRequest {
        let cat_id = if lookup_ucs_category(&self.document.ucs_category_id).is_some() {
            self.document.ucs_category_id.clone()
        } else {
            "FOLYPROP".to_string()
        };
        UcsNamingRequest {
            cat_id,
            user_category: None,
            fx_name: self.document.fx_name_slug.clone(),
            creator_id: self.document.creator_id.clone(),
            source_id: self.document.source_id.clone(),
            user_data: None,
            description_zh: self.document.patch_name_zh.clone(),
        }
    }

    pub fn build_batch_schedule(&self) -> Result<Vec<FoleyBatchRenderJob>, FoleyBatchError> {
        let req = self.build_ucs_naming_request();
        build_foley_batch_schedule(&req, self.document.master_seed, &self.batch_config)
    }

    pub fn record_batch_measurements(
        &mut self,
        jobs: &[FoleyBatchRenderJob],
        measurements: &[VariationAcousticMeasurement],
    ) -> Result<&FoleyBatchConsistencyReport, FoleyBatchError> {
        let report = evaluate_batch_loudness_consistency(jobs, measurements, &self.batch_config)?;
        self.last_consistency_report = Some(report);
        match self.last_consistency_report.as_ref() {
            Some(saved) => Ok(saved),
            None => Err(FoleyBatchError::Serialization {
                reason: "failed to cache consistency report".to_string(),
            }),
        }
    }

    pub fn apply_phase_align_estimate(
        &mut self,
        layer_index: usize,
        estimate: PhaseAlignEstimate,
    ) -> bool {
        if layer_index >= FOLEY_LAYER_COUNT {
            return false;
        }
        let delta_ms = (f64::from(estimate.optimal_shift_samples) / self.sample_rate_hz) * 1_000.0;
        let layer = &mut self.document.layers[layer_index];
        let next_offset = (layer.offset_ms + delta_ms).clamp(
            f64::from(FOLEY_OFFSET_MIN_MS),
            f64::from(FOLEY_OFFSET_MAX_MS),
        );
        let changed = (layer.offset_ms - next_offset).abs() > 1e-6
            || layer.polarity_invert != estimate.invert_polarity;
        layer.offset_ms = next_offset;
        layer.polarity_invert = estimate.invert_polarity;
        changed
    }

    pub fn sync_timeline_view(&self, timeline: &mut FoleyTimelineCanvasState) {
        let telemetry = self.lock_free.read_telemetry();
        timeline.transient_snap_enabled = self.transient_snap_enabled;
        timeline.selected_layer_index = (self.selected_layer_index % FOLEY_LAYER_COUNT) as u8;
        timeline.anchor_ms = sanitize_f64_or(self.document.layers[0].sync_anchor_ms, 0.0) as f32;
        timeline.composite_true_peak_dbtp = telemetry.output_true_peak_dbtp;
        timeline.limiter_gr_db = telemetry.limiter_gain_reduction_db;

        for (idx, spec) in self.document.layers.iter().enumerate() {
            let lane = &mut timeline.layers[idx];
            lane.layer_index = idx as u8;
            lane.role_label_zh = spec.label_zh.clone();
            lane.enabled = spec.enabled;
            lane.muted = spec.muted;
            lane.soloed = spec.soloed;
            lane.seed_locked = spec.randomize.seed_locked;
            lane.polarity_invert = spec.polarity_invert;
            lane.offset_ms = sanitize_f64_or(spec.offset_ms, 0.0).clamp(
                f64::from(FOLEY_OFFSET_MIN_MS),
                f64::from(FOLEY_OFFSET_MAX_MS),
            ) as f32;
            lane.duration_ms = (spec.trim_end_ms - spec.trim_start_ms).clamp(20.0, 4_000.0) as f32;
            lane.fade_in_ms = sanitize_f64_or(spec.fade_in_ms, 0.0).max(0.0) as f32;
            lane.fade_out_ms = sanitize_f64_or(spec.fade_out_ms, 0.0).max(0.0) as f32;
            lane.gain_db = sanitize_f64_or(spec.gain_db, 0.0).clamp(-60.0, 24.0) as f32;
            lane.peak_level_norm = telemetry.layer_peak_linear[idx].clamp(0.0, 1.0);
        }
        timeline.recompute_composite_envelope();
    }

    pub fn sync_variation_panel(&self, panel: &mut FoleyVariationPanelState) {
        let layer_idx = self.selected_layer_index % FOLEY_LAYER_COUNT;
        let layer = &self.document.layers[layer_idx];
        panel.selected_layer_label_zh = layer.label_zh.clone();
        panel.master_seed = self.document.master_seed;
        panel.layer_seed_locked = layer.randomize.seed_locked;
        panel.pitch_range = jitter_to_slider_vm(
            layer.randomize.pitch_semitones,
            PITCH_JITTER_MIN,
            PITCH_JITTER_MAX,
            panel.pitch_range.label_zh,
            "半音",
        );
        panel.gain_range = jitter_to_slider_vm(
            layer.randomize.gain_db,
            GAIN_JITTER_MIN,
            GAIN_JITTER_MAX,
            panel.gain_range.label_zh,
            "分贝",
        );
        panel.time_range = jitter_to_slider_vm(
            layer.randomize.time_offset_ms,
            TIME_JITTER_MIN,
            TIME_JITTER_MAX,
            panel.time_range.label_zh,
            "毫秒",
        );
        panel.filter_range = jitter_to_slider_vm(
            layer.randomize.filter_cutoff_octaves,
            FILTER_JITTER_MIN,
            FILTER_JITTER_MAX,
            panel.filter_range.label_zh,
            "八度",
        );

        let naming_req = self.build_ucs_naming_request();
        panel.ucs_cat_id = naming_req.cat_id.clone();
        panel.ucs_category_label_zh = lookup_ucs_category(&naming_req.cat_id)
            .map(|entry| format!("{} / {}", entry.category_zh, entry.subcategory_zh))
            .unwrap_or_else(|| "拟音道具".to_string());
        panel.fx_name_preview = self.document.fx_name_slug.clone();
        let preview_variation_number = self.active_variation_index.saturating_add(1);
        panel.full_filename_preview = format_ucs_filename(&naming_req, preview_variation_number)
            .unwrap_or_else(|_| {
                format!(
                    "{}-{}_{}_{}_v{:02}.wav",
                    naming_req.cat_id,
                    self.document.fx_name_slug,
                    self.document.creator_id,
                    self.document.source_id,
                    preview_variation_number
                )
            });
        panel.batch_count_option = self.batch_config.variation_count;

        if let Some(report) = &self.last_consistency_report {
            panel.lufs_spread_lu = sanitize_f64_or(report.lufs_spread_lu, 0.0) as f32;
            panel.max_true_peak_dbtp = sanitize_f64_or(report.max_true_peak_dbtp, -1.0) as f32;
            panel.variations = report
                .items
                .iter()
                .take(MAX_DISPLAYED_MATRIX_VARIATIONS)
                .map(|item| VariationMatrixCellVm {
                    variation_index: item.variation_index,
                    filename_short: format!("v{:02}", item.variation_index + 1),
                    lufs_value: sanitize_f64_or(item.final_integrated_lufs, -16.0) as f32,
                    true_peak_dbtp: sanitize_f64_or(item.final_true_peak_dbtp, -1.0) as f32,
                    verdict_code: consistency_verdict_code(item.verdict),
                    is_playing: item.variation_index == self.active_variation_index,
                    selected: item.variation_index == self.active_variation_index,
                })
                .collect();
        } else {
            let count =
                usize::from(self.batch_config.variation_count).min(MAX_DISPLAYED_MATRIX_VARIATIONS);
            let telemetry = self.lock_free.read_telemetry();
            panel.max_true_peak_dbtp = telemetry.output_true_peak_dbtp;
            panel.variations = (0..count)
                .map(|idx| {
                    let var_idx = idx as u16;
                    VariationMatrixCellVm {
                        variation_index: var_idx,
                        filename_short: format!("v{:02}", var_idx + 1),
                        lufs_value: self.batch_config.target_lufs as f32,
                        true_peak_dbtp: self.batch_config.true_peak_ceiling_dbtp as f32,
                        verdict_code: 0,
                        is_playing: var_idx == self.active_variation_index,
                        selected: var_idx == self.active_variation_index,
                    }
                })
                .collect();
        }
    }

    pub fn sync_views(
        &self,
        timeline: &mut FoleyTimelineCanvasState,
        panel: &mut FoleyVariationPanelState,
    ) {
        self.sync_timeline_view(timeline);
        self.sync_variation_panel(panel);
    }

    pub fn apply_timeline_action(
        &mut self,
        action: &FoleyTimelineCanvasAction,
    ) -> FoleyBridgeDispatchOutcome {
        let mut outcome = FoleyBridgeDispatchOutcome::default();
        match action {
            FoleyTimelineCanvasAction::SelectLayer(idx) => {
                self.selected_layer_index = usize::from(*idx) % FOLEY_LAYER_COUNT;
            }
            FoleyTimelineCanvasAction::ToggleLayerMute(idx) => {
                let target = usize::from(*idx) % FOLEY_LAYER_COUNT;
                self.document.layers[target].muted = !self.document.layers[target].muted;
                outcome.document_changed = true;
                outcome
                    .events
                    .push(FoleyBridgeEvent::SyncDspConfig(Box::new(
                        self.build_dsp_config(None),
                    )));
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyTimelineCanvasAction::ToggleLayerSolo(idx) => {
                let target = usize::from(*idx) % FOLEY_LAYER_COUNT;
                self.document.layers[target].soloed = !self.document.layers[target].soloed;
                outcome.document_changed = true;
                outcome
                    .events
                    .push(FoleyBridgeEvent::SyncDspConfig(Box::new(
                        self.build_dsp_config(None),
                    )));
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyTimelineCanvasAction::ToggleLayerPolarity(idx) => {
                let target = usize::from(*idx) % FOLEY_LAYER_COUNT;
                self.document.layers[target].polarity_invert =
                    !self.document.layers[target].polarity_invert;
                outcome.document_changed = true;
                outcome
                    .events
                    .push(FoleyBridgeEvent::SyncDspConfig(Box::new(
                        self.build_dsp_config(None),
                    )));
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyTimelineCanvasAction::ToggleTransientSnap(enabled) => {
                self.transient_snap_enabled = *enabled;
            }
            FoleyTimelineCanvasAction::DragLayerOffsetMs {
                layer_index,
                offset_ms,
            } => {
                if !offset_ms.is_finite() {
                    return outcome;
                }
                let target = usize::from(*layer_index) % FOLEY_LAYER_COUNT;
                let mut snapped =
                    f64::from(offset_ms.clamp(FOLEY_OFFSET_MIN_MS, FOLEY_OFFSET_MAX_MS));
                if self.transient_snap_enabled
                    && snapped.abs() <= f64::from(FOLEY_SNAP_THRESHOLD_MS)
                {
                    snapped = 0.0;
                }
                self.document.layers[target].offset_ms = snapped;
                outcome.document_changed = true;
                outcome
                    .events
                    .push(FoleyBridgeEvent::SyncDspConfig(Box::new(
                        self.build_dsp_config(None),
                    )));
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyTimelineCanvasAction::DragLayerFadeMs {
                layer_index,
                is_fade_in,
                duration_ms,
            } => {
                if !duration_ms.is_finite() {
                    return outcome;
                }
                let target = usize::from(*layer_index) % FOLEY_LAYER_COUNT;
                let layer = &mut self.document.layers[target];
                let clip_dur = (layer.trim_end_ms - layer.trim_start_ms).max(1.0);
                if *is_fade_in {
                    let max_fade = (clip_dur - layer.fade_out_ms).max(0.0);
                    layer.fade_in_ms = f64::from(*duration_ms).clamp(0.0, max_fade);
                } else {
                    let max_fade = (clip_dur - layer.fade_in_ms).max(0.0);
                    layer.fade_out_ms = f64::from(*duration_ms).clamp(0.0, max_fade);
                }
                outcome.document_changed = true;
                outcome
                    .events
                    .push(FoleyBridgeEvent::SyncDspConfig(Box::new(
                        self.build_dsp_config(None),
                    )));
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyTimelineCanvasAction::AutoAlignLayerPhase(idx) => {
                let target = (*idx) % (FOLEY_LAYER_COUNT as u8);
                outcome
                    .events
                    .push(FoleyBridgeEvent::RequestAutoPhaseAlign {
                        layer_index: target,
                    });
            }
            FoleyTimelineCanvasAction::TriggerAuditionComposite => {
                self.push_audition_events(self.active_variation_index, &mut outcome);
            }
        }
        outcome
    }

    pub fn apply_variation_action(
        &mut self,
        action: &FoleyVariationPanelAction,
    ) -> FoleyBridgeDispatchOutcome {
        let mut outcome = FoleyBridgeDispatchOutcome::default();
        let layer_idx = self.selected_layer_index % FOLEY_LAYER_COUNT;
        match action {
            FoleyVariationPanelAction::UpdateRangeSlider {
                param_slot,
                min_norm,
                max_norm,
            } => {
                if !min_norm.is_finite() || !max_norm.is_finite() {
                    return outcome;
                }
                let lo = f64::from(min_norm.clamp(0.0, 1.0));
                let hi = f64::from(max_norm.clamp(0.0, 1.0));
                let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
                let spec = &mut self.document.layers[layer_idx].randomize;
                match param_slot {
                    0 => {
                        spec.pitch_semitones = slider_norm_to_jitter(
                            lo,
                            hi,
                            PITCH_JITTER_MIN,
                            PITCH_JITTER_MAX,
                            spec.pitch_semitones.distribution,
                        );
                    }
                    1 => {
                        spec.gain_db = slider_norm_to_jitter(
                            lo,
                            hi,
                            GAIN_JITTER_MIN,
                            GAIN_JITTER_MAX,
                            spec.gain_db.distribution,
                        );
                    }
                    2 => {
                        spec.time_offset_ms = slider_norm_to_jitter(
                            lo,
                            hi,
                            TIME_JITTER_MIN,
                            TIME_JITTER_MAX,
                            spec.time_offset_ms.distribution,
                        );
                    }
                    _ => {
                        spec.filter_cutoff_octaves = slider_norm_to_jitter(
                            lo,
                            hi,
                            FILTER_JITTER_MIN,
                            FILTER_JITTER_MAX,
                            spec.filter_cutoff_octaves.distribution,
                        );
                    }
                }
                outcome.document_changed = true;
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyVariationPanelAction::ToggleLayerSeedLock => {
                let lock = &mut self.document.layers[layer_idx].randomize.seed_locked;
                *lock = !*lock;
                outcome.document_changed = true;
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyVariationPanelAction::RerollUnlockedVariations => {
                let _ = self.document.reroll_unlocked_seed();
                self.last_consistency_report = None;
                outcome.document_changed = true;
                self.push_audition_events(self.active_variation_index, &mut outcome);
                outcome.events.push(FoleyBridgeEvent::PersistDocument);
            }
            FoleyVariationPanelAction::AuditionNextVariation => {
                let limit = self.batch_config.variation_count.max(1);
                let next_idx = (self.active_variation_index + 1) % limit;
                self.active_variation_index = next_idx;
                self.push_audition_events(next_idx, &mut outcome);
            }
            FoleyVariationPanelAction::AuditionVariationIndex(idx) => {
                let clamped = (*idx).min((MAX_FOLEY_VARIATIONS - 1) as u16);
                self.active_variation_index = clamped;
                self.push_audition_events(clamped, &mut outcome);
            }
            FoleyVariationPanelAction::SelectUcsCategory(cat_id) => {
                if let Some(entry) = lookup_ucs_category(cat_id) {
                    self.document.ucs_category_id = entry.cat_id.to_string();
                    self.last_consistency_report = None;
                    outcome.document_changed = true;
                    outcome.events.push(FoleyBridgeEvent::PersistDocument);
                }
            }
            FoleyVariationPanelAction::SelectBatchCount(count) => {
                self.batch_config.variation_count = match *count {
                    8 => 8,
                    16 => 16,
                    _ => 32,
                };
                if self.active_variation_index >= self.batch_config.variation_count {
                    self.active_variation_index = 0;
                }
                self.last_consistency_report = None;
            }
            FoleyVariationPanelAction::TriggerBatchRenderExport => {
                if let Ok(jobs) = self.build_batch_schedule() {
                    outcome
                        .events
                        .push(FoleyBridgeEvent::RequestBatchRenderExport {
                            jobs,
                            config: self.batch_config,
                        });
                }
            }
        }
        outcome
    }

    fn push_audition_events(&self, variation_index: u16, outcome: &mut FoleyBridgeDispatchOutcome) {
        let resolved = self.document.resolve_variation(variation_index).ok();
        let dsp_cfg = self.build_dsp_config(resolved.as_ref());
        let derived_seed = resolved
            .as_ref()
            .map_or(self.document.master_seed, |v| v.derived_seed);
        let sub_velocity = if dsp_cfg.sub_synth.enabled { 1.0 } else { 0.0 };
        self.lock_free
            .request_audition_trigger(variation_index, derived_seed, sub_velocity as f32);
        outcome
            .events
            .push(FoleyBridgeEvent::SyncDspConfig(Box::new(dsp_cfg)));
        outcome.events.push(FoleyBridgeEvent::TriggerAudition {
            variation_index,
            derived_seed,
            sub_velocity,
        });
    }
}

#[must_use]
pub fn jitter_to_slider_vm(
    range: ParamJitterRange,
    bound_min: f64,
    bound_max: f64,
    label_zh: &'static str,
    unit_zh: &'static str,
) -> RangeSliderVm {
    let span = (bound_max - bound_min).max(1e-6);
    let min_val = sanitize_f64_or(range.min_delta, 0.0).clamp(bound_min, bound_max);
    let max_val = sanitize_f64_or(range.max_delta, 0.0).clamp(min_val, bound_max);
    let min_norm = ((min_val - bound_min) / span).clamp(0.0, 1.0) as f32;
    let max_norm = ((max_val - bound_min) / span).clamp(min_norm as f64, 1.0) as f32;
    RangeSliderVm {
        min_norm,
        max_norm,
        enabled: range.enabled,
        label_zh,
        value_summary_zh: format!("{min_val:+.1} 至 {max_val:+.1} {unit_zh}"),
    }
}

#[must_use]
pub fn slider_norm_to_jitter(
    min_norm: f64,
    max_norm: f64,
    bound_min: f64,
    bound_max: f64,
    distribution: RandomDistributionKind,
) -> ParamJitterRange {
    let span = (bound_max - bound_min).max(1e-6);
    let lo = bound_min + min_norm.clamp(0.0, 1.0) * span;
    let hi = bound_min + max_norm.clamp(0.0, 1.0) * span;
    let (min_delta, max_delta) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    ParamJitterRange {
        min_delta,
        max_delta,
        enabled: (max_delta - min_delta).abs() > 1e-6 || min_delta.abs() > 1e-6,
        distribution,
    }
}

fn consistency_verdict_code(verdict: ConsistencyVerdict) -> u8 {
    match verdict {
        ConsistencyVerdict::Pass => 0,
        ConsistencyVerdict::Warn => 1,
        ConsistencyVerdict::Fail => 2,
    }
}

fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() {
        sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        DEFAULT_FOLEY_SAMPLE_RATE_HZ
    }
}

fn sanitize_f64_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

fn sanitize_f32_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

fn default_batch_schedule_config(sample_rate_hz: f64) -> FoleyBatchScheduleConfig {
    FoleyBatchScheduleConfig {
        variation_count: 16,
        sample_rate_hz: sample_rate_hz.round().clamp(8_000.0, 384_000.0) as u32,
        bit_depth: 24,
        normalize_mode: BatchNormalizeMode::IntegratedLufsWithCeiling,
        target_lufs: -16.0,
        true_peak_ceiling_dbtp: -1.0,
        max_allowed_lufs_spread_lu: 2.0,
        tail_pad_ms: 120.0,
    }
}

fn fallback_foley_document() -> FoleyStudioDocument {
    use std::collections::BTreeSet;
    use unbound_daw_core::foley_layer_model::{FoleyLayerSpec, FOLEY_STUDIO_SCHEMA_VERSION};
    FoleyStudioDocument {
        schema_version: FOLEY_STUDIO_SCHEMA_VERSION,
        patch_name_zh: "默认拟音分层工程".to_string(),
        master_seed: 0x000F_01E9_2026_0001,
        min_variation_distance: 0.08,
        layers: [
            FoleyLayerSpec::new_default(FoleyLayerRole::Onset, 120.0),
            FoleyLayerSpec::new_default(FoleyLayerRole::Body, 260.0),
            FoleyLayerSpec::new_default(FoleyLayerRole::Tail, 400.0),
            FoleyLayerSpec::new_default(FoleyLayerRole::SubImpact, 320.0),
        ],
        sub_start_hz: 140.0,
        sub_end_hz: 40.0,
        sub_pitch_decay_ms: 60.0,
        sub_amp_decay_ms: 350.0,
        sub_harmonic_drive: 0.35,
        ucs_category_id: "FOLYPROP".to_string(),
        fx_name_slug: "DefaultImpact".to_string(),
        creator_id: "UBD".to_string(),
        source_id: "FOLEY".to_string(),
        custom_tags: BTreeSet::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::studio_theme::ssot::DawThemeId;
    use unbound_daw_dsp::RenderSeed;

    #[test]
    fn bridge_initializes_from_preset_and_builds_valid_dsp_config() {
        let bridge = FoleyStudioBridge::new_default();
        assert!(bridge.document().validate().is_ok());
        let dsp_cfg = bridge.build_dsp_config(None);
        assert!(dsp_cfg.validate().is_ok());
        assert!((dsp_cfg.sample_rate_hz - 48_000.0).abs() < 1e-6);
        let tones = bridge.build_layer_tone_configs(None);
        for tone in tones {
            assert!(tone.validate(dsp_cfg.sample_rate_hz).is_ok());
        }
    }

    #[test]
    fn dsp_parameter_mapping_respects_solo_mute_and_relative_delay_clamping() {
        let mut bridge = FoleyStudioBridge::new_default();
        let _ = bridge.apply_timeline_action(&FoleyTimelineCanvasAction::DragLayerOffsetMs {
            layer_index: 0,
            offset_ms: -20.0,
        });
        let _ = bridge.apply_timeline_action(&FoleyTimelineCanvasAction::DragLayerOffsetMs {
            layer_index: 1,
            offset_ms: -15.0,
        });
        let _ = bridge.apply_timeline_action(&FoleyTimelineCanvasAction::ToggleLayerSolo(1));

        let dsp_cfg = bridge.build_dsp_config(None);
        assert!(dsp_cfg.validate().is_ok());
        assert_eq!(dsp_cfg.layers[0].gain_linear, 0.0);
        assert!(dsp_cfg.layers[1].gain_linear > 0.0);
        assert_eq!(dsp_cfg.layers[2].gain_linear, 0.0);
        assert_eq!(dsp_cfg.layers[3].gain_linear, 0.0);
        assert!(!dsp_cfg.sub_synth.enabled);
        assert!((dsp_cfg.layers[0].delay_samples_frac - 0.0).abs() < 1e-6);
        assert!((dsp_cfg.layers[1].delay_samples_frac - 240.0).abs() < 1e-3);
    }

    #[test]
    fn dsp_config_applies_to_live_foley_impact_engine_without_error() -> Result<(), String> {
        let bridge = FoleyStudioBridge::new_default();
        let variation = bridge
            .document()
            .resolve_variation(2)
            .map_err(|err| format!("preset variation resolution failed: {err:?}"))?;
        let dsp_cfg = bridge.build_dsp_config(Some(&variation));
        let mut engine = FoleyImpactEngine::new(dsp_cfg, RenderSeed::new(variation.derived_seed))
            .map_err(|err| format!("FoleyImpactEngine::new failed: {err:?}"))?;
        bridge
            .apply_dsp_to_engine(&mut engine, Some(&variation))
            .map_err(|err| format!("apply_dsp_to_engine failed: {err:?}"))?;
        engine.trigger_sub_impact(0.85);
        let silence = [0.0_f32; 64];
        let mut out_l = [0.0_f32; 64];
        let mut out_r = [0.0_f32; 64];
        engine
            .process_block(
                [&silence, &silence, &silence, &silence],
                [&silence, &silence, &silence, &silence],
                &mut out_l,
                &mut out_r,
            )
            .map_err(|err| format!("process_block failed: {err:?}"))?;
        Ok(())
    }

    #[test]
    fn sync_views_populates_timeline_and_variation_panel_from_document_and_telemetry() {
        let bridge = FoleyStudioBridge::new_default();
        bridge.lock_free().publish_telemetry(FoleyImpactTelemetry {
            layer_peak_linear: [0.91, 0.72, 0.44, 0.83],
            output_sample_peak_dbfs: -1.6,
            output_true_peak_dbtp: -1.15,
            limiter_gain_reduction_db: 2.3,
            sub_synth_active: true,
        });

        let mut timeline = FoleyTimelineCanvasState::new(DawThemeId::Dark);
        let mut panel = FoleyVariationPanelState::default();
        bridge.sync_views(&mut timeline, &mut panel);

        assert!((timeline.composite_true_peak_dbtp - (-1.15)).abs() < 1e-4);
        assert!((timeline.limiter_gr_db - 2.3).abs() < 1e-4);
        assert!((timeline.layers[0].peak_level_norm - 0.91).abs() < 1e-4);
        assert!((timeline.layers[3].peak_level_norm - 0.83).abs() < 1e-4);
        assert_eq!(panel.master_seed, bridge.document().master_seed);
        assert_eq!(panel.batch_count_option, 16);
        assert_eq!(panel.variations.len(), 16);
        assert!(panel.full_filename_preview.ends_with("_v01.wav"));
    }

    #[test]
    fn timeline_actions_mutate_document_with_transient_snap_and_fade_clamping() {
        let mut bridge = FoleyStudioBridge::new_default();
        let snap_out =
            bridge.apply_timeline_action(&FoleyTimelineCanvasAction::DragLayerOffsetMs {
                layer_index: 0,
                offset_ms: 4.5,
            });
        assert!(snap_out.document_changed);
        assert!((bridge.document().layers[0].offset_ms - 0.0).abs() < 1e-6);

        let _ =
            bridge.apply_timeline_action(&FoleyTimelineCanvasAction::ToggleTransientSnap(false));
        let _ = bridge.apply_timeline_action(&FoleyTimelineCanvasAction::DragLayerOffsetMs {
            layer_index: 0,
            offset_ms: 4.5,
        });
        assert!((bridge.document().layers[0].offset_ms - 4.5).abs() < 1e-6);

        let clip_dur =
            bridge.document().layers[0].trim_end_ms - bridge.document().layers[0].trim_start_ms;
        let _ = bridge.apply_timeline_action(&FoleyTimelineCanvasAction::DragLayerFadeMs {
            layer_index: 0,
            is_fade_in: true,
            duration_ms: (clip_dur * 2.0) as f32,
        });
        let fade_sum =
            bridge.document().layers[0].fade_in_ms + bridge.document().layers[0].fade_out_ms;
        assert!(fade_sum <= clip_dur + 1e-6);
        assert!(bridge.document().validate().is_ok());
    }

    #[test]
    fn variation_slider_action_roundtrips_normalized_ranges_to_core_jitter_spec() {
        let mut bridge = FoleyStudioBridge::new_default();
        let outcome =
            bridge.apply_variation_action(&FoleyVariationPanelAction::UpdateRangeSlider {
                param_slot: 0,
                min_norm: 0.25,
                max_norm: 0.75,
            });
        assert!(outcome.document_changed);
        let pitch = bridge.document().layers[0].randomize.pitch_semitones;
        assert!(pitch.enabled);
        assert!((pitch.min_delta - (-12.0)).abs() < 1e-5);
        assert!((pitch.max_delta - 12.0).abs() < 1e-5);

        let mut panel = FoleyVariationPanelState::default();
        bridge.sync_variation_panel(&mut panel);
        assert!((panel.pitch_range.min_norm - 0.25).abs() < 1e-4);
        assert!((panel.pitch_range.max_norm - 0.75).abs() < 1e-4);
        assert!(panel.pitch_range.value_summary_zh.contains("半音"));
    }

    #[test]
    fn audition_actions_convert_to_deterministic_trigger_events_and_lock_free_handoff() {
        let mut bridge = FoleyStudioBridge::new_default();
        let out_next =
            bridge.apply_variation_action(&FoleyVariationPanelAction::AuditionNextVariation);
        assert_eq!(bridge.active_variation_index(), 1);
        assert!(out_next
            .events
            .iter()
            .any(|e| matches!(e, FoleyBridgeEvent::SyncDspConfig(_))));
        let trigger_from_event = out_next.events.iter().find_map(|e| match e {
            FoleyBridgeEvent::TriggerAudition {
                variation_index,
                derived_seed,
                ..
            } => Some((*variation_index, *derived_seed)),
            _ => None,
        });
        let pending = bridge.lock_free().take_pending_audition_trigger();
        assert!(trigger_from_event.is_some());
        assert!(pending.is_some());
        if let (Some((ev_idx, ev_seed)), Some(lf)) = (trigger_from_event, pending) {
            assert_eq!(ev_idx, 1);
            assert_eq!(lf.variation_index, 1);
            assert_eq!(lf.derived_seed, ev_seed);
        }
        assert!(bridge.lock_free().take_pending_audition_trigger().is_none());
    }

    #[test]
    fn reroll_and_seed_lock_preserve_locked_layer_while_updating_master_seed() -> Result<(), String>
    {
        let mut bridge = FoleyStudioBridge::new_default();
        if !bridge.document().layers[0].randomize.seed_locked {
            let _ = bridge.apply_variation_action(&FoleyVariationPanelAction::ToggleLayerSeedLock);
        }
        assert!(bridge.document().layers[0].randomize.seed_locked);
        let seed_before = bridge.document().master_seed;
        let before_var = bridge
            .document()
            .resolve_variation(0)
            .map_err(|err| format!("resolve_variation before reroll failed: {err:?}"))?;

        let reroll_out =
            bridge.apply_variation_action(&FoleyVariationPanelAction::RerollUnlockedVariations);
        assert!(reroll_out.document_changed);
        assert_ne!(bridge.document().master_seed, seed_before);
        let after_var = bridge
            .document()
            .resolve_variation(0)
            .map_err(|err| format!("resolve_variation after reroll failed: {err:?}"))?;
        assert_eq!(before_var.layers[0], after_var.layers[0]);
        Ok(())
    }

    #[test]
    fn ucs_category_selection_and_batch_export_trigger_produce_valid_schedule() {
        let mut bridge = FoleyStudioBridge::new_default();
        let select_out = bridge.apply_variation_action(
            &FoleyVariationPanelAction::SelectUcsCategory("FOLYFEET".to_string()),
        );
        assert!(select_out.document_changed);
        assert_eq!(bridge.document().ucs_category_id, "FOLYFEET");

        let _ = bridge.apply_variation_action(&FoleyVariationPanelAction::SelectBatchCount(8));
        let export_out =
            bridge.apply_variation_action(&FoleyVariationPanelAction::TriggerBatchRenderExport);
        let jobs = export_out.events.iter().find_map(|e| match e {
            FoleyBridgeEvent::RequestBatchRenderExport { jobs, config } => Some((
                jobs.len(),
                config.variation_count,
                jobs[0].output_filename.clone(),
            )),
            _ => None,
        });
        assert!(jobs.is_some());
        if let Some((count, cfg_count, first_name)) = jobs {
            assert_eq!(count, 8);
            assert_eq!(cfg_count, 8);
            assert!(first_name.starts_with("FOLYFEET-"));
            assert!(first_name.ends_with("_v01.wav"));
        }
    }

    #[test]
    fn phase_align_estimate_updates_layer_offset_and_polarity() {
        let mut bridge = FoleyStudioBridge::new_default();
        let initial_offset = bridge.document().layers[1].offset_ms;
        let align_event =
            bridge.apply_timeline_action(&FoleyTimelineCanvasAction::AutoAlignLayerPhase(1));
        assert!(matches!(
            align_event.events.first(),
            Some(FoleyBridgeEvent::RequestAutoPhaseAlign { layer_index: 1 })
        ));

        let changed = bridge.apply_phase_align_estimate(
            1,
            PhaseAlignEstimate {
                optimal_shift_samples: -48,
                invert_polarity: true,
                peak_correlation: 0.96,
                energy_gain_db: 6.1,
            },
        );
        assert!(changed);
        assert!((bridge.document().layers[1].offset_ms - (initial_offset - 1.0)).abs() < 1e-6);
        assert!(bridge.document().layers[1].polarity_invert);
    }

    #[test]
    fn batch_consistency_report_syncs_verdicts_and_metrics_to_variation_matrix(
    ) -> Result<(), String> {
        let mut bridge = FoleyStudioBridge::new_default();
        let _ = bridge.apply_variation_action(&FoleyVariationPanelAction::SelectBatchCount(8));
        let jobs = bridge
            .build_batch_schedule()
            .map_err(|err| format!("build_batch_schedule failed: {err:?}"))?;
        let measurements: Vec<VariationAcousticMeasurement> = jobs
            .iter()
            .map(|job| VariationAcousticMeasurement {
                variation_index: job.variation_index,
                raw_sample_peak_dbfs: -3.2,
                raw_true_peak_dbtp: -2.8,
                raw_integrated_lufs: -16.4 + f64::from(job.variation_index) * 0.1,
                duration_ms: 420.0,
            })
            .collect();
        bridge
            .record_batch_measurements(&jobs, &measurements)
            .map_err(|err| format!("record_batch_measurements failed: {err:?}"))?;

        let mut panel = FoleyVariationPanelState::default();
        bridge.sync_variation_panel(&mut panel);
        assert_eq!(panel.variations.len(), 8);
        assert!(panel.max_true_peak_dbtp <= -0.99);
        assert!(panel.lufs_spread_lu < 2.0);
        Ok(())
    }

    #[test]
    fn static_source_hygiene_redlines_pass() {
        let src = include_str!("foley_studio_bridge.rs");
        let forbidden = [
            concat!("un", "safe"),
            concat!("Hash", "Map"),
            concat!("Hash", "Set"),
            concat!("un", "wrap("),
            concat!("ex", "pect("),
            concat!("pan", "ic!("),
            concat!("to", "do!("),
            concat!("unimple", "mented!("),
        ];
        for token in forbidden {
            assert!(!src.contains(token), "forbidden token detected: {token}");
        }
        let line_comment = concat!("/", "/");
        let block_comment = concat!("/", "*");
        for line in src.lines() {
            let trimmed = line.trim();
            assert!(!trimmed.starts_with(line_comment), "line comment found");
            assert!(!trimmed.starts_with(block_comment), "block comment found");
        }
    }
}
