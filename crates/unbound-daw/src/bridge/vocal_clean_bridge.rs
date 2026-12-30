use std::collections::BTreeMap;

use thiserror::Error;
use unbound_daw_core::vocal_align_comping::{
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, VocalAuditionMode, VocalCleanSegmentOverride,
    VocalSegmentId, VocalSegmentKind, VocalWorkbenchError,
};
use unbound_daw_dsp::vocal_clean_dsp::{
    CompCrossfadeSlice, DEFAULT_BREATH_GAIN_DB, DEFAULT_CROSSFADE_MS, DEFAULT_DE_BREATH_RAMP_MS,
    DEFAULT_DE_ESS_CROSSOVER_HZ, DEFAULT_SIBILANCE_GAIN_DB, DeBreathConfig, DeEssMode,
    DetectedVocalClass, DetectedVocalSegment, DynamicDeEsser, DynamicDeEsserConfig,
    MAX_CROSSFADE_MS, MIN_CROSSFADE_MS, SegmentGainInstruction, VocalCleanAnalyzer,
    VocalCleanDetectConfig, VocalCleanError, VocalCleanProcessor, build_symmetric_crossfade_slices,
    clamp_segment_gain_db, crossfade_frames_for_ms, db_to_linear, equal_power_fade_in,
    equal_power_fade_out,
};

