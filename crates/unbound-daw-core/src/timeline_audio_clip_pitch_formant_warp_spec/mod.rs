use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const BEAT_EPSILON: f64 = 1e-9;
const RATIO_EPSILON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarpAlgorithmMode {
    Vocal,
    Polyphonic,
    Beats,
    Repitch,
}

impl WarpAlgorithmMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vocal => "人声共振峰保留模式",
            Self::Polyphonic => "复音和声模式",
            Self::Beats => "节奏瞬态模式",
            Self::Repitch => "变调变速重采样模式",
        }
    }

    pub fn supports_independent_formant(self) -> bool {
        !matches!(self, Self::Repitch)
    }

    pub fn requires_transient_protection(self) -> bool {
        matches!(self, Self::Beats)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TearingGuardrailPolicy {
    Reject,
    ClampToSafeBounds,
    WarnOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StretchQualityGrade {
    Optimal,
    Good,
    Degraded,
    CriticalTearingRisk,
}

impl StretchQualityGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optimal => "无损高保真",
            Self::Good => "良好可用",
            Self::Degraded => "音质劣化警告",
            Self::CriticalTearingRisk => "高危撕裂风险",
        }
    }

    pub fn from_score(score: u8, has_error: bool) -> Self {
        match (has_error, score) {
            (true, _) | (_, 0..=49) => Self::CriticalTearingRisk,
            (_, 50..=74) => Self::Degraded,
            (_, 75..=91) => Self::Good,
            _ => Self::Optimal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    ExtremeCompression,
    ExtremeExpansion,
    AdjacentRatioJump,
    TransientTailOverstretch,
    TransientWindowOverlap,
    FormantShiftIgnoredInRepitch,
    ExtremePitchShift,
    ExtremeFormantShift,
    MicroSegmentDetected,
    OptimalRange,
}

impl DiagnosticCode {
    pub fn suggestion_zh(self) -> &'static str {
        match self {
            Self::ExtremeCompression => "请运行防撕裂护栏修复或放宽目标节拍跨度。",
            Self::ExtremeExpansion => "请运行防撕裂护栏修复或缩短该分段拉伸长度。",
            Self::AdjacentRatioJump => "请在相邻锚点间插入过渡锚点或执行护栏平滑。",
            Self::TransientTailOverstretch => "请缩短瞬态后保护窗或降低该分段拉伸倍率。",
            Self::TransientWindowOverlap => "可缩短瞬态后保护窗时长以细化切片保护。",
            Self::FormantShiftIgnoredInRepitch => "如需独立共振峰控制请切换至人声或复音模式。",
            Self::ExtremePitchShift => "建议开启共振峰保留或减小移调跨度。",
            Self::ExtremeFormantShift => "建议将共振峰偏移控制在正负 6 半音以内。",
            Self::MicroSegmentDetected => "建议合并过近的弹性变形锚点避免颗粒化。",
            Self::OptimalRange => "当前分段处于健康拉伸区间。",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum WarpSpecError {
    InvalidSpec(String),
    ExtremeStretchRejected {
        segment_index: usize,
        stretch_ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    AdjacentRatioJumpRejected {
        segment_index: usize,
        prev_ratio: f64,
        next_ratio: f64,
        max_jump: f64,
    },
    CannotRemoveBoundaryMarker(u64),
    QueryOutOfRange(String),
}

impl fmt::Display for WarpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpec(m) => f.write_str(m),
            Self::ExtremeStretchRejected {
                segment_index: i,
                stretch_ratio: r,
                min_ratio: lo,
                max_ratio: hi,
            } => {
                write!(
                    f,
                    "第 {} 分段拉伸比 {:.4}x 超出安全区间 [{:.4}x, {:.4}x]。",
                    i, r, lo, hi
                )
            }
            Self::AdjacentRatioJumpRejected {
                segment_index: i,
                prev_ratio: p,
                next_ratio: n,
                max_jump: j,
            } => {
                write!(
                    f,
                    "第 {} 分段相邻拉伸比突变（{:.4}x -> {:.4}x，上限 {:.3}x）。",
                    i, p, n, j
                )
            }
            Self::CannotRemoveBoundaryMarker(s) => write!(f, "禁止删除边界锚点（采样 {}）。", s),
            Self::QueryOutOfRange(m) => write!(f, "坐标映射查询越界：{}。", m),
        }
    }
}

impl std::error::Error for WarpSpecError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpMarker {
    pub source_sample: u64,
    pub local_beat: f64,
    pub pinned: bool,
}

impl WarpMarker {
    pub fn new(source_sample: u64, local_beat: f64, pinned: bool) -> Self {
        Self {
            source_sample,
            local_beat,
            pinned,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientAnchor {
    pub sample_pos: u64,
    pub strength: f64,
    pub locked: bool,
}

impl TransientAnchor {
    pub fn new(sample_pos: u64, strength: f64, locked: bool) -> Self {
        Self {
            sample_pos,
            strength,
            locked,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectedSampleSpan {
    pub start_sample: u64,
    pub end_sample: u64,
    pub anchor_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchFormantSettings {
    pub mode: WarpAlgorithmMode,
    pub semitones: i16,
    pub cents: f64,
    pub formant_preserve: bool,
    pub formant_shift_semitones: f64,
    pub formant_preservation_strength: f64,
}

impl PitchFormantSettings {
    pub fn for_mode(mode: WarpAlgorithmMode) -> Self {
        let (formant_preserve, formant_preservation_strength) = match mode {
            WarpAlgorithmMode::Vocal => (true, 0.9),
            WarpAlgorithmMode::Polyphonic => (false, 0.5),
            WarpAlgorithmMode::Beats | WarpAlgorithmMode::Repitch => (false, 0.0),
        };
        Self {
            mode,
            semitones: 0,
            cents: 0.0,
            formant_preserve,
            formant_shift_semitones: 0.0,
            formant_preservation_strength,
        }
    }

    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if !(-48..=48).contains(&self.semitones) {
            return Err(WarpSpecError::InvalidSpec(format!(
                "半音移调超出范围：{}。",
                self.semitones
            )));
        }
        check_range(self.cents, -100.0, 100.0, "音分")?;
        check_range(self.formant_shift_semitones, -24.0, 24.0, "共振峰偏移")?;
        check_range(
            self.formant_preservation_strength,
            0.0,
            1.0,
            "共振峰保留强度",
        )
    }

    pub fn total_pitch_semitones(&self) -> f64 {
        f64::from(self.semitones) + self.cents / 100.0
    }

    pub fn pitch_frequency_ratio(&self) -> f64 {
        2.0_f64.powf(self.total_pitch_semitones() / 12.0)
    }

    pub fn effective_pitch_semitones_for_stretch(&self, stretch_ratio: f64) -> f64 {
        if self.mode == WarpAlgorithmMode::Repitch {
            -12.0 * stretch_ratio.max(RATIO_EPSILON).log2()
        } else {
            self.total_pitch_semitones()
        }
    }

    pub fn effective_formant_shift_semitones(&self) -> f64 {
        if !self.mode.supports_independent_formant() {
            0.0
        } else if self.formant_preserve {
            self.formant_shift_semitones * self.formant_preservation_strength
        } else {
            self.formant_shift_semitones
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientWindowConfig {
    pub enabled: bool,
    pub pre_window_ms: f64,
    pub post_window_ms: f64,
    pub sensitivity: f64,
    pub min_transient_spacing_ms: f64,
}

impl TransientWindowConfig {
    pub fn for_mode(mode: WarpAlgorithmMode) -> Self {
        let (enabled, pre_window_ms, post_window_ms, sensitivity, min_transient_spacing_ms) =
            match mode {
                WarpAlgorithmMode::Beats => (true, 4.0, 14.0, 0.75, 20.0),
                WarpAlgorithmMode::Polyphonic => (true, 3.0, 10.0, 0.55, 25.0),
                WarpAlgorithmMode::Vocal => (true, 2.0, 8.0, 0.45, 30.0),
                WarpAlgorithmMode::Repitch => (false, 0.0, 0.0, 0.0, 0.0),
            };
        Self {
            enabled,
            pre_window_ms,
            post_window_ms,
            sensitivity,
            min_transient_spacing_ms,
        }
    }

    pub fn validate(&self) -> Result<(), WarpSpecError> {
        check_range(self.pre_window_ms, 0.0, 50.0, "瞬态前窗")?;
        check_range(self.post_window_ms, 0.0, 120.0, "瞬态后窗")?;
        check_range(self.sensitivity, 0.0, 1.0, "瞬态灵敏度")?;
        check_range(self.min_transient_spacing_ms, 0.0, 500.0, "最小瞬态间隔")?;
        if self.enabled && self.pre_window_ms + self.post_window_ms <= 0.0 {
            return Err(WarpSpecError::InvalidSpec(String::from(
                "启用瞬态保护时保护窗时长须大于 0。",
            )));
        }
        Ok(())
    }

    pub fn window_samples(&self, sample_rate_hz: u32) -> (u64, u64) {
        let k = f64::from(sample_rate_hz) / 1000.0;
        (
            (self.pre_window_ms * k).round() as u64,
            (self.post_window_ms * k).round() as u64,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpGuardrailConfig {
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub warn_min_stretch_ratio: f64,
    pub warn_max_stretch_ratio: f64,
    pub max_adjacent_ratio_jump: f64,
    pub min_segment_samples: u64,
    pub policy: TearingGuardrailPolicy,
}

impl WarpGuardrailConfig {
    pub fn for_mode(mode: WarpAlgorithmMode, policy: TearingGuardrailPolicy) -> Self {
        let (min_stretch_ratio, max_stretch_ratio) = match mode {
            WarpAlgorithmMode::Vocal | WarpAlgorithmMode::Beats => (0.5, 2.0),
            WarpAlgorithmMode::Polyphonic => (0.4, 2.5),
            WarpAlgorithmMode::Repitch => (0.25, 4.0),
        };
        Self {
            min_stretch_ratio,
            max_stretch_ratio,
            warn_min_stretch_ratio: (min_stretch_ratio * 1.25).min(0.95),
            warn_max_stretch_ratio: (max_stretch_ratio * 0.8).max(1.05),
            max_adjacent_ratio_jump: 2.5,
            min_segment_samples: 64,
            policy,
        }
    }

    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if !(self.min_stretch_ratio > 0.0
            && self.min_stretch_ratio < 1.0
            && self.max_stretch_ratio > 1.0
            && self.max_stretch_ratio <= 16.0
            && self.max_adjacent_ratio_jump > 1.0
            && self.max_adjacent_ratio_jump.is_finite()
            && self.min_segment_samples > 0)
        {
            return Err(WarpSpecError::InvalidSpec(String::from(
                "防撕裂护栏阈值配置无效。",
            )));
        }
        check_range(
            self.warn_min_stretch_ratio,
            self.min_stretch_ratio,
            1.0,
            "压缩预警阈值",
        )?;
        check_range(
            self.warn_max_stretch_ratio,
            1.0,
            self.max_stretch_ratio,
            "拉伸预警阈值",
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpSegmentSummary {
    pub segment_index: usize,
    pub start_source_sample: u64,
    pub end_source_sample: u64,
    pub nominal_stretch_ratio: f64,
    pub protected_samples: u64,
    pub tail_effective_stretch_ratio: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarpDiagnosticFinding {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub segment_index: Option<usize>,
    pub message_zh: String,
    pub suggestion_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpSegmentDiagnostic {
    pub segment_index: usize,
    pub nominal_stretch_ratio: f64,
    pub tail_effective_stretch_ratio: f64,
    pub effective_pitch_semitones: f64,
    pub protected_sample_ratio: f64,
    pub quality_score: u8,
    pub grade: StretchQualityGrade,
    pub codes: BTreeSet<DiagnosticCode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpQualityDiagnosticReport {
    pub overall_grade: StretchQualityGrade,
    pub overall_score: u8,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub max_adjacent_ratio_jump: f64,
    pub protected_transient_count: usize,
    pub protected_sample_coverage_ratio: f64,
    pub tearing_risk_segment_count: usize,
    pub code_counts: BTreeMap<DiagnosticCode, usize>,
    pub segment_diagnostics: Vec<WarpSegmentDiagnostic>,
    pub findings: Vec<WarpDiagnosticFinding>,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GuardrailRepairResult {
    pub adjusted_segments: usize,
    pub clamped_markers: usize,
    pub resulting_duration_beats: f64,
    pub notes_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioClipWarpSpec {
    pub clip_id: String,
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub source_start_sample: u64,
    pub source_end_sample: u64,
    pub timeline_start_beat: f64,
    pub timeline_end_beat: f64,
    pub pitch_formant: PitchFormantSettings,
    pub transient_window: TransientWindowConfig,
    pub guardrail: WarpGuardrailConfig,
    markers: Vec<WarpMarker>,
    transients: Vec<TransientAnchor>,
}

impl AudioClipWarpSpec {
    pub fn new(
        clip_id: String,
        sample_rate_hz: u32,
        tempo_bpm: f64,
        source_start_sample: u64,
        source_end_sample: u64,
        timeline_start_beat: f64,
        mode: WarpAlgorithmMode,
        policy: TearingGuardrailPolicy,
    ) -> Result<Self, WarpSpecError> {
        if source_start_sample >= source_end_sample || sample_rate_hz == 0 {
            return Err(WarpSpecError::InvalidSpec(String::from(
                "源采样区间或采样率无效。",
            )));
        }
        let dur = ((source_end_sample - source_start_sample) as f64 / f64::from(sample_rate_hz))
            * (tempo_bpm / 60.0);
        let spec = Self {
            clip_id,
            sample_rate_hz,
            tempo_bpm,
            source_start_sample,
            source_end_sample,
            timeline_start_beat,
            timeline_end_beat: timeline_start_beat + dur,
            pitch_formant: PitchFormantSettings::for_mode(mode),
            transient_window: TransientWindowConfig::for_mode(mode),
            guardrail: WarpGuardrailConfig::for_mode(mode, policy),
            markers: vec![
                WarpMarker::new(source_start_sample, 0.0, true),
                WarpMarker::new(source_end_sample, dur, true),
            ],
            transients: Vec::new(),
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn markers(&self) -> &[WarpMarker] {
        &self.markers
    }
    pub fn transients(&self) -> &[TransientAnchor] {
        &self.transients
    }
    pub fn clip_duration_beats(&self) -> f64 {
        self.timeline_end_beat - self.timeline_start_beat
    }
    pub fn source_sample_count(&self) -> u64 {
        self.source_end_sample
            .saturating_sub(self.source_start_sample)
    }
    pub fn seconds_per_beat(&self) -> f64 {
        60.0 / self.tempo_bpm
    }
    pub fn source_duration_seconds(&self) -> f64 {
        self.source_sample_count() as f64 / f64::from(self.sample_rate_hz)
    }
    pub fn target_duration_seconds(&self) -> f64 {
        self.clip_duration_beats() * self.seconds_per_beat()
    }

    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(WarpSpecError::InvalidSpec(format!(
                "采样率无效：{} Hz。",
                self.sample_rate_hz
            )));
        }
        check_range(self.tempo_bpm, 20.0, 400.0, "工程速度")?;
        let dur = self.clip_duration_beats();
        if self.source_start_sample >= self.source_end_sample
            || !self.timeline_start_beat.is_finite()
            || self.timeline_start_beat < 0.0
            || !dur.is_finite()
            || dur <= BEAT_EPSILON
        {
            return Err(WarpSpecError::InvalidSpec(String::from(
                "片段源采样或节拍区间无效。",
            )));
        }
        self.pitch_formant.validate()?;
        self.transient_window.validate()?;
        self.guardrail.validate()?;
        validate_marker_table(
            &self.markers,
            self.source_start_sample,
            self.source_end_sample,
            dur,
        )?;
        validate_transients(
            &self.transients,
            self.source_start_sample,
            self.source_end_sample,
        )?;
        if self.guardrail.policy == TearingGuardrailPolicy::Reject {
            self.verify_guardrail_limits()?;
        }
        Ok(())
    }

    pub fn set_pitch_formant(
        &mut self,
        settings: PitchFormantSettings,
    ) -> Result<(), WarpSpecError> {
        settings.validate()?;
        self.pitch_formant = settings;
        Ok(())
    }

    pub fn set_transient_window(
        &mut self,
        config: TransientWindowConfig,
    ) -> Result<(), WarpSpecError> {
        config.validate()?;
        self.transient_window = config;
        Ok(())
    }

    pub fn set_transients(
        &mut self,
        mut anchors: Vec<TransientAnchor>,
    ) -> Result<(), WarpSpecError> {
        validate_transients(&anchors, self.source_start_sample, self.source_end_sample)?;
        anchors.sort_by_key(|a| a.sample_pos);
        let mut deduped: Vec<TransientAnchor> = Vec::with_capacity(anchors.len());
        for a in anchors {
            if let Some(last) = deduped.last_mut()
                && last.sample_pos == a.sample_pos
            {
                last.strength = last.strength.max(a.strength);
                last.locked = last.locked || a.locked;
                continue;
            }
            deduped.push(a);
        }
        self.transients = deduped;
        Ok(())
    }

    pub fn upsert_warp_marker(&mut self, marker: WarpMarker) -> Result<WarpMarker, WarpSpecError> {
        if !marker.local_beat.is_finite()
            || marker.source_sample <= self.source_start_sample
            || marker.source_sample >= self.source_end_sample
        {
            return Err(WarpSpecError::InvalidSpec(String::from(
                "内部锚点超出片段有效范围。",
            )));
        }
        let dur = self.clip_duration_beats();
        let mut cand = self.markers.clone();
        let idx = match cand
            .iter()
            .position(|m| m.source_sample == marker.source_sample)
        {
            Some(pos) => {
                cand[pos] = marker;
                pos
            }
            None => {
                let pos = cand.partition_point(|m| m.source_sample < marker.source_sample);
                cand.insert(pos, marker);
                pos
            }
        };
        if self.guardrail.policy == TearingGuardrailPolicy::ClampToSafeBounds {
            let (lo, hi) =
                self.safe_beat_window(cand[idx - 1], cand[idx + 1], marker.source_sample);
            if lo <= hi {
                cand[idx].local_beat = cand[idx].local_beat.clamp(lo, hi);
            }
        }
        validate_marker_table(&cand, self.source_start_sample, self.source_end_sample, dur)?;
        self.commit_markers(cand)?;
        Ok(self.markers[idx])
    }

    pub fn remove_warp_marker(&mut self, source_sample: u64) -> Result<WarpMarker, WarpSpecError> {
        if source_sample == self.source_start_sample || source_sample == self.source_end_sample {
            return Err(WarpSpecError::CannotRemoveBoundaryMarker(source_sample));
        }
        let pos = self
            .markers
            .iter()
            .position(|m| m.source_sample == source_sample)
            .ok_or(WarpSpecError::InvalidSpec(format!(
                "未找到源采样 {} 处的锚点。",
                source_sample
            )))?;
        let mut cand = self.markers.clone();
        let removed = cand.remove(pos);
        self.commit_markers(cand)?;
        Ok(removed)
    }

    pub fn set_target_duration_beats(&mut self, new_dur: f64) -> Result<(), WarpSpecError> {
        if !new_dur.is_finite() || new_dur <= BEAT_EPSILON {
            return Err(WarpSpecError::InvalidSpec(String::from(
                "目标节拍时长无效。",
            )));
        }
        let scale = new_dur / self.clip_duration_beats();
        let mut cand: Vec<WarpMarker> = self
            .markers
            .iter()
            .map(|m| WarpMarker::new(m.source_sample, m.local_beat * scale, m.pinned))
            .collect();
        cand[0].local_beat = 0.0;
        let last = cand.len() - 1;
        cand[last].local_beat = new_dur;
        let old_end = self.timeline_end_beat;
        self.timeline_end_beat = self.timeline_start_beat + new_dur;
        if let Err(err) = self.commit_markers(cand) {
            self.timeline_end_beat = old_end;
            return Err(err);
        }
        Ok(())
    }

    pub fn source_sample_to_local_beat(&self, sample: f64) -> Result<f64, WarpSpecError> {
        piecewise_map(
            &self.markers,
            sample,
            self.source_start_sample as f64,
            self.source_end_sample as f64,
            |m| m.source_sample as f64,
            |m| m.local_beat,
            "源采样",
        )
    }

    pub fn local_beat_to_source_sample(&self, beat: f64) -> Result<f64, WarpSpecError> {
        piecewise_map(
            &self.markers,
            beat,
            0.0,
            self.clip_duration_beats(),
            |m| m.local_beat,
            |m| m.source_sample as f64,
            "局部节拍",
        )
    }

    pub fn source_sample_to_timeline_beat(&self, sample: f64) -> Result<f64, WarpSpecError> {
        Ok(self.timeline_start_beat + self.source_sample_to_local_beat(sample)?)
    }

    pub fn timeline_beat_to_source_sample(&self, beat: f64) -> Result<f64, WarpSpecError> {
        self.local_beat_to_source_sample(beat - self.timeline_start_beat)
    }

    pub fn source_sample_to_target_seconds(&self, sample: f64) -> Result<f64, WarpSpecError> {
        Ok(self.source_sample_to_local_beat(sample)? * self.seconds_per_beat())
    }

    pub fn target_seconds_to_source_sample(&self, secs: f64) -> Result<f64, WarpSpecError> {
        self.local_beat_to_source_sample(secs / self.seconds_per_beat())
    }

    pub fn compute_protected_spans(&self) -> (Vec<ProtectedSampleSpan>, usize) {
        if !self.transient_window.enabled || self.transients.is_empty() {
            return (Vec::new(), 0);
        }
        let (pre, post) = self.transient_window.window_samples(self.sample_rate_hz);
        let (mut merged, mut overlaps) = (Vec::<ProtectedSampleSpan>::new(), 0usize);
        for a in &self.transients {
            if a.strength < (1.0 - self.transient_window.sensitivity) && !a.locked {
                continue;
            }
            let (s, e) = (
                a.sample_pos
                    .saturating_sub(pre)
                    .max(self.source_start_sample),
                a.sample_pos
                    .saturating_add(post)
                    .min(self.source_end_sample),
            );
            if e <= s {
                continue;
            }
            if let Some(last) = merged.last_mut()
                && s <= last.end_sample
            {
                overlaps += 1;
                last.end_sample = last.end_sample.max(e);
                last.anchor_count += 1;
                continue;
            }
            merged.push(ProtectedSampleSpan {
                start_sample: s,
                end_sample: e,
                anchor_count: 1,
            });
        }
        (merged, overlaps)
    }

    pub fn segment_summaries(&self) -> Vec<WarpSegmentSummary> {
        let (spans, _) = self.compute_protected_spans();
        let (spb, sr) = (self.seconds_per_beat(), f64::from(self.sample_rate_hz));
        (0..self.markers.len().saturating_sub(1))
            .map(|idx| {
                let (l, r) = (self.markers[idx], self.markers[idx + 1]);
                let n = r.source_sample.saturating_sub(l.source_sample);
                let ratio =
                    ((r.local_beat - l.local_beat) * spb) / (n as f64 / sr).max(RATIO_EPSILON);
                let prot = overlap_samples(&spans, l.source_sample, r.source_sample);
                WarpSegmentSummary {
                    segment_index: idx,
                    start_source_sample: l.source_sample,
                    end_source_sample: r.source_sample,
                    nominal_stretch_ratio: ratio,
                    protected_samples: prot,
                    tail_effective_stretch_ratio: compute_tail_ratio(n, prot, ratio),
                }
            })
            .collect()
    }

    pub fn apply_anti_tearing_guardrail(&mut self) -> Result<GuardrailRepairResult, WarpSpecError> {
        self.guardrail.validate()?;
        let (spb, sr) = (self.seconds_per_beat(), f64::from(self.sample_rate_hz));
        let (mut ratios, mut adj, mut notes) = (Vec::new(), 0usize, Vec::new());
        for seg in self.segment_summaries() {
            let raw = seg.nominal_stretch_ratio;
            let mut safe = raw.clamp(
                self.guardrail.min_stretch_ratio,
                self.guardrail.max_stretch_ratio,
            );
            let mut changed = (safe - raw).abs() > 1e-6;
            if changed {
                notes.push(format!(
                    "第 {} 段拉伸比由 {:.4}x 钳制至 {:.4}x。",
                    seg.segment_index, raw, safe
                ));
            }
            if let Some(&prev) = ratios.last() {
                let lo = prev / self.guardrail.max_adjacent_ratio_jump;
                let hi = prev * self.guardrail.max_adjacent_ratio_jump;
                let sm = safe.clamp(lo, hi).clamp(
                    self.guardrail.min_stretch_ratio,
                    self.guardrail.max_stretch_ratio,
                );
                if (sm - safe).abs() > 1e-6 {
                    changed = true;
                    notes.push(format!(
                        "第 {} 段相邻跃迁平滑：{:.4}x -> {:.4}x。",
                        seg.segment_index, safe, sm
                    ));
                    safe = sm;
                }
            }
            if changed {
                adj += 1;
            }
            ratios.push(safe);
        }
        let (mut clamped, mut cursor) = (0usize, 0.0_f64);
        self.markers[0].local_beat = 0.0;
        for (i, ratio) in ratios.iter().enumerate() {
            let dt = ((self.markers[i + 1].source_sample - self.markers[i].source_sample) as f64
                / sr)
                * ratio;
            cursor += dt / spb;
            if (self.markers[i + 1].local_beat - cursor).abs() > 1e-6 {
                clamped += 1;
            }
            self.markers[i + 1].local_beat = cursor;
        }
        self.timeline_end_beat = self.timeline_start_beat + cursor;
        Ok(GuardrailRepairResult {
            adjusted_segments: adj,
            clamped_markers: clamped,
            resulting_duration_beats: cursor,
            notes_zh: notes,
        })
    }

    pub fn trim_clip_local_beats(&self, start_b: f64, end_b: f64) -> Result<Self, WarpSpecError> {
        let dur = self.clip_duration_beats();
        if !start_b.is_finite()
            || !end_b.is_finite()
            || start_b < -BEAT_EPSILON
            || end_b > dur + BEAT_EPSILON
            || end_b - start_b <= BEAT_EPSILON
        {
            return Err(WarpSpecError::InvalidSpec(format!(
                "裁剪区间 [{:.4}, {:.4}] 超出 [0.0, {:.4}]。",
                start_b, end_b, dur
            )));
        }
        let (sb, eb) = (start_b.clamp(0.0, dur), end_b.clamp(0.0, dur));
        let (ss, es) = (
            self.local_beat_to_source_sample(sb)?.round() as u64,
            self.local_beat_to_source_sample(eb)?.round() as u64,
        );
        if ss >= es {
            return Err(WarpSpecError::InvalidSpec(format!(
                "裁剪后采样退化：{} >= {}。",
                ss, es
            )));
        }
        let mut new_m = vec![WarpMarker::new(ss, 0.0, true)];
        for m in &self.markers {
            if m.source_sample > ss
                && m.source_sample < es
                && m.local_beat > sb + BEAT_EPSILON
                && m.local_beat < eb - BEAT_EPSILON
            {
                new_m.push(WarpMarker::new(
                    m.source_sample,
                    m.local_beat - sb,
                    m.pinned,
                ));
            }
        }
        new_m.push(WarpMarker::new(es, eb - sb, true));
        let new_t = self
            .transients
            .iter()
            .copied()
            .filter(|t| t.sample_pos >= ss && t.sample_pos <= es)
            .collect();
        let trimmed = Self {
            source_start_sample: ss,
            source_end_sample: es,
            timeline_start_beat: self.timeline_start_beat + sb,
            timeline_end_beat: self.timeline_start_beat + eb,
            markers: new_m,
            transients: new_t,
            ..self.clone()
        };
        trimmed.validate()?;
        Ok(trimmed)
    }

    pub fn split_clip_at_local_beat(
        &self,
        split_b: f64,
        left_id: String,
        right_id: String,
    ) -> Result<(Self, Self), WarpSpecError> {
        let dur = self.clip_duration_beats();
        if !split_b.is_finite() || split_b <= BEAT_EPSILON || split_b >= dur - BEAT_EPSILON {
            return Err(WarpSpecError::InvalidSpec(format!(
                "拆分点 {:.4} 超出 (0.0, {:.4})。",
                split_b, dur
            )));
        }
        let (mut left, mut right) = (
            self.trim_clip_local_beats(0.0, split_b)?,
            self.trim_clip_local_beats(split_b, dur)?,
        );
        left.clip_id = left_id;
        right.clip_id = right_id;
        Ok((left, right))
    }

    pub fn diagnose_quality(&self) -> WarpQualityDiagnosticReport {
        use DiagnosticCode as C;
        use DiagnosticSeverity as S;
        let (g, pf, tw) = (&self.guardrail, &self.pitch_formant, &self.transient_window);
        let summaries = self.segment_summaries();
        let (spans, overlaps) = self.compute_protected_spans();
        let prot_sum: u64 = spans
            .iter()
            .map(|s| s.end_sample.saturating_sub(s.start_sample))
            .sum();
        let cov = (prot_sum as f64 / self.source_sample_count().max(1) as f64).clamp(0.0, 1.0);
        let (mut findings, mut counts, mut g_pen) = (Vec::new(), BTreeMap::new(), 0u32);
        let mut emit = |severity, code: DiagnosticCode, segment_index, message_zh| {
            *counts.entry(code).or_insert(0) += 1;
            findings.push(WarpDiagnosticFinding {
                severity,
                code,
                segment_index,
                message_zh,
                suggestion_zh: String::from(code.suggestion_zh()),
            });
        };
        if overlaps > 0 {
            let m = format!("检测到 {} 处瞬态保护窗口重叠并合并。", overlaps);
            emit(S::Info, C::TransientWindowOverlap, None, m);
        }
        if pf.mode == WarpAlgorithmMode::Repitch
            && (pf.formant_preserve || pf.formant_shift_semitones.abs() > 1e-6)
        {
            g_pen += 6;
            emit(
                S::Warning,
                C::FormantShiftIgnoredInRepitch,
                None,
                String::from("重采样模式下共振峰设置已旁路。"),
            );
        }
        let pitch = pf.total_pitch_semitones();
        if pf.mode != WarpAlgorithmMode::Repitch && pitch.abs() > 12.0 {
            g_pen += 14;
            emit(
                S::Warning,
                C::ExtremePitchShift,
                None,
                format!("移调 {:.2} 半音超建议阈值。", pitch),
            );
        }
        let formant = pf.effective_formant_shift_semitones();
        if formant.abs() > 8.0 {
            g_pen += 10;
            emit(
                S::Warning,
                C::ExtremeFormantShift,
                None,
                format!("有效共振峰偏移 {:.2} 半音。", formant),
            );
        }
        let (mut min_r, mut max_r, mut max_jump) = (f64::INFINITY, 0.0_f64, 1.0_f64);
        let (mut risk_segs, mut has_err, mut prev_r, mut opt_cnt) =
            (0usize, false, None::<f64>, 0usize);
        let mut seg_diags = Vec::with_capacity(summaries.len());
        for seg in &summaries {
            let (r, idx) = (seg.nominal_stretch_ratio, seg.segment_index);
            let n = seg
                .end_source_sample
                .saturating_sub(seg.start_source_sample);
            min_r = min_r.min(r);
            max_r = max_r.max(r);
            let (mut pen, mut err, mut codes) = (0u32, false, BTreeSet::new());
            if n < g.min_segment_samples {
                pen += 20;
                codes.insert(C::MicroSegmentDetected);
                emit(
                    S::Warning,
                    C::MicroSegmentDetected,
                    Some(idx),
                    format!("第 {} 段仅 {} 采样。", idx, n),
                );
            }
            if r < g.warn_min_stretch_ratio {
                let severe = r < g.min_stretch_ratio - RATIO_EPSILON;
                pen += if severe { 45 } else { 18 };
                err |= severe;
                codes.insert(C::ExtremeCompression);
                let sev = if severe { S::Error } else { S::Warning };
                emit(
                    sev,
                    C::ExtremeCompression,
                    Some(idx),
                    format!("第 {} 段压缩比 {:.4}x。", idx, r),
                );
            }
            if r > g.warn_max_stretch_ratio {
                let severe = r > g.max_stretch_ratio + RATIO_EPSILON;
                pen += if severe { 45 } else { 18 };
                err |= severe;
                codes.insert(C::ExtremeExpansion);
                let sev = if severe { S::Error } else { S::Warning };
                emit(
                    sev,
                    C::ExtremeExpansion,
                    Some(idx),
                    format!("第 {} 段拉伸比 {:.4}x。", idx, r),
                );
            }
            if let Some(prev) = prev_r {
                let jump = (r / prev).max(prev / r);
                max_jump = max_jump.max(jump);
                if jump > g.max_adjacent_ratio_jump + RATIO_EPSILON {
                    pen += 35;
                    err = true;
                    codes.insert(C::AdjacentRatioJump);
                    emit(
                        S::Error,
                        C::AdjacentRatioJump,
                        Some(idx),
                        format!("第 {} 段相邻跃迁 {:.3}x。", idx, jump),
                    );
                }
            }
            prev_r = Some(r);
            if seg.protected_samples > 0
                && seg.tail_effective_stretch_ratio > g.max_stretch_ratio + RATIO_EPSILON
            {
                pen += 25;
                err = true;
                codes.insert(C::TransientTailOverstretch);
                let m = format!(
                    "第 {} 段尾段实际拉伸比 {:.4}x。",
                    idx, seg.tail_effective_stretch_ratio
                );
                emit(S::Error, C::TransientTailOverstretch, Some(idx), m);
            }
            if codes.is_empty() {
                codes.insert(C::OptimalRange);
                opt_cnt += 1;
            }
            if err {
                has_err = true;
                risk_segs += 1;
            }
            let score = 100u8.saturating_sub(pen.min(100) as u8);
            let p_ratio = if n == 0 {
                0.0
            } else {
                (seg.protected_samples as f64 / n as f64).clamp(0.0, 1.0)
            };
            seg_diags.push(WarpSegmentDiagnostic {
                segment_index: idx,
                nominal_stretch_ratio: r,
                tail_effective_stretch_ratio: seg.tail_effective_stretch_ratio,
                effective_pitch_semitones: pf.effective_pitch_semitones_for_stretch(r),
                protected_sample_ratio: p_ratio,
                quality_score: score,
                grade: StretchQualityGrade::from_score(score, err),
                codes,
            });
        }
        drop(emit);
        if opt_cnt > 0 {
            counts.insert(C::OptimalRange, opt_cnt);
        }
        let avg = if seg_diags.is_empty() {
            100
        } else {
            (seg_diags
                .iter()
                .map(|s| u32::from(s.quality_score))
                .sum::<u32>()
                / seg_diags.len() as u32) as u8
        };
        let min_s = seg_diags
            .iter()
            .map(|s| s.quality_score)
            .min()
            .map_or(100, |v| v);
        let overall_score =
            (((u32::from(avg) + u32::from(min_s)) / 2) as u8).saturating_sub(g_pen.min(100) as u8);
        let overall_grade = StretchQualityGrade::from_score(overall_score, has_err);
        let prot_cnt = self
            .transients
            .iter()
            .filter(|a| tw.enabled && (a.locked || a.strength >= 1.0 - tw.sensitivity))
            .count();
        let safe_min = if min_r.is_finite() { min_r } else { 1.0 };
        let summary_zh = format!(
            "片段「{}」[{}] 诊断：评级「{}」（{} 分），{} 段，拉伸 {:.3}x–{:.3}x，最大跃迁 {:.3}x，保护瞬态 {} 处（{:.1}%），高危 {} 段。",
            self.clip_id,
            pf.mode.label_zh(),
            overall_grade.label_zh(),
            overall_score,
            seg_diags.len(),
            safe_min,
            max_r,
            max_jump,
            prot_cnt,
            cov * 100.0,
            risk_segs
        );
        WarpQualityDiagnosticReport {
            overall_grade,
            overall_score,
            min_stretch_ratio: safe_min,
            max_stretch_ratio: max_r,
            max_adjacent_ratio_jump: max_jump,
            protected_transient_count: prot_cnt,
            protected_sample_coverage_ratio: cov,
            tearing_risk_segment_count: risk_segs,
            code_counts: counts,
            segment_diagnostics: seg_diags,
            findings: findings,
            summary_zh,
        }
    }

    fn commit_markers(&mut self, cand: Vec<WarpMarker>) -> Result<(), WarpSpecError> {
        let old = core::mem::replace(&mut self.markers, cand);
        if self.guardrail.policy == TearingGuardrailPolicy::Reject
            && let Err(err) = self.verify_guardrail_limits()
        {
            self.markers = old;
            return Err(err);
        }
        Ok(())
    }

    fn verify_guardrail_limits(&self) -> Result<(), WarpSpecError> {
        let g = &self.guardrail;
        let mut prev_r: Option<f64> = None;
        for seg in self.segment_summaries() {
            let r = seg.nominal_stretch_ratio;
            if r < g.min_stretch_ratio - RATIO_EPSILON || r > g.max_stretch_ratio + RATIO_EPSILON {
                return Err(WarpSpecError::ExtremeStretchRejected {
                    segment_index: seg.segment_index,
                    stretch_ratio: r,
                    min_ratio: g.min_stretch_ratio,
                    max_ratio: g.max_stretch_ratio,
                });
            }
            if let Some(prev) = prev_r
                && (r / prev).max(prev / r) > g.max_adjacent_ratio_jump + RATIO_EPSILON
            {
                return Err(WarpSpecError::AdjacentRatioJumpRejected {
                    segment_index: seg.segment_index,
                    prev_ratio: prev,
                    next_ratio: r,
                    max_jump: g.max_adjacent_ratio_jump,
                });
            }
            prev_r = Some(r);
        }
        Ok(())
    }

    fn safe_beat_window(&self, prev: WarpMarker, next: WarpMarker, sample: u64) -> (f64, f64) {
        let (g, spb, sr) = (
            &self.guardrail,
            self.seconds_per_beat(),
            f64::from(self.sample_rate_hz),
        );
        let (ls, rs) = (
            (sample - prev.source_sample) as f64 / sr,
            (next.source_sample - sample) as f64 / sr,
        );
        let lo = (prev.local_beat + ls * g.min_stretch_ratio / spb)
            .max(next.local_beat - rs * g.max_stretch_ratio / spb)
            .max(prev.local_beat + BEAT_EPSILON * 10.0);
        let hi = (prev.local_beat + ls * g.max_stretch_ratio / spb)
            .min(next.local_beat - rs * g.min_stretch_ratio / spb)
            .min(next.local_beat - BEAT_EPSILON * 10.0);
        (lo, hi)
    }
}

fn check_range(val: f64, min: f64, max: f64, field: &str) -> Result<(), WarpSpecError> {
    if !val.is_finite() || val < min || val > max {
        return Err(WarpSpecError::InvalidSpec(format!(
            "参数 {} 无效：{:.3}。",
            field, val
        )));
    }
    Ok(())
}

fn validate_transients(
    anchors: &[TransientAnchor],
    start: u64,
    end: u64,
) -> Result<(), WarpSpecError> {
    for a in anchors {
        if a.sample_pos < start || a.sample_pos > end {
            return Err(WarpSpecError::InvalidSpec(format!(
                "瞬态采样 {} 越界。",
                a.sample_pos
            )));
        }
        check_range(a.strength, 0.0, 1.0, "瞬态强度")?;
    }
    Ok(())
}

fn validate_marker_table(
    markers: &[WarpMarker],
    start: u64,
    end: u64,
    dur: f64,
) -> Result<(), WarpSpecError> {
    if markers.len() < 2
        || markers[0].source_sample != start
        || markers[0].local_beat.abs() > BEAT_EPSILON
        || markers[markers.len() - 1].source_sample != end
        || (markers[markers.len() - 1].local_beat - dur).abs() > 1e-6
    {
        return Err(WarpSpecError::InvalidSpec(String::from(
            "弹性变形首尾边界锚点无效。",
        )));
    }
    for i in 1..markers.len() {
        let (p, c) = (markers[i - 1], markers[i]);
        if !c.local_beat.is_finite()
            || c.source_sample <= p.source_sample
            || c.local_beat <= p.local_beat + BEAT_EPSILON
        {
            return Err(WarpSpecError::InvalidSpec(format!(
                "第 {} 个锚点破坏单调递增约束。",
                i
            )));
        }
    }
    Ok(())
}

fn overlap_samples(spans: &[ProtectedSampleSpan], s0: u64, s1: u64) -> u64 {
    spans
        .iter()
        .filter(|x| x.end_sample > s0 && x.start_sample < s1)
        .map(|x| x.end_sample.min(s1).saturating_sub(x.start_sample.max(s0)))
        .sum()
}

fn compute_tail_ratio(n: u64, prot: u64, nominal: f64) -> f64 {
    let tail = n.saturating_sub(prot);
    if prot == 0 || tail == 0 {
        return nominal;
    }
    ((n as f64) * nominal - (prot as f64)).max(RATIO_EPSILON * tail as f64) / (tail as f64)
}

fn piecewise_map(
    markers: &[WarpMarker],
    query: f64,
    lo: f64,
    hi: f64,
    key: fn(WarpMarker) -> f64,
    val: fn(WarpMarker) -> f64,
    label: &str,
) -> Result<f64, WarpSpecError> {
    if !query.is_finite() || query < lo - BEAT_EPSILON || query > hi + BEAT_EPSILON {
        return Err(WarpSpecError::QueryOutOfRange(format!(
            "{} {:.4} 越界",
            label, query
        )));
    }
    let x = query.clamp(lo, hi);
    let idx = markers.partition_point(|&m| key(m) <= x);
    if idx == 0 {
        return Ok(val(markers[0]));
    }
    if idx >= markers.len() {
        return Ok(val(markers[markers.len() - 1]));
    }
    let (l, r) = (markers[idx - 1], markers[idx]);
    Ok(val(l) + ((x - key(l)) / (key(r) - key(l))) * (val(r) - val(l)))
}

#[cfg(test)]
mod tests;