pub const DEFAULT_CLEAN_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_CLEAN_MAX_BLOCK_FRAMES: usize = 512;
pub const DEFAULT_DE_ESS_THRESHOLD_DBFS: f32 = -24.0;
pub const MIN_DE_ESS_THRESHOLD_DBFS: f32 = -60.0;
pub const MAX_DE_ESS_THRESHOLD_DBFS: f32 = 0.0;
pub const DEFAULT_DE_ESS_RATIO: f32 = 4.0;
pub const MIN_DE_ESS_RATIO: f32 = 1.0;
pub const MAX_DE_ESS_RATIO: f32 = 20.0;
pub const DEFAULT_DE_ESS_MAX_REDUCTION_DB: f32 = 12.0;
pub const MIN_DE_ESS_MAX_REDUCTION_DB: f32 = 0.0;
pub const MAX_DE_ESS_MAX_REDUCTION_DB: f32 = 36.0;
pub const MIN_DE_ESS_CROSSOVER_HZ: f32 = 1_500.0;
pub const MAX_DE_ESS_CROSSOVER_HZ: f32 = 16_000.0;
pub const DEFAULT_DE_ESS_ATTACK_MS: f32 = 1.5;
pub const DEFAULT_DE_ESS_RELEASE_MS: f32 = 35.0;
pub const MIN_DE_BREATH_RAMP_MS: f32 = 0.5;
pub const MAX_DE_BREATH_RAMP_MS: f32 = 50.0;
pub const DEFAULT_AB_HISTORY_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum VocalCleanBridgeError {
    #[error("人声清洗检测参数无效：{0}")]
    Dsp(#[from] VocalCleanError),
    #[error("人声工作台状态无效：{0}")]
    Core(#[from] VocalWorkbenchError),
    #[error("采样率超出有效范围：{0} 赫兹（支持 8000 至 384000 赫兹）")]
    InvalidSampleRate(u32),
    #[error("齿音分频点超出有效范围：{0:.1} 赫兹")]
    InvalidCrossoverHz(f32),
    #[error("分段帧区间无效：起始 {start_frame} 必须小于结束 {end_frame}")]
    InvalidSegmentRange { start_frame: u64, end_frame: u64 },
    #[error("未找到指定的人声清洗分段：{0}")]
    UnknownSegmentId(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum VocalCleanSlot {
    #[default]
    A,
    B,
}

impl VocalCleanSlot {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::A => "方案 A",
            Self::B => "方案 B",
        }
    }

    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VocalCleanDeEssModeSnapshot {
    #[default]
    SplitBand,
    Broadband,
}

impl VocalCleanDeEssModeSnapshot {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SplitBand => "分频动态压限",
            Self::Broadband => "宽带动态压限",
        }
    }

    #[must_use]
    pub const fn to_dsp_mode(self) -> DeEssMode {
        match self {
            Self::SplitBand => DeEssMode::SplitBand,
            Self::Broadband => DeEssMode::Broadband,
        }
    }

    #[must_use]
    pub const fn from_dsp_mode(mode: DeEssMode) -> Self {
        match mode {
            DeEssMode::SplitBand => Self::SplitBand,
            DeEssMode::Broadband => Self::Broadband,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalCleanParamSnapshot {
    pub sample_rate: u32,
    pub breath_gain_db: f32,
    pub breath_ramp_ms: f32,
    pub breath_bypassed: bool,
    pub sibilance_gain_db: f32,
    pub sibilance_bypassed: bool,
    pub de_ess_crossover_hz: f32,
    pub de_ess_threshold_dbfs: f32,
    pub de_ess_ratio: f32,
    pub de_ess_max_reduction_db: f32,
    pub de_ess_attack_ms: f32,
    pub de_ess_release_ms: f32,
    pub de_ess_mode: VocalCleanDeEssModeSnapshot,
    pub crossfade_ms: f32,
    pub crossfade_frames: u32,
    pub audition_mode: VocalAuditionMode,
}

impl VocalCleanParamSnapshot {
    #[must_use]
    pub fn default_for_sample_rate(sample_rate: u32) -> Self {
        let sr = sample_rate.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let crossfade_frames = crossfade_frames_for_ms(sr, DEFAULT_CROSSFADE_MS);
        Self {
            sample_rate: sr,
            breath_gain_db: DEFAULT_BREATH_GAIN_DB,
            breath_ramp_ms: DEFAULT_DE_BREATH_RAMP_MS,
            breath_bypassed: false,
            sibilance_gain_db: DEFAULT_SIBILANCE_GAIN_DB,
            sibilance_bypassed: false,
            de_ess_crossover_hz: DEFAULT_DE_ESS_CROSSOVER_HZ,
            de_ess_threshold_dbfs: DEFAULT_DE_ESS_THRESHOLD_DBFS,
            de_ess_ratio: DEFAULT_DE_ESS_RATIO,
            de_ess_max_reduction_db: DEFAULT_DE_ESS_MAX_REDUCTION_DB,
            de_ess_attack_ms: DEFAULT_DE_ESS_ATTACK_MS,
            de_ess_release_ms: DEFAULT_DE_ESS_RELEASE_MS,
            de_ess_mode: VocalCleanDeEssModeSnapshot::SplitBand,
            crossfade_ms: DEFAULT_CROSSFADE_MS,
            crossfade_frames,
            audition_mode: VocalAuditionMode::CompResult,
        }
    }

    #[must_use]
    pub fn clamped(self) -> Self {
        let sr = self
            .sample_rate
            .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let max_nyquist_fc = (sr as f32 * 0.45).max(MIN_DE_ESS_CROSSOVER_HZ);
        let crossfade_ms = clamp_finite_f32(
            self.crossfade_ms,
            MIN_CROSSFADE_MS,
            MAX_CROSSFADE_MS,
            DEFAULT_CROSSFADE_MS,
        );
        Self {
            sample_rate: sr,
            breath_gain_db: clamp_segment_gain_db(self.breath_gain_db),
            breath_ramp_ms: clamp_finite_f32(
                self.breath_ramp_ms,
                MIN_DE_BREATH_RAMP_MS,
                MAX_DE_BREATH_RAMP_MS,
                DEFAULT_DE_BREATH_RAMP_MS,
            ),
            breath_bypassed: self.breath_bypassed,
            sibilance_gain_db: clamp_segment_gain_db(self.sibilance_gain_db),
            sibilance_bypassed: self.sibilance_bypassed,
            de_ess_crossover_hz: clamp_finite_f32(
                self.de_ess_crossover_hz,
                MIN_DE_ESS_CROSSOVER_HZ,
                MAX_DE_ESS_CROSSOVER_HZ.min(max_nyquist_fc),
                DEFAULT_DE_ESS_CROSSOVER_HZ.min(max_nyquist_fc),
            ),
            de_ess_threshold_dbfs: clamp_finite_f32(
                self.de_ess_threshold_dbfs,
                MIN_DE_ESS_THRESHOLD_DBFS,
                MAX_DE_ESS_THRESHOLD_DBFS,
                DEFAULT_DE_ESS_THRESHOLD_DBFS,
            ),
            de_ess_ratio: clamp_finite_f32(
                self.de_ess_ratio,
                MIN_DE_ESS_RATIO,
                MAX_DE_ESS_RATIO,
                DEFAULT_DE_ESS_RATIO,
            ),
            de_ess_max_reduction_db: clamp_finite_f32(
                self.de_ess_max_reduction_db,
                MIN_DE_ESS_MAX_REDUCTION_DB,
                MAX_DE_ESS_MAX_REDUCTION_DB,
                DEFAULT_DE_ESS_MAX_REDUCTION_DB,
            ),
            de_ess_attack_ms: clamp_finite_f32(
                self.de_ess_attack_ms,
                0.1,
                50.0,
                DEFAULT_DE_ESS_ATTACK_MS,
            ),
            de_ess_release_ms: clamp_finite_f32(
                self.de_ess_release_ms,
                5.0,
                250.0,
                DEFAULT_DE_ESS_RELEASE_MS,
            ),
            de_ess_mode: self.de_ess_mode,
            crossfade_ms,
            crossfade_frames: crossfade_frames_for_ms(sr, crossfade_ms),
            audition_mode: self.audition_mode,
        }
    }

    #[must_use]
    pub fn to_de_breath_config(self) -> DeBreathConfig {
        let valid = self.clamped();
        DeBreathConfig {
            ramp_ms: valid.breath_ramp_ms,
            default_gain_db: valid.breath_gain_db,
        }
    }

    #[must_use]
    pub fn to_de_esser_config(self) -> DynamicDeEsserConfig {
        let valid = self.clamped();
        DynamicDeEsserConfig {
            crossover_hz: valid.de_ess_crossover_hz,
            threshold_dbfs: valid.de_ess_threshold_dbfs,
            ratio: valid.de_ess_ratio,
            max_reduction_db: valid.de_ess_max_reduction_db,
            attack_ms: valid.de_ess_attack_ms,
            release_ms: valid.de_ess_release_ms,
            mode: valid.de_ess_mode.to_dsp_mode(),
        }
    }
}

impl Default for VocalCleanParamSnapshot {
    fn default() -> Self {
        Self::default_for_sample_rate(DEFAULT_CLEAN_SAMPLE_RATE_HZ)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalClassConfidenceTelemetry {
    pub class_label_zh: &'static str,
    pub segment_count: usize,
    pub total_frames: u64,
    pub duration_ratio: f32,
    pub confidence: f32,
    pub mean_zcr: f32,
    pub mean_hf_ratio: f32,
    pub mean_hnr_db: f32,
    pub peak_dbfs: f32,
}

impl VocalClassConfidenceTelemetry {
    #[must_use]
    pub const fn empty(class: DetectedVocalClass) -> Self {
        Self {
            class_label_zh: detected_class_label_zh(class),
            segment_count: 0,
            total_frames: 0,
            duration_ratio: 0.0,
            confidence: 0.0,
            mean_zcr: 0.0,
            mean_hf_ratio: 0.0,
            mean_hnr_db: 0.0,
            peak_dbfs: -240.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalCleanTelemetrySnapshot {
    pub total_frames: u64,
    pub segment_count: usize,
    pub vowel: VocalClassConfidenceTelemetry,
    pub breath: VocalClassConfidenceTelemetry,
    pub sibilance: VocalClassConfidenceTelemetry,
    pub unvoiced_other: VocalClassConfidenceTelemetry,
    pub silence: VocalClassConfidenceTelemetry,
    pub overall_confidence: f32,
    pub summary_zh: String,
}

impl Default for VocalCleanTelemetrySnapshot {
    fn default() -> Self {
        Self {
            total_frames: 0,
            segment_count: 0,
            vowel: VocalClassConfidenceTelemetry::empty(DetectedVocalClass::Vowel),
            breath: VocalClassConfidenceTelemetry::empty(DetectedVocalClass::Breath),
            sibilance: VocalClassConfidenceTelemetry::empty(DetectedVocalClass::Sibilance),
            unvoiced_other: VocalClassConfidenceTelemetry::empty(DetectedVocalClass::UnvoicedOther),
            silence: VocalClassConfidenceTelemetry::empty(DetectedVocalClass::Silence),
            overall_confidence: 0.0,
            summary_zh: "尚未执行人声三分类分析".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickSwipeCrossfadeSnapshot {
    pub sample_rate: u32,
    pub crossfade_ms: f32,
    pub crossfade_frames: u32,
    pub slice_count: usize,
    pub max_power_error: f64,
    pub slices: Vec<CompCrossfadeSlice>,
}

impl QuickSwipeCrossfadeSnapshot {
    #[must_use]
    pub fn empty_for_params(sample_rate: u32, crossfade_ms: f32) -> Self {
        let sr = sample_rate.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let safe_ms = clamp_finite_f32(
            crossfade_ms,
            MIN_CROSSFADE_MS,
            MAX_CROSSFADE_MS,
            DEFAULT_CROSSFADE_MS,
        );
        let frames = crossfade_frames_for_ms(sr, safe_ms);
        Self {
            sample_rate: sr,
            crossfade_ms: safe_ms,
            crossfade_frames: frames,
            slice_count: 0,
            max_power_error: measure_equal_power_max_error(frames),
            slices: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalCleanBridgeStatus {
    pub active_slot: VocalCleanSlot,
    pub active_slot_label_zh: &'static str,
    pub audition_mode_label_zh: &'static str,
    pub breath_gain_db: f32,
    pub sibilance_gain_db: f32,
    pub de_ess_crossover_hz: f32,
    pub de_ess_threshold_dbfs: f32,
    pub de_ess_mode_label_zh: &'static str,
    pub crossfade_ms: f32,
    pub crossfade_frames: u32,
    pub segment_override_count: usize,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub last_message_zh: String,
}

#[derive(Debug, Clone, Copy, Default)]
struct ClassAccumulator {
    segment_count: usize,
    total_frames: u64,
    weighted_confidence: f64,
    weighted_zcr: f64,
    weighted_hf_ratio: f64,
    weighted_hnr_db: f64,
    peak_dbfs: f32,
}

impl ClassAccumulator {
    fn push(&mut self, seg: &DetectedVocalSegment, confidence: f32) {
        let frames = seg.end_frame.saturating_sub(seg.start_frame);
        let weight = frames.max(1) as f64;
        self.segment_count = self.segment_count.saturating_add(1);
        self.total_frames = self.total_frames.saturating_add(frames);
        self.weighted_confidence += f64::from(confidence) * weight;
        self.weighted_zcr += f64::from(sanitize_finite_f32(seg.mean_zcr, 0.0)) * weight;
        self.weighted_hf_ratio += f64::from(sanitize_finite_f32(seg.mean_hf_ratio, 0.0)) * weight;
        self.weighted_hnr_db += f64::from(sanitize_finite_f32(seg.mean_hnr_db, 0.0)) * weight;
        let peak = sanitize_finite_f32(seg.peak_dbfs, -240.0);
        if self.segment_count == 1 || peak > self.peak_dbfs {
            self.peak_dbfs = peak;
        }
    }

    fn finalize(
        self,
        class: DetectedVocalClass,
        total_frames: u64,
    ) -> VocalClassConfidenceTelemetry {
        if self.segment_count == 0 {
            return VocalClassConfidenceTelemetry::empty(class);
        }
        let denom = self.total_frames.max(self.segment_count as u64) as f64;
        let duration_ratio = if total_frames > 0 {
            ((self.total_frames as f64) / (total_frames as f64)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        VocalClassConfidenceTelemetry {
            class_label_zh: detected_class_label_zh(class),
            segment_count: self.segment_count,
            total_frames: self.total_frames,
            duration_ratio,
            confidence: (self.weighted_confidence / denom).clamp(0.0, 1.0) as f32,
            mean_zcr: (self.weighted_zcr / denom).clamp(0.0, 1.0) as f32,
            mean_hf_ratio: (self.weighted_hf_ratio / denom).clamp(0.0, 1.0) as f32,
            mean_hnr_db: (self.weighted_hnr_db / denom) as f32,
            peak_dbfs: self.peak_dbfs,
        }
    }
}

#[inline]
fn sanitize_finite_f32(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[inline]
fn clamp_finite_f32(value: f32, min_val: f32, max_val: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        fallback
    }
}

#[must_use]
pub const fn detected_class_label_zh(class: DetectedVocalClass) -> &'static str {
    match class {
        DetectedVocalClass::Vowel => "元音",
        DetectedVocalClass::Breath => "呼吸音",
        DetectedVocalClass::Sibilance => "齿音",
        DetectedVocalClass::UnvoicedOther => "其他清音",
        DetectedVocalClass::Silence => "静音",
    }
}

#[must_use]
pub const fn detected_class_to_core_kind(class: DetectedVocalClass) -> Option<VocalSegmentKind> {
    match class {
        DetectedVocalClass::Vowel => Some(VocalSegmentKind::Vowel),
        DetectedVocalClass::Breath => Some(VocalSegmentKind::Breath),
        DetectedVocalClass::Sibilance => Some(VocalSegmentKind::Sibilance),
        DetectedVocalClass::UnvoicedOther => Some(VocalSegmentKind::UnvoicedOther),
        DetectedVocalClass::Silence => None,
    }
}

#[must_use]
pub fn core_kind_to_detected_class(kind: VocalSegmentKind) -> DetectedVocalClass {
    match kind {
        VocalSegmentKind::Vowel => DetectedVocalClass::Vowel,
        VocalSegmentKind::Breath => DetectedVocalClass::Breath,
        VocalSegmentKind::Sibilance => DetectedVocalClass::Sibilance,
        VocalSegmentKind::UnvoicedOther => DetectedVocalClass::UnvoicedOther,
    }
}

#[must_use]
pub fn compute_segment_confidence(seg: &DetectedVocalSegment) -> f32 {
    let zcr = sanitize_finite_f32(seg.mean_zcr, 0.0).clamp(0.0, 1.0);
    let hfr = sanitize_finite_f32(seg.mean_hf_ratio, 0.0).clamp(0.0, 1.0);
    let hnr = sanitize_finite_f32(seg.mean_hnr_db, 0.0);
    let peak = sanitize_finite_f32(seg.peak_dbfs, -240.0);

    match seg.class {
        DetectedVocalClass::Vowel => {
            let hnr_score = ((hnr - 4.0) / 14.0).clamp(0.0, 1.0);
            let hfr_score = (1.0 - (hfr / 0.5).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            (0.65 * hnr_score + 0.35 * hfr_score).clamp(0.0, 1.0)
        }
        DetectedVocalClass::Sibilance => {
            let hfr_score = ((hfr - 0.25) / 0.45).clamp(0.0, 1.0);
            let zcr_score = ((zcr - 0.14) / 0.28).clamp(0.0, 1.0);
            let hnr_score = (1.0 - ((hnr - 1.0) / 8.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            (0.45 * hfr_score + 0.35 * zcr_score + 0.20 * hnr_score).clamp(0.0, 1.0)
        }
        DetectedVocalClass::Breath => {
            let level_score = if (-55.0..=-18.0).contains(&peak) {
                1.0
            } else {
                0.35
            };
            let hnr_score = (1.0 - ((hnr - 0.0) / 6.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let band_center = 1.0 - ((hfr - 0.25).abs() / 0.25).clamp(0.0, 1.0);
            (0.40 * level_score + 0.35 * hnr_score + 0.25 * band_center).clamp(0.0, 1.0)
        }
        DetectedVocalClass::Silence => ((-55.0 - peak) / 25.0).clamp(0.2, 1.0),
        DetectedVocalClass::UnvoicedOther => 0.55,
    }
}

#[must_use]
pub fn build_telemetry_from_segments(
    segments: &[DetectedVocalSegment],
    total_frames: u64,
) -> VocalCleanTelemetrySnapshot {
    let mut vowel_acc = ClassAccumulator::default();
    let mut breath_acc = ClassAccumulator::default();
    let mut sibilance_acc = ClassAccumulator::default();
    let mut other_acc = ClassAccumulator::default();
    let mut silence_acc = ClassAccumulator::default();
    let mut total_weight = 0.0_f64;
    let mut weighted_conf_sum = 0.0_f64;

    for seg in segments {
        let conf = compute_segment_confidence(seg);
        let frames = seg.end_frame.saturating_sub(seg.start_frame);
        let weight = frames.max(1) as f64;
        total_weight += weight;
        weighted_conf_sum += f64::from(conf) * weight;
        match seg.class {
            DetectedVocalClass::Vowel => vowel_acc.push(seg, conf),
            DetectedVocalClass::Breath => breath_acc.push(seg, conf),
            DetectedVocalClass::Sibilance => sibilance_acc.push(seg, conf),
            DetectedVocalClass::UnvoicedOther => other_acc.push(seg, conf),
            DetectedVocalClass::Silence => silence_acc.push(seg, conf),
        }
    }

    let inferred_total =
        total_frames.max(segments.iter().map(|seg| seg.end_frame).max().unwrap_or(0));
    let vowel = vowel_acc.finalize(DetectedVocalClass::Vowel, inferred_total);
    let breath = breath_acc.finalize(DetectedVocalClass::Breath, inferred_total);
    let sibilance = sibilance_acc.finalize(DetectedVocalClass::Sibilance, inferred_total);
    let unvoiced_other = other_acc.finalize(DetectedVocalClass::UnvoicedOther, inferred_total);
    let silence = silence_acc.finalize(DetectedVocalClass::Silence, inferred_total);
    let overall_confidence = if total_weight > 0.0 {
        (weighted_conf_sum / total_weight).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let summary_zh = format!(
        "共检测 {} 段：元音 {} 段、呼吸音 {} 段、齿音 {} 段，综合置信度 {:.1}%",
        segments.len(),
        vowel.segment_count,
        breath.segment_count,
        sibilance.segment_count,
        overall_confidence * 100.0
    );

    VocalCleanTelemetrySnapshot {
        total_frames: inferred_total,
        segment_count: segments.len(),
        vowel,
        breath,
        sibilance,
        unvoiced_other,
        silence,
        overall_confidence,
        summary_zh,
    }
}

#[must_use]
pub fn measure_equal_power_max_error(fade_frames: u32) -> f64 {
    if fade_frames < 2 {
        return 0.0;
    }
    let mut max_err = 0.0_f64;
    for pos in 0..u64::from(fade_frames) {
        let g_in = equal_power_fade_in(pos, fade_frames);
        let g_out = equal_power_fade_out(pos, fade_frames);
        let power = g_in * g_in + g_out * g_out;
        let err = (power - 1.0).abs();
        if err > max_err {
            max_err = err;
        }
    }
    max_err
}

#[must_use]
pub fn build_crossfade_snapshot(
    regions: &[(usize, u64, u64)],
    sample_rate: u32,
    crossfade_ms: f32,
) -> QuickSwipeCrossfadeSnapshot {
    let sr = sample_rate.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let safe_ms = clamp_finite_f32(
        crossfade_ms,
        MIN_CROSSFADE_MS,
        MAX_CROSSFADE_MS,
        DEFAULT_CROSSFADE_MS,
    );
    let crossfade_frames = crossfade_frames_for_ms(sr, safe_ms);
    let slices = build_symmetric_crossfade_slices(regions, crossfade_frames);
    let max_power_error = slices
        .iter()
        .map(|slice| slice.fade_in_frames.max(slice.fade_out_frames))
        .fold(
            measure_equal_power_max_error(crossfade_frames),
            |acc, frames| acc.max(measure_equal_power_max_error(frames)),
        );

    QuickSwipeCrossfadeSnapshot {
        sample_rate: sr,
        crossfade_ms: safe_ms,
        crossfade_frames,
        slice_count: slices.len(),
        max_power_error,
        slices,
    }
}

pub struct VocalCleanBridge {
    params: VocalCleanParamSnapshot,
    slot_a: VocalCleanParamSnapshot,
    slot_b: VocalCleanParamSnapshot,
    active_slot: VocalCleanSlot,
    analyzer: VocalCleanAnalyzer,
    processor: VocalCleanProcessor,
    de_esser: DynamicDeEsser,
    detected_segments: Vec<DetectedVocalSegment>,
    overrides: BTreeMap<VocalSegmentId, VocalCleanSegmentOverride>,
    next_segment_id: u64,
    latest_telemetry: VocalCleanTelemetrySnapshot,
    latest_crossfade: QuickSwipeCrossfadeSnapshot,
    undo_stack: Vec<VocalCleanParamSnapshot>,
    redo_stack: Vec<VocalCleanParamSnapshot>,
    max_history: usize,
    last_message_zh: String,
}

impl VocalCleanBridge {
    pub fn new(sample_rate: u32, max_block_frames: usize) -> Result<Self, VocalCleanBridgeError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate) {
            return Err(VocalCleanBridgeError::InvalidSampleRate(sample_rate));
        }
        let safe_block = max_block_frames.max(1);
        let params = VocalCleanParamSnapshot::default_for_sample_rate(sample_rate);
        let detect_config = VocalCleanDetectConfig {
            hf_crossover_hz: params.de_ess_crossover_hz,
            ..VocalCleanDetectConfig::default()
        };
        let analyzer = VocalCleanAnalyzer::new(sample_rate, detect_config)?;
        let mut processor = VocalCleanProcessor::new();
        processor.prepare(sample_rate, safe_block);
        let de_esser = DynamicDeEsser::new(sample_rate, params.to_de_esser_config());
        let latest_crossfade =
            QuickSwipeCrossfadeSnapshot::empty_for_params(sample_rate, params.crossfade_ms);

        Ok(Self {
            params,
            slot_a: params,
            slot_b: params,
            active_slot: VocalCleanSlot::A,
            analyzer,
            processor,
            de_esser,
            detected_segments: Vec::new(),
            overrides: BTreeMap::new(),
            next_segment_id: 1,
            latest_telemetry: VocalCleanTelemetrySnapshot::default(),
            latest_crossfade,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_AB_HISTORY_CAPACITY,
            last_message_zh: "人声呼吸齿音清洗桥接器已就绪".to_string(),
        })
    }

    pub fn default_48k() -> Result<Self, VocalCleanBridgeError> {
        Self::new(DEFAULT_CLEAN_SAMPLE_RATE_HZ, DEFAULT_CLEAN_MAX_BLOCK_FRAMES)
    }

    #[must_use]
    pub const fn params(&self) -> &VocalCleanParamSnapshot {
        &self.params
    }

    #[must_use]
    pub const fn active_slot(&self) -> VocalCleanSlot {
        self.active_slot
    }

    #[must_use]
    pub const fn slot_snapshot(&self, slot: VocalCleanSlot) -> &VocalCleanParamSnapshot {
        match slot {
            VocalCleanSlot::A => &self.slot_a,
            VocalCleanSlot::B => &self.slot_b,
        }
    }

    #[must_use]
    pub const fn telemetry(&self) -> &VocalCleanTelemetrySnapshot {
        &self.latest_telemetry
    }

    #[must_use]
    pub const fn crossfade_snapshot(&self) -> &QuickSwipeCrossfadeSnapshot {
        &self.latest_crossfade
    }

    #[must_use]
    pub fn detected_segments(&self) -> &[DetectedVocalSegment] {
        &self.detected_segments
    }

    #[must_use]
    pub const fn overrides(&self) -> &BTreeMap<VocalSegmentId, VocalCleanSegmentOverride> {
        &self.overrides
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    #[must_use]
    pub fn last_message_zh(&self) -> &str {
        &self.last_message_zh
    }

    #[must_use]
    pub fn status(&self) -> VocalCleanBridgeStatus {
        VocalCleanBridgeStatus {
            active_slot: self.active_slot,
            active_slot_label_zh: self.active_slot.label_zh(),
            audition_mode_label_zh: self.params.audition_mode.display_label_zh(),
            breath_gain_db: self.params.breath_gain_db,
            sibilance_gain_db: self.params.sibilance_gain_db,
            de_ess_crossover_hz: self.params.de_ess_crossover_hz,
            de_ess_threshold_dbfs: self.params.de_ess_threshold_dbfs,
            de_ess_mode_label_zh: self.params.de_ess_mode.label_zh(),
            crossfade_ms: self.params.crossfade_ms,
            crossfade_frames: self.params.crossfade_frames,
            segment_override_count: self.overrides.len(),
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            last_message_zh: self.last_message_zh.clone(),
        }
    }

    pub fn set_breath_gain_db(&mut self, gain_db: f32) {
        let clamped = clamp_segment_gain_db(gain_db);
        if (self.params.breath_gain_db - clamped).abs() < 1e-6 {
            return;
        }
        self.push_undo_snapshot();
        self.params.breath_gain_db = clamped;
        for seg in self.overrides.values_mut() {
            if seg.kind == VocalSegmentKind::Breath {
                seg.gain_db = clamped;
            }
        }
        self.sync_active_slot_and_dsp();
        self.last_message_zh = format!("已更新呼吸衰减：{clamped:.1} dB");
    }

    pub fn set_breath_ramp_ms(&mut self, ramp_ms: f32) {
        let clamped = clamp_finite_f32(
            ramp_ms,
            MIN_DE_BREATH_RAMP_MS,
            MAX_DE_BREATH_RAMP_MS,
            DEFAULT_DE_BREATH_RAMP_MS,
        );
        if (self.params.breath_ramp_ms - clamped).abs() < 1e-6 {
            return;
        }
        self.push_undo_snapshot();
        self.params.breath_ramp_ms = clamped;
        self.sync_active_slot_and_dsp();
        self.last_message_zh = format!("已更新呼吸斜坡时长：{clamped:.1} 毫秒");
    }

    pub fn set_breath_bypassed(&mut self, bypassed: bool) {
        if self.params.breath_bypassed == bypassed {
            return;
        }
        self.push_undo_snapshot();
        self.params.breath_bypassed = bypassed;
        self.sync_active_slot_and_dsp();
        self.last_message_zh = if bypassed {
            "已旁路呼吸音衰减".to_string()
        } else {
            "已启用呼吸音衰减".to_string()
        };
    }

    pub fn set_sibilance_gain_db(&mut self, gain_db: f32) {
        let clamped = clamp_segment_gain_db(gain_db);
        if (self.params.sibilance_gain_db - clamped).abs() < 1e-6 {
            return;
        }
        self.push_undo_snapshot();
        self.params.sibilance_gain_db = clamped;
        for seg in self.overrides.values_mut() {
            if seg.kind == VocalSegmentKind::Sibilance {
                seg.gain_db = clamped;
            }
        }
        self.sync_active_slot_and_dsp();
        self.last_message_zh = format!("已更新齿音衰减：{clamped:.1} dB");
    }

    pub fn set_sibilance_bypassed(&mut self, bypassed: bool) {
        if self.params.sibilance_bypassed == bypassed {
            return;
        }
        self.push_undo_snapshot();
        self.params.sibilance_bypassed = bypassed;
        self.sync_active_slot_and_dsp();
        self.last_message_zh = if bypassed {
            "已旁路齿音控制".to_string()
        } else {
            "已启用齿音控制".to_string()
        };
    }

    pub fn set_de_ess_controls(
        &mut self,
        crossover_hz: f32,
        threshold_dbfs: f32,
        ratio: f32,
        max_reduction_db: f32,
        mode: VocalCleanDeEssModeSnapshot,
    ) -> Result<(), VocalCleanBridgeError> {
        let max_nyquist_fc = (self.params.sample_rate as f32 * 0.45).min(MAX_DE_ESS_CROSSOVER_HZ);
        if !crossover_hz.is_finite()
            || crossover_hz < MIN_DE_ESS_CROSSOVER_HZ
            || crossover_hz > max_nyquist_fc
        {
            return Err(VocalCleanBridgeError::InvalidCrossoverHz(crossover_hz));
        }
        self.push_undo_snapshot();
        self.params.de_ess_crossover_hz = crossover_hz;
        self.params.de_ess_threshold_dbfs = clamp_finite_f32(
            threshold_dbfs,
            MIN_DE_ESS_THRESHOLD_DBFS,
            MAX_DE_ESS_THRESHOLD_DBFS,
            DEFAULT_DE_ESS_THRESHOLD_DBFS,
        );
        self.params.de_ess_ratio = clamp_finite_f32(
            ratio,
            MIN_DE_ESS_RATIO,
            MAX_DE_ESS_RATIO,
            DEFAULT_DE_ESS_RATIO,
        );
        self.params.de_ess_max_reduction_db = clamp_finite_f32(
            max_reduction_db,
            MIN_DE_ESS_MAX_REDUCTION_DB,
            MAX_DE_ESS_MAX_REDUCTION_DB,
            DEFAULT_DE_ESS_MAX_REDUCTION_DB,
        );
        self.params.de_ess_mode = mode;
        self.sync_active_slot_and_dsp();
        self.last_message_zh = format!(
            "已更新齿音动态控制：分频点 {:.0} 赫兹，阈值 {:.1} dBFS，模式{}",
            self.params.de_ess_crossover_hz,
            self.params.de_ess_threshold_dbfs,
            self.params.de_ess_mode.label_zh()
        );
        Ok(())
    }

    pub fn set_crossfade_ms(&mut self, crossfade_ms: f32) {
        let clamped = clamp_finite_f32(
            crossfade_ms,
            MIN_CROSSFADE_MS,
            MAX_CROSSFADE_MS,
            DEFAULT_CROSSFADE_MS,
        );
        if (self.params.crossfade_ms - clamped).abs() < 1e-6 {
            return;
        }
        self.push_undo_snapshot();
        self.params.crossfade_ms = clamped;
        self.params.crossfade_frames = crossfade_frames_for_ms(self.params.sample_rate, clamped);
        self.latest_crossfade = QuickSwipeCrossfadeSnapshot::empty_for_params(
            self.params.sample_rate,
            self.params.crossfade_ms,
        );
        self.sync_active_slot_and_dsp();
        self.last_message_zh = format!(
            "已更新交叉淡化时长：{clamped:.1} 毫秒（{} 帧）",
            self.params.crossfade_frames
        );
    }

    pub fn set_audition_mode(&mut self, mode: VocalAuditionMode) {
        if self.params.audition_mode == mode {
            return;
        }
        self.push_undo_snapshot();
        self.params.audition_mode = mode;
        self.sync_active_slot_and_dsp();
        self.last_message_zh = format!("已切换试听模式：{}", mode.display_label_zh());
    }

    pub fn analyze_mono(&mut self, mono: &[f32]) -> &VocalCleanTelemetrySnapshot {
        let segments = self.analyzer.analyze(mono);
        let telemetry = build_telemetry_from_segments(&segments, mono.len() as u64);
        self.overrides.clear();
        self.next_segment_id = 1;
        for seg in &segments {
            let Some(kind) = detected_class_to_core_kind(seg.class) else {
                continue;
            };
            let id = VocalSegmentId(self.next_segment_id);
            self.next_segment_id = self.next_segment_id.saturating_add(1);
            let (gain_db, bypassed) = match kind {
                VocalSegmentKind::Breath => {
                    (self.params.breath_gain_db, self.params.breath_bypassed)
                }
                VocalSegmentKind::Sibilance => (
                    self.params.sibilance_gain_db,
                    self.params.sibilance_bypassed,
                ),
                VocalSegmentKind::Vowel | VocalSegmentKind::UnvoicedOther => (0.0, false),
            };
            self.overrides.insert(
                id,
                VocalCleanSegmentOverride {
                    segment_id: id,
                    kind,
                    start_frame: seg.start_frame,
                    end_frame: seg.end_frame,
                    gain_db,
                    bypassed,
                },
            );
        }
        self.detected_segments = segments;
        self.latest_telemetry = telemetry;
        self.last_message_zh = self.latest_telemetry.summary_zh.clone();
        &self.latest_telemetry
    }

    pub fn set_segment_override_gain(
        &mut self,
        segment_id: VocalSegmentId,
        gain_db: f32,
        bypassed: bool,
    ) -> Result<(), VocalCleanBridgeError> {
        let Some(entry) = self.overrides.get_mut(&segment_id) else {
            return Err(VocalCleanBridgeError::UnknownSegmentId(segment_id.0));
        };
        if entry.end_frame <= entry.start_frame {
            return Err(VocalCleanBridgeError::InvalidSegmentRange {
                start_frame: entry.start_frame,
                end_frame: entry.end_frame,
            });
        }
        entry.gain_db = clamp_segment_gain_db(gain_db);
        entry.bypassed = bypassed;
        self.last_message_zh = format!(
            "已更新分段 {}（{}）衰减：{:.1} dB",
            segment_id.0,
            entry.kind.display_label_zh(),
            entry.gain_db
        );
        Ok(())
    }

    pub fn update_crossfade_regions(
        &mut self,
        regions: &[(usize, u64, u64)],
    ) -> &QuickSwipeCrossfadeSnapshot {
        self.latest_crossfade =
            build_crossfade_snapshot(regions, self.params.sample_rate, self.params.crossfade_ms);
        self.last_message_zh = format!(
            "已更新极速拼接交叉淡化快照：{} 个切片，时长 {:.1} 毫秒",
            self.latest_crossfade.slice_count, self.latest_crossfade.crossfade_ms
        );
        &self.latest_crossfade
    }

    #[must_use]
    pub fn gain_instructions(&self) -> Vec<SegmentGainInstruction> {
        if matches!(
            self.params.audition_mode,
            VocalAuditionMode::BypassClean
                | VocalAuditionMode::RawUnaligned
                | VocalAuditionMode::GuideSolo
        ) {
            return Vec::new();
        }
        let split_band = self.params.de_ess_mode == VocalCleanDeEssModeSnapshot::SplitBand;
        let mut out = Vec::new();
        for seg in self.overrides.values() {
            if seg.bypassed || seg.end_frame <= seg.start_frame {
                continue;
            }
            if seg.kind == VocalSegmentKind::Breath && self.params.breath_bypassed {
                continue;
            }
            if seg.kind == VocalSegmentKind::Sibilance && self.params.sibilance_bypassed {
                continue;
            }
            if seg.kind == VocalSegmentKind::Vowel || seg.kind == VocalSegmentKind::UnvoicedOther {
                continue;
            }
            out.push(SegmentGainInstruction {
                start_frame: seg.start_frame,
                end_frame: seg.end_frame,
                class: core_kind_to_detected_class(seg.kind),
                gain_linear: db_to_linear(seg.gain_db),
                split_band_only: seg.kind == VocalSegmentKind::Sibilance && split_band,
            });
        }
        out
    }

    pub fn process_clean_offline(&mut self, input: &[f32], output: &mut [f32]) {
        let instructions = self.gain_instructions();
        self.processor
            .process_clean_offline(input, &instructions, output);
    }

    pub fn process_de_esser_offline(&mut self, input: &[f32], output: &mut [f32]) {
        self.de_esser.reset();
        self.de_esser.process_block(input, output);
    }

    pub fn render_comp_offline(&mut self, take_buffers: &[&[f32]], output: &mut [f32]) {
        self.processor
            .render_comp_offline(take_buffers, &self.latest_crossfade.slices, output);
    }

    pub fn save_current_to_slot(&mut self, slot: VocalCleanSlot) {
        let snap = self.params.clamped();
        match slot {
            VocalCleanSlot::A => self.slot_a = snap,
            VocalCleanSlot::B => self.slot_b = snap,
        }
        self.last_message_zh = format!("已保存当前清洗参数到{}", slot.label_zh());
    }

    pub fn switch_slot(&mut self, slot: VocalCleanSlot) {
        if self.active_slot == slot {
            return;
        }
        self.push_undo_snapshot();
        match self.active_slot {
            VocalCleanSlot::A => self.slot_a = self.params,
            VocalCleanSlot::B => self.slot_b = self.params,
        }
        self.active_slot = slot;
        self.params = match slot {
            VocalCleanSlot::A => self.slot_a,
            VocalCleanSlot::B => self.slot_b,
        }
        .clamped();
        self.rebind_dsp_engines();
        self.last_message_zh = format!("已切换至{}", slot.label_zh());
    }

    pub fn toggle_ab_slot(&mut self) -> VocalCleanSlot {
        let next = self.active_slot.other();
        self.switch_slot(next);
        next
    }

    pub fn copy_slot(&mut self, from: VocalCleanSlot, to: VocalCleanSlot) {
        if from == to {
            return;
        }
        let copied = *self.slot_snapshot(from);
        match to {
            VocalCleanSlot::A => self.slot_a = copied,
            VocalCleanSlot::B => self.slot_b = copied,
        }
        if self.active_slot == to {
            self.push_undo_snapshot();
            self.params = copied.clamped();
            self.rebind_dsp_engines();
        }
        self.last_message_zh = format!("已将{}参数复制到{}", from.label_zh(), to.label_zh());
    }

    pub fn rollback_to_slot(&mut self, slot: VocalCleanSlot) {
        let target = (*self.slot_snapshot(slot)).clamped();
        self.push_undo_snapshot();
        self.active_slot = slot;
        self.params = target;
        self.sync_active_slot_and_dsp();
        self.last_message_zh = format!("已回滚至{}快照", slot.label_zh());
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            self.last_message_zh = "没有可撤销的人声清洗操作".to_string();
            return false;
        };
        let current = std::mem::replace(&mut self.params, prev.clamped());
        self.redo_stack.push(current);
        self.sync_active_slot_and_dsp();
        self.last_message_zh = "已撤销上一步人声清洗参数修改".to_string();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            self.last_message_zh = "没有可重做的人声清洗操作".to_string();
            return false;
        };
        let current = std::mem::replace(&mut self.params, next.clamped());
        self.undo_stack.push(current);
        self.sync_active_slot_and_dsp();
        self.last_message_zh = "已重做人声清洗参数修改".to_string();
        true
    }

    fn sync_active_slot_and_dsp(&mut self) {
        self.params = self.params.clamped();
        match self.active_slot {
            VocalCleanSlot::A => self.slot_a = self.params,
            VocalCleanSlot::B => self.slot_b = self.params,
        }
        self.rebind_dsp_engines();
    }

    fn rebind_dsp_engines(&mut self) {
        self.de_esser
            .prepare(self.params.sample_rate, self.params.to_de_esser_config());
        if let Ok(analyzer) = VocalCleanAnalyzer::new(
            self.params.sample_rate,
            VocalCleanDetectConfig {
                hf_crossover_hz: self.params.de_ess_crossover_hz,
                ..VocalCleanDetectConfig::default()
            },
        ) {
            self.analyzer = analyzer;
        }
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.params);
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_segments() -> Vec<DetectedVocalSegment> {
        vec![
            DetectedVocalSegment {
                class: DetectedVocalClass::Vowel,
                start_frame: 0,
                end_frame: 4_800,
                mean_zcr: 0.05,
                mean_hf_ratio: 0.12,
                mean_hnr_db: 14.0,
                peak_dbfs: -8.0,
            },
            DetectedVocalSegment {
                class: DetectedVocalClass::Breath,
                start_frame: 4_800,
                end_frame: 7_200,
                mean_zcr: 0.12,
                mean_hf_ratio: 0.24,
                mean_hnr_db: 1.0,
                peak_dbfs: -28.0,
            },
            DetectedVocalSegment {
                class: DetectedVocalClass::Sibilance,
                start_frame: 7_200,
                end_frame: 8_400,
                mean_zcr: 0.34,
                mean_hf_ratio: 0.62,
                mean_hnr_db: 1.5,
                peak_dbfs: -14.0,
            },
        ]
    }

    #[test]
    fn bridge_initializes_with_chinese_defaults() -> Result<(), VocalCleanBridgeError> {
        let bridge = VocalCleanBridge::default_48k()?;
        let status = bridge.status();
        assert_eq!(status.active_slot, VocalCleanSlot::A);
        assert_eq!(status.active_slot_label_zh, "方案 A");
        assert_eq!(status.de_ess_mode_label_zh, "分频动态压限");
        assert!((status.breath_gain_db - DEFAULT_BREATH_GAIN_DB).abs() < 1e-6);
        assert!((status.sibilance_gain_db - DEFAULT_SIBILANCE_GAIN_DB).abs() < 1e-6);
        assert!((status.de_ess_crossover_hz - DEFAULT_DE_ESS_CROSSOVER_HZ).abs() < 1e-6);
        assert_eq!(status.crossfade_frames, 480);
        assert!(bridge.last_message_zh().contains("已就绪"));
        Ok(())
    }

    #[test]
    fn invalid_sample_rate_and_crossover_return_chinese_errors() {
        let bad_sr = VocalCleanBridge::new(1_000, 256);
        assert!(matches!(
            bad_sr,
            Err(VocalCleanBridgeError::InvalidSampleRate(1_000))
        ));
        if let Err(err) = bad_sr {
            assert!(err.to_string().contains("采样率超出有效范围"));
        }

        if let Ok(mut bridge) = VocalCleanBridge::default_48k() {
            let bad_fc = bridge.set_de_ess_controls(
                500.0,
                -20.0,
                4.0,
                10.0,
                VocalCleanDeEssModeSnapshot::SplitBand,
            );
            assert!(matches!(
                bad_fc,
                Err(VocalCleanBridgeError::InvalidCrossoverHz(_))
            ));
            if let Err(err) = bad_fc {
                assert!(err.to_string().contains("齿音分频点超出有效范围"));
            }
        }
    }

    #[test]
    fn telemetry_aggregates_three_class_confidence_and_ratios() {
        let segs = sample_segments();
        let telemetry = build_telemetry_from_segments(&segs, 8_400);
        assert_eq!(telemetry.segment_count, 3);
        assert_eq!(telemetry.total_frames, 8_400);
        assert_eq!(telemetry.vowel.class_label_zh, "元音");
        assert_eq!(telemetry.breath.class_label_zh, "呼吸音");
        assert_eq!(telemetry.sibilance.class_label_zh, "齿音");
        assert!(telemetry.vowel.confidence > 0.5);
        assert!(telemetry.breath.confidence > 0.5);
        assert!(telemetry.sibilance.confidence > 0.5);
        assert!((telemetry.vowel.duration_ratio - (4800.0 / 8400.0)).abs() < 1e-4);
        assert!(telemetry.overall_confidence > 0.5);
        assert!(telemetry.summary_zh.contains("综合置信度"));
    }

    #[test]
    fn breath_gain_clamps_non_finite_and_bounds() -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        bridge.set_breath_gain_db(-120.0);
        assert!((bridge.params().breath_gain_db - (-48.0)).abs() < 1e-6);

        bridge.set_breath_gain_db(24.0);
        assert!((bridge.params().breath_gain_db - 6.0).abs() < 1e-6);

        bridge.set_breath_gain_db(f32::NAN);
        assert!((bridge.params().breath_gain_db - 0.0).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn de_ess_controls_update_crossover_threshold_and_mode() -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        bridge.set_de_ess_controls(
            6_200.0,
            -18.5,
            6.0,
            14.0,
            VocalCleanDeEssModeSnapshot::Broadband,
        )?;
        assert!((bridge.params().de_ess_crossover_hz - 6_200.0).abs() < 1e-6);
        assert!((bridge.params().de_ess_threshold_dbfs - (-18.5)).abs() < 1e-6);
        assert!((bridge.params().de_ess_ratio - 6.0).abs() < 1e-6);
        assert!((bridge.params().de_ess_max_reduction_db - 14.0).abs() < 1e-6);
        assert_eq!(
            bridge.params().de_ess_mode,
            VocalCleanDeEssModeSnapshot::Broadband
        );
        assert_eq!(bridge.status().de_ess_mode_label_zh, "宽带动态压限");
        Ok(())
    }

    #[test]
    fn crossfade_snapshot_preserves_equal_power_invariant() -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        bridge.set_crossfade_ms(20.0);
        let snap = bridge.update_crossfade_regions(&[(0, 0, 2_400), (1, 2_400, 4_800)]);
        assert_eq!(snap.crossfade_frames, 960);
        assert_eq!(snap.slice_count, 2);
        assert!(snap.max_power_error <= 1e-6);
        assert!(bridge.last_message_zh().contains("交叉淡化快照"));
        Ok(())
    }

    #[test]
    fn ab_slots_switch_copy_and_rollback_cleanly() -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        bridge.set_breath_gain_db(-15.0);
        bridge.set_sibilance_gain_db(-9.0);
        bridge.save_current_to_slot(VocalCleanSlot::A);

        let slot = bridge.toggle_ab_slot();
        assert_eq!(slot, VocalCleanSlot::B);
        bridge.set_breath_gain_db(-3.0);
        bridge.set_de_ess_controls(
            7_500.0,
            -30.0,
            8.0,
            18.0,
            VocalCleanDeEssModeSnapshot::Broadband,
        )?;
        assert!((bridge.params().breath_gain_db - (-3.0)).abs() < 1e-6);

        bridge.rollback_to_slot(VocalCleanSlot::A);
        assert_eq!(bridge.active_slot(), VocalCleanSlot::A);
        assert!((bridge.params().breath_gain_db - (-15.0)).abs() < 1e-6);
        assert!((bridge.params().sibilance_gain_db - (-9.0)).abs() < 1e-6);

        bridge.copy_slot(VocalCleanSlot::A, VocalCleanSlot::B);
        assert!((bridge.slot_snapshot(VocalCleanSlot::B).breath_gain_db - (-15.0)).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn undo_and_redo_restore_exact_parameter_snapshots() -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        let initial = *bridge.params();
        bridge.set_breath_gain_db(-20.0);
        bridge.set_crossfade_ms(32.0);
        let edited = *bridge.params();
        assert_eq!(bridge.undo_depth(), 2);

        assert!(bridge.undo());
        assert!((bridge.params().crossfade_ms - initial.crossfade_ms).abs() < 1e-6);
        assert!(bridge.undo());
        assert_eq!(*bridge.params(), initial);

        assert!(bridge.redo());
        assert!(bridge.redo());
        assert_eq!(*bridge.params(), edited);
        assert!(!bridge.redo());
        Ok(())
    }

    #[test]
    fn bypass_audition_mode_suppresses_gain_instructions() -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        let mut buf = Vec::with_capacity(4_800);
        for idx in 0..4_800 {
            let t = idx as f32 / 48_000.0;
            buf.push((2.0 * std::f32::consts::PI * 6_500.0 * t).sin() * 0.25);
        }
        bridge.analyze_mono(&buf);
        bridge.overrides.insert(
            VocalSegmentId(999),
            VocalCleanSegmentOverride {
                segment_id: VocalSegmentId(999),
                kind: VocalSegmentKind::Breath,
                start_frame: 0,
                end_frame: 1_200,
                gain_db: -12.0,
                bypassed: false,
            },
        );
        assert!(!bridge.gain_instructions().is_empty());

        bridge.set_audition_mode(VocalAuditionMode::BypassClean);
        assert!(bridge.gain_instructions().is_empty());

        bridge.set_audition_mode(VocalAuditionMode::CompResult);
        assert!(!bridge.gain_instructions().is_empty());
        Ok(())
    }

    #[test]
    fn segment_override_gain_rejects_unknown_id_with_chinese_error()
    -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        let result = bridge.set_segment_override_gain(VocalSegmentId(42), -10.0, false);
        assert!(matches!(
            result,
            Err(VocalCleanBridgeError::UnknownSegmentId(42))
        ));
        if let Err(err) = result {
            assert!(err.to_string().contains("未找到指定的人声清洗分段"));
        }
        Ok(())
    }

    #[test]
    fn offline_comp_render_matches_equal_power_unity() -> Result<(), VocalCleanBridgeError> {
        let mut bridge = VocalCleanBridge::default_48k()?;
        bridge.set_crossfade_ms(10.0);
        bridge.update_crossfade_regions(&[(0, 0, 2_000), (1, 2_000, 4_000)]);
        let take_a = vec![0.5_f32; 4_000];
        let take_b = vec![0.5_f32; 4_000];
        let mut out = vec![0.0_f32; 4_000];
        bridge.render_comp_offline(&[&take_a, &take_b], &mut out);
        assert!((out[1_000] - 0.5).abs() < 1e-5);
        assert!((out[3_000] - 0.5).abs() < 1e-5);
        assert!(out.iter().all(|sample| sample.is_finite()));
        Ok(())
    }

    #[test]
    fn all_status_and_mode_labels_use_simplified_chinese() -> Result<(), VocalCleanBridgeError> {
        let bridge = VocalCleanBridge::default_48k()?;
        assert_eq!(VocalCleanSlot::A.label_zh(), "方案 A");
        assert_eq!(VocalCleanSlot::B.label_zh(), "方案 B");
        assert_eq!(
            VocalCleanDeEssModeSnapshot::SplitBand.label_zh(),
            "分频动态压限"
        );
        assert_eq!(
            VocalCleanDeEssModeSnapshot::Broadband.label_zh(),
            "宽带动态压限"
        );
        assert_eq!(detected_class_label_zh(DetectedVocalClass::Vowel), "元音");
        assert_eq!(
            detected_class_label_zh(DetectedVocalClass::Breath),
            "呼吸音"
        );
        assert_eq!(
            detected_class_label_zh(DetectedVocalClass::Sibilance),
            "齿音"
        );
        assert!(bridge.status().last_message_zh.is_ascii() == false);
        Ok(())
    }
}
