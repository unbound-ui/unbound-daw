use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_ABSOLUTE_RATIO: f64 = 0.0625;
const MAX_ABSOLUTE_RATIO: f64 = 16.0;
const DEFAULT_MIN_RATIO: f64 = 0.25;
const DEFAULT_MAX_RATIO: f64 = 4.0;
const DEFAULT_MAX_RATIO_JUMP: f64 = 2.5;
const DEFAULT_MIN_SOURCE_FRAMES: u64 = 16;
const DEFAULT_MIN_TARGET_TICKS: i64 = 4;
const RATIO_EPSILON: f64 = 1e-6;
const SILENCE_FLOOR_ENERGY: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum WarpSpecError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidPpq {
        value: u32,
    },
    InvalidTempoBpm {
        value: f64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidClipSpan {
        source_start: u64,
        source_end: u64,
        tick_start: i64,
        tick_end: i64,
    },
    InvalidDetectorConfig {
        reason: String,
    },
    InvalidStretchPolicy {
        reason: String,
    },
    InvalidQuantizePolicy {
        reason: String,
    },
    InvalidMarkerWeight {
        value: f64,
    },
    EmptyAudioBuffer,
    DuplicateMarkerId {
        marker_id: u64,
    },
    MarkerNotFound {
        marker_id: u64,
    },
    ProtectedBoundaryMarker {
        marker_id: u64,
    },
    LockedMarkerModification {
        marker_id: u64,
    },
    LockedBoundaryViolation {
        marker_id: u64,
        proposed_tick: i64,
        limit_tick: i64,
    },
    DuplicateSourceFrame {
        source_frame: u64,
    },
    SourceOrderViolation {
        left_id: u64,
        right_id: u64,
        left_frame: u64,
        right_frame: u64,
    },
    TargetOrderViolation {
        left_id: u64,
        right_id: u64,
        left_tick: i64,
        right_tick: i64,
    },
    StretchRatioOutOfBounds {
        segment_index: usize,
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    AdjacentRatioJumpExceeded {
        left_index: usize,
        right_index: usize,
        jump: f64,
        max_jump: f64,
    },
    SegmentTooShort {
        segment_index: usize,
        source_frames: u64,
        target_ticks: i64,
    },
    SourceFrameOutOfClipBounds {
        source_frame: u64,
        start_frame: u64,
        end_frame: u64,
    },
    TargetTickOutOfClipBounds {
        target_tick: i64,
        start_tick: i64,
        end_tick: i64,
    },
    QuantizePlanMismatch {
        marker_id: u64,
    },
    ArithmeticOverflow {
        context: String,
    },
    NoWarpSegmentsAvailable,
}

impl fmt::Display for WarpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率 {} Hz 超出允许范围 [{}, {}]",
                    value, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidPpq { value } => {
                write!(
                    f,
                    "每四分音符刻度数 PPQ {} 超出允许范围 [{}, {}]",
                    value, MIN_PPQ, MAX_PPQ
                )
            }
            Self::InvalidTempoBpm { value } => {
                write!(
                    f,
                    "速度 BPM {} 无效，必须在 [{}, {}] 且为有限数值",
                    value, MIN_TEMPO_BPM, MAX_TEMPO_BPM
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号 {}/{} 无效，分子需大于 0 且分母需为 2 的幂",
                    numerator, denominator
                )
            }
            Self::InvalidClipSpan {
                source_start,
                source_end,
                tick_start,
                tick_end,
            } => {
                write!(
                    f,
                    "音频片段边界无效：源采样 [{}, {}]，时间线刻度 [{}, {}]",
                    source_start, source_end, tick_start, tick_end
                )
            }
            Self::InvalidDetectorConfig { reason } => write!(f, "瞬态探测配置无效：{}", reason),
            Self::InvalidStretchPolicy { reason } => write!(f, "弹性拉伸约束策略无效：{}", reason),
            Self::InvalidQuantizePolicy { reason } => write!(f, "拍点量化策略无效：{}", reason),
            Self::InvalidMarkerWeight { value } => {
                write!(f, "锚点权重 {} 无效，必须位于 [0.0, 1.0] 区间内", value)
            }
            Self::EmptyAudioBuffer => write!(f, "输入音频缓冲为空，无法执行瞬态探测"),
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "Warp 标记标识 {} 已存在", marker_id)
            }
            Self::MarkerNotFound { marker_id } => {
                write!(f, "未找到标识为 {} 的 Warp 标记", marker_id)
            }
            Self::ProtectedBoundaryMarker { marker_id } => {
                write!(
                    f,
                    "Warp 标记 {} 为片段边界锚点，禁止删除或越界修改",
                    marker_id
                )
            }
            Self::LockedMarkerModification { marker_id } => {
                write!(f, "Warp 标记 {} 已锁定，禁止移动或删除", marker_id)
            }
            Self::LockedBoundaryViolation {
                marker_id,
                proposed_tick,
                limit_tick,
            } => {
                write!(
                    f,
                    "Warp 标记 {} 的目标刻度 {} 越过锁定边界刻度 {}",
                    marker_id, proposed_tick, limit_tick
                )
            }
            Self::DuplicateSourceFrame { source_frame } => {
                write!(f, "源采样位置 {} 存在重复的 Warp 标记锚点", source_frame)
            }
            Self::SourceOrderViolation {
                left_id,
                right_id,
                left_frame,
                right_frame,
            } => {
                write!(
                    f,
                    "源采样单调性被破坏：标记 {}({}) 不得大于或等于标记 {}({})",
                    left_id, left_frame, right_id, right_frame
                )
            }
            Self::TargetOrderViolation {
                left_id,
                right_id,
                left_tick,
                right_tick,
            } => {
                write!(
                    f,
                    "目标时间线单调性被破坏：标记 {}({}) 不得大于或等于标记 {}({})",
                    left_id, left_tick, right_id, right_tick
                )
            }
            Self::StretchRatioOutOfBounds {
                segment_index,
                ratio,
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "分段 {} 的弹性拉伸比 {:.4} 超出约束范围 [{:.4}, {:.4}]",
                    segment_index, ratio, min_ratio, max_ratio
                )
            }
            Self::AdjacentRatioJumpExceeded {
                left_index,
                right_index,
                jump,
                max_jump,
            } => {
                write!(
                    f,
                    "相邻分段 {} 与 {} 的拉伸比跳变倍率 {:.4} 超过上限 {:.4}",
                    left_index, right_index, jump, max_jump
                )
            }
            Self::SegmentTooShort {
                segment_index,
                source_frames,
                target_ticks,
            } => {
                write!(
                    f,
                    "分段 {} 过短：源采样 {} 帧，目标刻度 {} ticks",
                    segment_index, source_frames, target_ticks
                )
            }
            Self::SourceFrameOutOfClipBounds {
                source_frame,
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "源采样 {} 超出片段范围 [{}, {}]",
                    source_frame, start_frame, end_frame
                )
            }
            Self::TargetTickOutOfClipBounds {
                target_tick,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "目标刻度 {} 超出片段时间线范围 [{}, {}]",
                    target_tick, start_tick, end_tick
                )
            }
            Self::QuantizePlanMismatch { marker_id } => {
                write!(
                    f,
                    "拍点量化方案与当前标记集合不一致：缺少标记 {}",
                    marker_id
                )
            }
            Self::ArithmeticOverflow { context } => write!(f, "数值计算溢出：{}", context),
            Self::NoWarpSegmentsAvailable => write!(f, "没有可用的 Warp 分段用于时间映射"),
        }
    }
}

impl Error for WarpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransientId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpSegmentId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceFrame(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineTick(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(pub u32);

impl SampleRateHz {
    pub fn new(value: u32) -> Result<Self, WarpSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&value) {
            return Err(WarpSpecError::InvalidSampleRate { value });
        }
        Ok(Self(value))
    }

    pub fn frames_from_ms(self, ms: f64) -> Result<u64, WarpSpecError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(WarpSpecError::InvalidDetectorConfig {
                reason: "毫秒时长必须为非负有限数值".to_string(),
            });
        }
        let frames = (self.0 as f64) * (ms / 1000.0);
        if !frames.is_finite() || frames > u64::MAX as f64 {
            return Err(WarpSpecError::ArithmeticOverflow {
                context: "毫秒转采样帧数溢出".to_string(),
            });
        }
        Ok(frames.round() as u64)
    }

    pub fn frames_to_seconds(self, frames: u64) -> f64 {
        (frames as f64) / (self.0 as f64)
    }

    pub fn frames_to_ticks(
        self,
        frames: u64,
        tempo_bpm: f64,
        ppq: u32,
    ) -> Result<f64, WarpSpecError> {
        validate_tempo_bpm(tempo_bpm)?;
        validate_ppq(ppq)?;
        let seconds = self.frames_to_seconds(frames);
        let beats = seconds * (tempo_bpm / 60.0);
        Ok(beats * (ppq as f64))
    }

    pub fn ticks_to_frames(
        self,
        ticks: f64,
        tempo_bpm: f64,
        ppq: u32,
    ) -> Result<f64, WarpSpecError> {
        validate_tempo_bpm(tempo_bpm)?;
        validate_ppq(ppq)?;
        if !ticks.is_finite() {
            return Err(WarpSpecError::ArithmeticOverflow {
                context: "刻度转采样帧数时输入非有限".to_string(),
            });
        }
        let beats = ticks / (ppq as f64);
        let seconds = beats * (60.0 / tempo_bpm);
        Ok(seconds * (self.0 as f64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, WarpSpecError> {
        if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() || denominator > 64
        {
            return Err(WarpSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn ticks_per_bar(self, ppq: u32) -> Result<i64, WarpSpecError> {
        validate_ppq(ppq)?;
        let raw = (ppq as f64) * 4.0 * (self.numerator as f64) / (self.denominator as f64);
        if !raw.is_finite() || raw < 1.0 || raw > i64::MAX as f64 {
            return Err(WarpSpecError::ArithmeticOverflow {
                context: "小节刻度数计算溢出".to_string(),
            });
        }
        Ok(raw.round() as i64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransientDetectionMode {
    EnergyFlux,
    SpectralHighFreqWeighted,
    DualBandPercussive,
    AdaptiveEnvelopeSlope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransientAnchorKind {
    Kick,
    Snare,
    HiHat,
    TonalAttack,
    GeneralOnset,
    ManualUser,
}

impl TransientAnchorKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓瞬态",
            Self::Snare => "军鼓瞬态",
            Self::HiHat => "踩镲瞬态",
            Self::TonalAttack => "音高起音",
            Self::GeneralOnset => "通用瞬态",
            Self::ManualUser => "手动锚点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientAnchor {
    pub id: TransientId,
    pub source_frame: SourceFrame,
    pub zero_crossing_frame: SourceFrame,
    pub strength: f64,
    pub prominence_db: f64,
    pub attack_slope: f64,
    pub high_freq_ratio: f64,
    pub confidence: f64,
    pub kind: TransientAnchorKind,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientDetectorConfig {
    pub mode: TransientDetectionMode,
    pub sensitivity: f64,
    pub min_separation_ms: f64,
    pub min_strength: f64,
    pub energy_window_frames: usize,
    pub hop_frames: usize,
    pub zero_crossing_snap_frames: usize,
    pub max_anchors: usize,
    pub adaptive_baseline_windows: usize,
}

impl Default for TransientDetectorConfig {
    fn default() -> Self {
        Self {
            mode: TransientDetectionMode::DualBandPercussive,
            sensitivity: 0.65,
            min_separation_ms: 45.0,
            min_strength: 0.15,
            energy_window_frames: 128,
            hop_frames: 64,
            zero_crossing_snap_frames: 48,
            max_anchors: 512,
            adaptive_baseline_windows: 8,
        }
    }
}

impl TransientDetectorConfig {
    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if !self.sensitivity.is_finite() || !(0.0..=1.0).contains(&self.sensitivity) {
            return Err(WarpSpecError::InvalidDetectorConfig {
                reason: "探测灵敏度必须位于 [0.0, 1.0] 区间内".to_string(),
            });
        }
        if !self.min_separation_ms.is_finite() || self.min_separation_ms < 1.0 {
            return Err(WarpSpecError::InvalidDetectorConfig {
                reason: "最小瞬态间距必须大于等于 1.0 毫秒".to_string(),
            });
        }
        if !self.min_strength.is_finite() || !(0.0..=1.0).contains(&self.min_strength) {
            return Err(WarpSpecError::InvalidDetectorConfig {
                reason: "最小瞬态强度阈值必须位于 [0.0, 1.0] 区间内".to_string(),
            });
        }
        if self.energy_window_frames < 4
            || self.hop_frames == 0
            || self.hop_frames > self.energy_window_frames
        {
            return Err(WarpSpecError::InvalidDetectorConfig {
                reason: "能量窗口帧数需大于等于 4 且步进帧数在 [1, 窗口帧数] 范围内".to_string(),
            });
        }
        if self.max_anchors == 0 {
            return Err(WarpSpecError::InvalidDetectorConfig {
                reason: "最大锚点数量必须大于 0".to_string(),
            });
        }
        if self.adaptive_baseline_windows == 0 {
            return Err(WarpSpecError::InvalidDetectorConfig {
                reason: "自适应基线窗口数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct TransientDetector {
    config: TransientDetectorConfig,
}

impl TransientDetector {
    pub fn new(config: TransientDetectorConfig) -> Result<Self, WarpSpecError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &TransientDetectorConfig {
        &self.config
    }

    pub fn detect(
        &self,
        samples: &[f32],
        sample_rate: SampleRateHz,
    ) -> Result<Vec<TransientAnchor>, WarpSpecError> {
        if samples.is_empty() {
            return Err(WarpSpecError::EmptyAudioBuffer);
        }
        let win = self.config.energy_window_frames;
        let hop = self.config.hop_frames;
        if samples.len() < win {
            return Ok(Vec::new());
        }

        let min_sep_frames = sample_rate.frames_from_ms(self.config.min_separation_ms)?;
        let mut frame_positions = Vec::new();
        let mut energies = Vec::new();
        let mut hf_energies = Vec::new();
        let mut pos = 0usize;
        while pos + win <= samples.len() {
            let slice = &samples[pos..pos + win];
            let (rms, hf_rms) = compute_window_energy(slice);
            frame_positions.push(pos as u64);
            energies.push(rms);
            hf_energies.push(hf_rms);
            pos = pos.saturating_add(hop);
        }

        if energies.len() < 3 {
            return Ok(Vec::new());
        }

        let mut novelties = vec![0.0_f64; energies.len()];
        let mut max_novelty = SILENCE_FLOOR_ENERGY;
        for idx in 1..energies.len() {
            let raw = match self.config.mode {
                TransientDetectionMode::EnergyFlux => (energies[idx] - energies[idx - 1]).max(0.0),
                TransientDetectionMode::SpectralHighFreqWeighted => {
                    let flux = (energies[idx] - energies[idx - 1]).max(0.0);
                    let hf_flux = (hf_energies[idx] - hf_energies[idx - 1]).max(0.0);
                    0.45 * flux + 0.55 * hf_flux
                }
                TransientDetectionMode::DualBandPercussive => {
                    let flux = (energies[idx] - energies[idx - 1]).max(0.0);
                    let hf_flux = (hf_energies[idx] - hf_energies[idx - 1]).max(0.0);
                    let lf_curr = (energies[idx] - hf_energies[idx] * 0.5).max(0.0);
                    let lf_prev = (energies[idx - 1] - hf_energies[idx - 1] * 0.5).max(0.0);
                    let lf_flux = (lf_curr - lf_prev).max(0.0);
                    0.35 * flux + 0.35 * hf_flux + 0.30 * lf_flux
                }
                TransientDetectionMode::AdaptiveEnvelopeSlope => {
                    let d1 = (energies[idx] - energies[idx - 1]).max(0.0);
                    let d2 = if idx >= 2 {
                        ((energies[idx] - energies[idx - 1])
                            - (energies[idx - 1] - energies[idx - 2]))
                            .max(0.0)
                    } else {
                        0.0
                    };
                    0.6 * d1 + 0.4 * d2
                }
            };
            novelties[idx] = raw;
            if raw > max_novelty {
                max_novelty = raw;
            }
        }

        let threshold_scale = 1.15 - self.config.sensitivity * 0.95;
        let baseline_span = self.config.adaptive_baseline_windows;
        let mut anchors: Vec<TransientAnchor> = Vec::new();
        let mut next_id = 1u64;

        for idx in 1..(novelties.len() - 1) {
            let value = novelties[idx];
            if value <= novelties[idx - 1] || value < novelties[idx + 1] {
                continue;
            }
            let start = idx.saturating_sub(baseline_span);
            let end = (idx + baseline_span + 1).min(novelties.len());
            let mut sum = 0.0;
            let mut count = 0usize;
            for item in &novelties[start..end] {
                sum += *item;
                count += 1;
            }
            let local_mean = if count > 0 { sum / (count as f64) } else { 0.0 };
            let adaptive_threshold =
                local_mean * (1.0 + threshold_scale) + max_novelty * (0.04 * threshold_scale);
            if value < adaptive_threshold || value <= SILENCE_FLOOR_ENERGY {
                continue;
            }
            let strength = (value / max_novelty).clamp(0.0, 1.0);
            if strength < self.config.min_strength {
                continue;
            }
            let source_frame = frame_positions[idx];
            if let Some(last) = anchors.last_mut() {
                if source_frame.saturating_sub(last.source_frame.0) < min_sep_frames {
                    if strength > last.strength {
                        let zc = snap_zero_crossing(
                            samples,
                            source_frame,
                            self.config.zero_crossing_snap_frames,
                        );
                        let hf_ratio = compute_hf_ratio(energies[idx], hf_energies[idx]);
                        let prominence_db = compute_prominence_db(value, local_mean);
                        let kind = classify_anchor(strength, hf_ratio, value);
                        let confidence = (strength * 0.7
                            + (prominence_db / 24.0).clamp(0.0, 1.0) * 0.3)
                            .clamp(0.0, 1.0);
                        last.source_frame = SourceFrame(source_frame);
                        last.zero_crossing_frame = SourceFrame(zc);
                        last.strength = strength;
                        last.prominence_db = prominence_db;
                        last.attack_slope = value;
                        last.high_freq_ratio = hf_ratio;
                        last.confidence = confidence;
                        last.kind = kind;
                    }
                    continue;
                }
            }
            let zc =
                snap_zero_crossing(samples, source_frame, self.config.zero_crossing_snap_frames);
            let hf_ratio = compute_hf_ratio(energies[idx], hf_energies[idx]);
            let prominence_db = compute_prominence_db(value, local_mean);
            let kind = classify_anchor(strength, hf_ratio, value);
            let confidence =
                (strength * 0.7 + (prominence_db / 24.0).clamp(0.0, 1.0) * 0.3).clamp(0.0, 1.0);
            anchors.push(TransientAnchor {
                id: TransientId(next_id),
                source_frame: SourceFrame(source_frame),
                zero_crossing_frame: SourceFrame(zc),
                strength,
                prominence_db,
                attack_slope: value,
                high_freq_ratio: hf_ratio,
                confidence,
                kind,
                locked: false,
            });
            next_id = next_id.saturating_add(1);
        }

        if anchors.len() > self.config.max_anchors {
            anchors.sort_by(|a, b| {
                b.strength
                    .partial_cmp(&a.strength)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.source_frame.cmp(&b.source_frame))
            });
            anchors.truncate(self.config.max_anchors);
            anchors.sort_by_key(|a| a.source_frame);
        }

        Ok(anchors)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpMarkerKind {
    ClipStartBoundary,
    ClipEndBoundary,
    AutoTransient,
    UserAnchor,
    LockedGuard,
    PseudoAnchor,
}

impl WarpMarkerKind {
    pub fn is_boundary(self) -> bool {
        matches!(self, Self::ClipStartBoundary | Self::ClipEndBoundary)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClipStartBoundary => "片段起点边界",
            Self::ClipEndBoundary => "片段终点边界",
            Self::AutoTransient => "自动瞬态锚点",
            Self::UserAnchor => "用户锚点",
            Self::LockedGuard => "锁定护栏",
            Self::PseudoAnchor => "辅助插值锚点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub transient_id: Option<TransientId>,
    pub source_frame: SourceFrame,
    pub target_tick: TimelineTick,
    pub locked: bool,
    pub kind: WarpMarkerKind,
    pub weight: f64,
    pub label: String,
}

impl WarpMarker {
    pub fn new(
        id: WarpMarkerId,
        transient_id: Option<TransientId>,
        source_frame: SourceFrame,
        target_tick: TimelineTick,
        locked: bool,
        kind: WarpMarkerKind,
        weight: f64,
        label: String,
    ) -> Result<Self, WarpSpecError> {
        if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
            return Err(WarpSpecError::InvalidMarkerWeight { value: weight });
        }
        Ok(Self {
            id,
            transient_id,
            source_frame,
            target_tick,
            locked: locked || kind.is_boundary() || kind == WarpMarkerKind::LockedGuard,
            kind,
            weight,
            label,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StretchAlgorithmKind {
    BeatsPercussive,
    TonesMonophonic,
    TextureAmbient,
    RePitchTape,
    ComplexProFormant,
}

impl StretchAlgorithmKind {
    pub fn recommended_ratio_bounds(self) -> (f64, f64) {
        match self {
            Self::BeatsPercussive => (0.5, 2.0),
            Self::TonesMonophonic => (0.5, 2.5),
            Self::TextureAmbient => (0.25, 4.0),
            Self::RePitchTape => (0.125, 8.0),
            Self::ComplexProFormant => (0.35, 3.0),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BeatsPercussive => "节奏打击切片",
            Self::TonesMonophonic => "单音音高保持",
            Self::TextureAmbient => "纹理氛围拉伸",
            Self::RePitchTape => "磁带变速重采样",
            Self::ComplexProFormant => "复合共振峰保持",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StretchConstraintMode {
    RejectOutOfBounds,
    ClampToNearestLimit,
    DistributeToNeighbors,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchConstraintPolicy {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub min_segment_source_frames: u64,
    pub min_segment_target_ticks: i64,
    pub max_adjacent_ratio_jump: f64,
    pub algorithm: StretchAlgorithmKind,
    pub constraint_mode: StretchConstraintMode,
}

impl Default for StretchConstraintPolicy {
    fn default() -> Self {
        Self {
            min_ratio: DEFAULT_MIN_RATIO,
            max_ratio: DEFAULT_MAX_RATIO,
            min_segment_source_frames: DEFAULT_MIN_SOURCE_FRAMES,
            min_segment_target_ticks: DEFAULT_MIN_TARGET_TICKS,
            max_adjacent_ratio_jump: DEFAULT_MAX_RATIO_JUMP,
            algorithm: StretchAlgorithmKind::BeatsPercussive,
            constraint_mode: StretchConstraintMode::ClampToNearestLimit,
        }
    }
}

impl StretchConstraintPolicy {
    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if !self.min_ratio.is_finite()
            || !self.max_ratio.is_finite()
            || self.min_ratio < MIN_ABSOLUTE_RATIO
            || self.max_ratio > MAX_ABSOLUTE_RATIO
            || self.min_ratio > self.max_ratio
        {
            return Err(WarpSpecError::InvalidStretchPolicy {
                reason: format!(
                    "拉伸比范围 [{}, {}] 必须在 [{}, {}] 内且下限不大于上限",
                    self.min_ratio, self.max_ratio, MIN_ABSOLUTE_RATIO, MAX_ABSOLUTE_RATIO
                ),
            });
        }
        if self.min_segment_source_frames == 0 {
            return Err(WarpSpecError::InvalidStretchPolicy {
                reason: "最小分段源采样帧数必须大于 0".to_string(),
            });
        }
        if self.min_segment_target_ticks <= 0 {
            return Err(WarpSpecError::InvalidStretchPolicy {
                reason: "最小分段目标刻度必须大于 0".to_string(),
            });
        }
        if !self.max_adjacent_ratio_jump.is_finite() || self.max_adjacent_ratio_jump < 1.0 {
            return Err(WarpSpecError::InvalidStretchPolicy {
                reason: "相邻分段拉伸比跳变上限必须大于等于 1.0".to_string(),
            });
        }
        Ok(())
    }

    pub fn for_algorithm(algorithm: StretchAlgorithmKind) -> Self {
        let (min_ratio, max_ratio) = algorithm.recommended_ratio_bounds();
        Self {
            algorithm,
            min_ratio,
            max_ratio,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpSegment {
    pub id: WarpSegmentId,
    pub index: usize,
    pub left_marker_id: WarpMarkerId,
    pub right_marker_id: WarpMarkerId,
    pub source_start_frame: SourceFrame,
    pub source_end_frame: SourceFrame,
    pub target_start_tick: TimelineTick,
    pub target_end_tick: TimelineTick,
    pub source_duration_frames: u64,
    pub target_duration_ticks: i64,
    pub nominal_ticks: f64,
    pub stretch_ratio: f64,
    pub speed_factor: f64,
    pub locked_span: bool,
    pub within_bounds: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonotonicityIssueKind {
    DuplicateSourceFrame,
    SourceOrderInversion,
    CollapsedTargetSegment,
    TargetOrderInversion,
    ClipStartBoundaryMissing,
    ClipEndBoundaryMissing,
    SourceOutOfClipBounds,
    TargetOutOfClipBounds,
    LockedAnchorMoved,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonotonicityIssue {
    pub kind: MonotonicityIssueKind,
    pub left_marker_id: Option<WarpMarkerId>,
    pub right_marker_id: Option<WarpMarkerId>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonotonicityReport {
    pub is_valid: bool,
    pub marker_count: usize,
    pub issues: Vec<MonotonicityIssue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdjacentJumpViolation {
    pub left_index: usize,
    pub right_index: usize,
    pub left_ratio: f64,
    pub right_ratio: f64,
    pub jump_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchEvaluationReport {
    pub all_within_bounds: bool,
    pub segment_count: usize,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub weighted_mean_ratio: f64,
    pub ratio_variance: f64,
    pub out_of_bounds_segments: Vec<usize>,
    pub short_segments: Vec<usize>,
    pub jump_violations: Vec<AdjacentJumpViolation>,
    pub recommended_algorithm: StretchAlgorithmKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMapSnapshot {
    pub clip_id: ClipId,
    pub markers: BTreeMap<WarpMarkerId, WarpMarker>,
    pub checksum: u64,
}

#[derive(Debug, Clone)]
pub struct WarpMarkerMap {
    pub clip_id: ClipId,
    pub sample_rate: SampleRateHz,
    pub ppq: u32,
    pub tempo_bpm: f64,
    pub source_start_frame: SourceFrame,
    pub source_end_frame: SourceFrame,
    pub clip_start_tick: TimelineTick,
    pub clip_end_tick: TimelineTick,
    start_marker_id: WarpMarkerId,
    end_marker_id: WarpMarkerId,
    next_marker_id: u64,
    markers: BTreeMap<WarpMarkerId, WarpMarker>,
}

impl WarpMarkerMap {
    pub fn new(
        clip_id: ClipId,
        sample_rate: SampleRateHz,
        ppq: u32,
        tempo_bpm: f64,
        source_start_frame: SourceFrame,
        source_end_frame: SourceFrame,
        clip_start_tick: TimelineTick,
        clip_end_tick: TimelineTick,
    ) -> Result<Self, WarpSpecError> {
        validate_ppq(ppq)?;
        validate_tempo_bpm(tempo_bpm)?;
        if source_end_frame <= source_start_frame || clip_end_tick <= clip_start_tick {
            return Err(WarpSpecError::InvalidClipSpan {
                source_start: source_start_frame.0,
                source_end: source_end_frame.0,
                tick_start: clip_start_tick.0,
                tick_end: clip_end_tick.0,
            });
        }
        let start_id = WarpMarkerId(1);
        let end_id = WarpMarkerId(2);
        let mut markers = BTreeMap::new();
        markers.insert(
            start_id,
            WarpMarker {
                id: start_id,
                transient_id: None,
                source_frame: source_start_frame,
                target_tick: clip_start_tick,
                locked: true,
                kind: WarpMarkerKind::ClipStartBoundary,
                weight: 1.0,
                label: "片段起点".to_string(),
            },
        );
        markers.insert(
            end_id,
            WarpMarker {
                id: end_id,
                transient_id: None,
                source_frame: source_end_frame,
                target_tick: clip_end_tick,
                locked: true,
                kind: WarpMarkerKind::ClipEndBoundary,
                weight: 1.0,
                label: "片段终点".to_string(),
            },
        );
        Ok(Self {
            clip_id,
            sample_rate,
            ppq,
            tempo_bpm,
            source_start_frame,
            source_end_frame,
            clip_start_tick,
            clip_end_tick,
            start_marker_id: start_id,
            end_marker_id: end_id,
            next_marker_id: 3,
            markers,
        })
    }

    pub fn start_marker_id(&self) -> WarpMarkerId {
        self.start_marker_id
    }

    pub fn end_marker_id(&self) -> WarpMarkerId {
        self.end_marker_id
    }

    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    pub fn get_marker(&self, id: WarpMarkerId) -> Option<&WarpMarker> {
        self.markers.get(&id)
    }

    pub fn markers_map(&self) -> &BTreeMap<WarpMarkerId, WarpMarker> {
        &self.markers
    }

    pub fn sorted_by_source(&self) -> Vec<&WarpMarker> {
        let mut list: Vec<&WarpMarker> = self.markers.values().collect();
        list.sort_by_key(|m| (m.source_frame, m.id));
        list
    }

    pub fn sorted_by_target(&self) -> Vec<&WarpMarker> {
        let mut list: Vec<&WarpMarker> = self.markers.values().collect();
        list.sort_by_key(|m| (m.target_tick, m.id));
        list
    }

    pub fn snapshot(&self) -> WarpMapSnapshot {
        WarpMapSnapshot {
            clip_id: self.clip_id,
            markers: self.markers.clone(),
            checksum: self.compute_checksum(),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &WarpMapSnapshot) {
        self.markers = snapshot.markers.clone();
        let max_id = self.markers.keys().map(|k| k.0).max().unwrap_or(2);
        self.next_marker_id = max_id.saturating_add(1);
    }

    pub fn nominal_tick_for_source(
        &self,
        source_frame: SourceFrame,
    ) -> Result<TimelineTick, WarpSpecError> {
        let offset_frames = source_frame.0.saturating_sub(self.source_start_frame.0);
        let delta_ticks =
            self.sample_rate
                .frames_to_ticks(offset_frames, self.tempo_bpm, self.ppq)?;
        let candidate = (self.clip_start_tick.0 as f64) + delta_ticks;
        if !candidate.is_finite() || candidate < i64::MIN as f64 || candidate > i64::MAX as f64 {
            return Err(WarpSpecError::ArithmeticOverflow {
                context: "名义目标刻度计算溢出".to_string(),
            });
        }
        Ok(TimelineTick(candidate.round() as i64))
    }

    pub fn insert_marker(&mut self, marker: WarpMarker) -> Result<WarpMarkerId, WarpSpecError> {
        if self.markers.contains_key(&marker.id) {
            return Err(WarpSpecError::DuplicateMarkerId {
                marker_id: marker.id.0,
            });
        }
        if marker.source_frame < self.source_start_frame
            || marker.source_frame > self.source_end_frame
        {
            return Err(WarpSpecError::SourceFrameOutOfClipBounds {
                source_frame: marker.source_frame.0,
                start_frame: self.source_start_frame.0,
                end_frame: self.source_end_frame.0,
            });
        }
        if marker.target_tick < self.clip_start_tick || marker.target_tick > self.clip_end_tick {
            return Err(WarpSpecError::TargetTickOutOfClipBounds {
                target_tick: marker.target_tick.0,
                start_tick: self.clip_start_tick.0,
                end_tick: self.clip_end_tick.0,
            });
        }
        for existing in self.markers.values() {
            if existing.source_frame == marker.source_frame {
                return Err(WarpSpecError::DuplicateSourceFrame {
                    source_frame: marker.source_frame.0,
                });
            }
        }
        let sorted = self.sorted_by_source();
        for item in sorted {
            if item.source_frame < marker.source_frame && item.target_tick >= marker.target_tick {
                return Err(WarpSpecError::TargetOrderViolation {
                    left_id: item.id.0,
                    right_id: marker.id.0,
                    left_tick: item.target_tick.0,
                    right_tick: marker.target_tick.0,
                });
            }
            if item.source_frame > marker.source_frame && item.target_tick <= marker.target_tick {
                return Err(WarpSpecError::TargetOrderViolation {
                    left_id: marker.id.0,
                    right_id: item.id.0,
                    left_tick: marker.target_tick.0,
                    right_tick: item.target_tick.0,
                });
            }
        }
        let id = marker.id;
        if id.0 >= self.next_marker_id {
            self.next_marker_id = id.0.saturating_add(1);
        }
        self.markers.insert(id, marker);
        Ok(id)
    }

    pub fn add_auto_marker(
        &mut self,
        transient_id: Option<TransientId>,
        source_frame: SourceFrame,
        target_tick: TimelineTick,
        locked: bool,
        kind: WarpMarkerKind,
        weight: f64,
        label: String,
    ) -> Result<WarpMarkerId, WarpSpecError> {
        let id = WarpMarkerId(self.next_marker_id);
        let marker = WarpMarker::new(
            id,
            transient_id,
            source_frame,
            target_tick,
            locked,
            kind,
            weight,
            label,
        )?;
        self.insert_marker(marker)
    }

    pub fn promote_transients_to_markers(
        &mut self,
        anchors: &[TransientAnchor],
    ) -> Result<Vec<WarpMarkerId>, WarpSpecError> {
        let mut inserted = Vec::new();
        for anchor in anchors {
            if anchor.source_frame <= self.source_start_frame
                || anchor.source_frame >= self.source_end_frame
            {
                continue;
            }
            let duplicate = self
                .markers
                .values()
                .any(|m| m.source_frame == anchor.source_frame);
            if duplicate {
                continue;
            }
            let nominal = self.nominal_tick_for_source(anchor.source_frame)?;
            let clamped_tick = TimelineTick(nominal.0.clamp(
                self.clip_start_tick.0.saturating_add(1),
                self.clip_end_tick.0.saturating_sub(1),
            ));
            let kind = if anchor.locked {
                WarpMarkerKind::LockedGuard
            } else {
                WarpMarkerKind::AutoTransient
            };
            let id = WarpMarkerId(self.next_marker_id);
            let marker = WarpMarker::new(
                id,
                Some(anchor.id),
                anchor.source_frame,
                clamped_tick,
                anchor.locked,
                kind,
                anchor.strength.clamp(0.0, 1.0),
                anchor.kind.label_zh().to_string(),
            )?;
            if self.insert_marker(marker).is_ok() {
                inserted.push(id);
            }
        }
        Ok(inserted)
    }

    pub fn remove_marker(&mut self, id: WarpMarkerId) -> Result<WarpMarker, WarpSpecError> {
        let marker = self
            .markers
            .get(&id)
            .ok_or(WarpSpecError::MarkerNotFound { marker_id: id.0 })?;
        if marker.kind.is_boundary() {
            return Err(WarpSpecError::ProtectedBoundaryMarker { marker_id: id.0 });
        }
        if marker.locked {
            return Err(WarpSpecError::LockedMarkerModification { marker_id: id.0 });
        }
        self.markers
            .remove(&id)
            .ok_or(WarpSpecError::MarkerNotFound { marker_id: id.0 })
    }

    pub fn set_marker_locked(
        &mut self,
        id: WarpMarkerId,
        locked: bool,
    ) -> Result<(), WarpSpecError> {
        let marker = self
            .markers
            .get_mut(&id)
            .ok_or(WarpSpecError::MarkerNotFound { marker_id: id.0 })?;
        if marker.kind.is_boundary() && !locked {
            return Err(WarpSpecError::ProtectedBoundaryMarker { marker_id: id.0 });
        }
        marker.locked = locked;
        Ok(())
    }

    pub fn move_marker_target(
        &mut self,
        id: WarpMarkerId,
        proposed_tick: TimelineTick,
        policy: &StretchConstraintPolicy,
    ) -> Result<TimelineTick, WarpSpecError> {
        policy.validate()?;
        let (source_frame, locked, kind) = {
            let marker = self
                .markers
                .get(&id)
                .ok_or(WarpSpecError::MarkerNotFound { marker_id: id.0 })?;
            (marker.source_frame, marker.locked, marker.kind)
        };
        if kind.is_boundary() {
            return Err(WarpSpecError::ProtectedBoundaryMarker { marker_id: id.0 });
        }
        if locked {
            return Err(WarpSpecError::LockedMarkerModification { marker_id: id.0 });
        }

        let (prev_opt, next_opt) = self.neighbor_bounds(id)?;
        let min_gap = policy.min_segment_target_ticks;
        let lower_bound = prev_opt.0.0.saturating_add(min_gap);
        let upper_bound = next_opt.0.0.saturating_sub(min_gap);

        let mut target = proposed_tick.0;
        if target < lower_bound {
            if prev_opt.1 {
                return Err(WarpSpecError::LockedBoundaryViolation {
                    marker_id: id.0,
                    proposed_tick: target,
                    limit_tick: lower_bound,
                });
            }
            match policy.constraint_mode {
                StretchConstraintMode::RejectOutOfBounds => {
                    return Err(WarpSpecError::TargetOrderViolation {
                        left_id: prev_opt.2.0,
                        right_id: id.0,
                        left_tick: prev_opt.0.0,
                        right_tick: target,
                    });
                }
                StretchConstraintMode::ClampToNearestLimit
                | StretchConstraintMode::DistributeToNeighbors => {
                    target = lower_bound;
                }
            }
        }
        if target > upper_bound {
            if next_opt.1 {
                return Err(WarpSpecError::LockedBoundaryViolation {
                    marker_id: id.0,
                    proposed_tick: target,
                    limit_tick: upper_bound,
                });
            }
            match policy.constraint_mode {
                StretchConstraintMode::RejectOutOfBounds => {
                    return Err(WarpSpecError::TargetOrderViolation {
                        left_id: id.0,
                        right_id: next_opt.2.0,
                        left_tick: target,
                        right_tick: next_opt.0.0,
                    });
                }
                StretchConstraintMode::ClampToNearestLimit
                | StretchConstraintMode::DistributeToNeighbors => {
                    target = upper_bound;
                }
            }
        }

        let left_source = prev_opt.3;
        let right_source = next_opt.3;
        let left_nominal = self.sample_rate.frames_to_ticks(
            source_frame.0.saturating_sub(left_source.0),
            self.tempo_bpm,
            self.ppq,
        )?;
        let right_nominal = self.sample_rate.frames_to_ticks(
            right_source.0.saturating_sub(source_frame.0),
            self.tempo_bpm,
            self.ppq,
        )?;

        let left_min_tick = prev_opt
            .0
            .0
            .saturating_add((left_nominal * policy.min_ratio).ceil() as i64)
            .max(lower_bound);
        let left_max_tick = prev_opt
            .0
            .0
            .saturating_add((left_nominal * policy.max_ratio).floor() as i64)
            .min(upper_bound);
        let right_min_tick = next_opt
            .0
            .0
            .saturating_sub((right_nominal * policy.max_ratio).floor() as i64)
            .max(lower_bound);
        let right_max_tick = next_opt
            .0
            .0
            .saturating_sub((right_nominal * policy.min_ratio).ceil() as i64)
            .min(upper_bound);

        let feasible_min = left_min_tick.max(right_min_tick);
        let feasible_max = left_max_tick.min(right_max_tick);

        if feasible_min > feasible_max {
            let ratio_left = ((target - prev_opt.0.0) as f64) / left_nominal.max(RATIO_EPSILON);
            return Err(WarpSpecError::StretchRatioOutOfBounds {
                segment_index: 0,
                ratio: ratio_left,
                min_ratio: policy.min_ratio,
                max_ratio: policy.max_ratio,
            });
        }

        if target < feasible_min || target > feasible_max {
            match policy.constraint_mode {
                StretchConstraintMode::RejectOutOfBounds => {
                    let ratio_left =
                        ((target - prev_opt.0.0) as f64) / left_nominal.max(RATIO_EPSILON);
                    return Err(WarpSpecError::StretchRatioOutOfBounds {
                        segment_index: 0,
                        ratio: ratio_left,
                        min_ratio: policy.min_ratio,
                        max_ratio: policy.max_ratio,
                    });
                }
                StretchConstraintMode::ClampToNearestLimit
                | StretchConstraintMode::DistributeToNeighbors => {
                    target = target.clamp(feasible_min, feasible_max);
                }
            }
        }

        if let Some(marker) = self.markers.get_mut(&id) {
            marker.target_tick = TimelineTick(target);
        }
        Ok(TimelineTick(target))
    }

    pub fn prune_redundant_markers(&mut self, max_deviation_ticks: i64) -> usize {
        let mut to_remove = Vec::new();
        let sorted = self.sorted_by_source();
        if sorted.len() <= 2 {
            return 0;
        }
        for idx in 1..(sorted.len() - 1) {
            let prev = sorted[idx - 1];
            let curr = sorted[idx];
            let next = sorted[idx + 1];
            if curr.locked || curr.kind.is_boundary() {
                continue;
            }
            let src_span = next.source_frame.0.saturating_sub(prev.source_frame.0);
            if src_span == 0 {
                continue;
            }
            let alpha = (curr.source_frame.0.saturating_sub(prev.source_frame.0) as f64)
                / (src_span as f64);
            let expected_tick = (prev.target_tick.0 as f64)
                + alpha * ((next.target_tick.0 - prev.target_tick.0) as f64);
            let diff = (curr.target_tick.0 as f64 - expected_tick).abs();
            if diff <= max_deviation_ticks as f64 {
                to_remove.push(curr.id);
            }
        }
        let count = to_remove.len();
        for id in to_remove {
            self.markers.remove(&id);
        }
        count
    }

    pub fn validate_monotonicity(
        &self,
        locked_baseline: Option<&WarpMapSnapshot>,
    ) -> MonotonicityReport {
        let mut issues = Vec::new();
        if !self.markers.contains_key(&self.start_marker_id) {
            issues.push(MonotonicityIssue {
                kind: MonotonicityIssueKind::ClipStartBoundaryMissing,
                left_marker_id: None,
                right_marker_id: None,
                message_zh: "缺少片段起点边界锚点".to_string(),
            });
        }
        if !self.markers.contains_key(&self.end_marker_id) {
            issues.push(MonotonicityIssue {
                kind: MonotonicityIssueKind::ClipEndBoundaryMissing,
                left_marker_id: None,
                right_marker_id: None,
                message_zh: "缺少片段终点边界锚点".to_string(),
            });
        }

        let sorted = self.sorted_by_source();
        for marker in &sorted {
            if marker.source_frame < self.source_start_frame
                || marker.source_frame > self.source_end_frame
            {
                issues.push(MonotonicityIssue {
                    kind: MonotonicityIssueKind::SourceOutOfClipBounds,
                    left_marker_id: Some(marker.id),
                    right_marker_id: None,
                    message_zh: format!(
                        "标记 {} 的源采样 {} 超出片段范围",
                        marker.id.0, marker.source_frame.0
                    ),
                });
            }
            if marker.target_tick < self.clip_start_tick || marker.target_tick > self.clip_end_tick
            {
                issues.push(MonotonicityIssue {
                    kind: MonotonicityIssueKind::TargetOutOfClipBounds,
                    left_marker_id: Some(marker.id),
                    right_marker_id: None,
                    message_zh: format!(
                        "标记 {} 的目标刻度 {} 超出片段范围",
                        marker.id.0, marker.target_tick.0
                    ),
                });
            }
        }

        for pair in sorted.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.source_frame == right.source_frame {
                issues.push(MonotonicityIssue {
                    kind: MonotonicityIssueKind::DuplicateSourceFrame,
                    left_marker_id: Some(left.id),
                    right_marker_id: Some(right.id),
                    message_zh: format!(
                        "标记 {} 与 {} 存在重复源采样位置 {}",
                        left.id.0, right.id.0, left.source_frame.0
                    ),
                });
            } else if left.source_frame > right.source_frame {
                issues.push(MonotonicityIssue {
                    kind: MonotonicityIssueKind::SourceOrderInversion,
                    left_marker_id: Some(left.id),
                    right_marker_id: Some(right.id),
                    message_zh: format!("标记 {} 与 {} 的源采样顺序反转", left.id.0, right.id.0),
                });
            }
            if left.target_tick == right.target_tick {
                issues.push(MonotonicityIssue {
                    kind: MonotonicityIssueKind::CollapsedTargetSegment,
                    left_marker_id: Some(left.id),
                    right_marker_id: Some(right.id),
                    message_zh: format!(
                        "标记 {} 与 {} 的目标刻度重合导致分段塌缩",
                        left.id.0, right.id.0
                    ),
                });
            } else if left.target_tick > right.target_tick {
                issues.push(MonotonicityIssue {
                    kind: MonotonicityIssueKind::TargetOrderInversion,
                    left_marker_id: Some(left.id),
                    right_marker_id: Some(right.id),
                    message_zh: format!(
                        "标记 {} 与 {} 的目标时间线顺序反转",
                        left.id.0, right.id.0
                    ),
                });
            }
        }

        if let Some(baseline) = locked_baseline {
            for (id, base_marker) in &baseline.markers {
                if !base_marker.locked {
                    continue;
                }
                match self.markers.get(id) {
                    Some(curr)
                        if curr.source_frame == base_marker.source_frame
                            && curr.target_tick == base_marker.target_tick => {}
                    _ => issues.push(MonotonicityIssue {
                        kind: MonotonicityIssueKind::LockedAnchorMoved,
                        left_marker_id: Some(*id),
                        right_marker_id: None,
                        message_zh: format!("已锁定锚点 {} 的位置发生变更或被删除", id.0),
                    }),
                }
            }
        }

        MonotonicityReport {
            is_valid: issues.is_empty(),
            marker_count: self.markers.len(),
            issues,
        }
    }

    pub fn build_segments(
        &self,
        policy: &StretchConstraintPolicy,
    ) -> Result<Vec<WarpSegment>, WarpSpecError> {
        policy.validate()?;
        let mono = self.validate_monotonicity(None);
        if !mono.is_valid {
            if let Some(first) = mono.issues.first() {
                return Err(match first.kind {
                    MonotonicityIssueKind::DuplicateSourceFrame => {
                        WarpSpecError::DuplicateSourceFrame {
                            source_frame: first
                                .left_marker_id
                                .and_then(|id| self.markers.get(&id))
                                .map(|m| m.source_frame.0)
                                .unwrap_or(0),
                        }
                    }
                    MonotonicityIssueKind::SourceOrderInversion => {
                        WarpSpecError::SourceOrderViolation {
                            left_id: first.left_marker_id.map(|id| id.0).unwrap_or(0),
                            right_id: first.right_marker_id.map(|id| id.0).unwrap_or(0),
                            left_frame: 0,
                            right_frame: 0,
                        }
                    }
                    MonotonicityIssueKind::CollapsedTargetSegment
                    | MonotonicityIssueKind::TargetOrderInversion => {
                        WarpSpecError::TargetOrderViolation {
                            left_id: first.left_marker_id.map(|id| id.0).unwrap_or(0),
                            right_id: first.right_marker_id.map(|id| id.0).unwrap_or(0),
                            left_tick: first
                                .left_marker_id
                                .and_then(|id| self.markers.get(&id))
                                .map(|m| m.target_tick.0)
                                .unwrap_or(0),
                            right_tick: first
                                .right_marker_id
                                .and_then(|id| self.markers.get(&id))
                                .map(|m| m.target_tick.0)
                                .unwrap_or(0),
                        }
                    }
                    MonotonicityIssueKind::ClipStartBoundaryMissing => {
                        WarpSpecError::ProtectedBoundaryMarker {
                            marker_id: self.start_marker_id.0,
                        }
                    }
                    MonotonicityIssueKind::ClipEndBoundaryMissing => {
                        WarpSpecError::ProtectedBoundaryMarker {
                            marker_id: self.end_marker_id.0,
                        }
                    }
                    MonotonicityIssueKind::SourceOutOfClipBounds => {
                        WarpSpecError::SourceFrameOutOfClipBounds {
                            source_frame: first
                                .left_marker_id
                                .and_then(|id| self.markers.get(&id))
                                .map(|m| m.source_frame.0)
                                .unwrap_or(0),
                            start_frame: self.source_start_frame.0,
                            end_frame: self.source_end_frame.0,
                        }
                    }
                    MonotonicityIssueKind::TargetOutOfClipBounds => {
                        WarpSpecError::TargetTickOutOfClipBounds {
                            target_tick: first
                                .left_marker_id
                                .and_then(|id| self.markers.get(&id))
                                .map(|m| m.target_tick.0)
                                .unwrap_or(0),
                            start_tick: self.clip_start_tick.0,
                            end_tick: self.clip_end_tick.0,
                        }
                    }
                    MonotonicityIssueKind::LockedAnchorMoved => {
                        WarpSpecError::LockedMarkerModification {
                            marker_id: first.left_marker_id.map(|id| id.0).unwrap_or(0),
                        }
                    }
                });
            }
        }

        let sorted = self.sorted_by_source();
        if sorted.len() < 2 {
            return Err(WarpSpecError::NoWarpSegmentsAvailable);
        }

        let mut segments = Vec::with_capacity(sorted.len() - 1);
        for (idx, pair) in sorted.windows(2).enumerate() {
            let left = pair[0];
            let right = pair[1];
            let source_dur = right.source_frame.0.saturating_sub(left.source_frame.0);
            let target_dur = right.target_tick.0.saturating_sub(left.target_tick.0);
            let nominal_ticks =
                self.sample_rate
                    .frames_to_ticks(source_dur, self.tempo_bpm, self.ppq)?;
            let ratio = if nominal_ticks > RATIO_EPSILON {
                (target_dur as f64) / nominal_ticks
            } else {
                1.0
            };
            let speed_factor = if ratio > RATIO_EPSILON {
                1.0 / ratio
            } else {
                1.0
            };
            let within_bounds = ratio + RATIO_EPSILON >= policy.min_ratio
                && ratio - RATIO_EPSILON <= policy.max_ratio
                && source_dur >= policy.min_segment_source_frames
                && target_dur >= policy.min_segment_target_ticks;
            segments.push(WarpSegment {
                id: WarpSegmentId((idx + 1) as u64),
                index: idx,
                left_marker_id: left.id,
                right_marker_id: right.id,
                source_start_frame: left.source_frame,
                source_end_frame: right.source_frame,
                target_start_tick: left.target_tick,
                target_end_tick: right.target_tick,
                source_duration_frames: source_dur,
                target_duration_ticks: target_dur,
                nominal_ticks,
                stretch_ratio: ratio,
                speed_factor,
                locked_span: left.locked && right.locked,
                within_bounds,
            });
        }
        Ok(segments)
    }

    pub fn evaluate_stretch(
        &self,
        policy: &StretchConstraintPolicy,
    ) -> Result<StretchEvaluationReport, WarpSpecError> {
        let segments = self.build_segments(policy)?;
        let mut min_ratio = f64::INFINITY;
        let mut max_ratio = 0.0_f64;
        let mut weighted_sum = 0.0_f64;
        let mut total_weight = 0.0_f64;
        let mut out_of_bounds = Vec::new();
        let mut short_segments = Vec::new();
        let mut jump_violations = Vec::new();

        for seg in &segments {
            if seg.stretch_ratio < min_ratio {
                min_ratio = seg.stretch_ratio;
            }
            if seg.stretch_ratio > max_ratio {
                max_ratio = seg.stretch_ratio;
            }
            let w = seg.source_duration_frames as f64;
            weighted_sum += seg.stretch_ratio * w;
            total_weight += w;

            if seg.stretch_ratio + RATIO_EPSILON < policy.min_ratio
                || seg.stretch_ratio - RATIO_EPSILON > policy.max_ratio
            {
                out_of_bounds.push(seg.index);
            }
            if seg.source_duration_frames < policy.min_segment_source_frames
                || seg.target_duration_ticks < policy.min_segment_target_ticks
            {
                short_segments.push(seg.index);
            }
        }

        let weighted_mean_ratio = if total_weight > RATIO_EPSILON {
            weighted_sum / total_weight
        } else {
            1.0
        };

        let mut variance_sum = 0.0_f64;
        for seg in &segments {
            let w = seg.source_duration_frames as f64;
            let diff = seg.stretch_ratio - weighted_mean_ratio;
            variance_sum += diff * diff * w;
        }
        let ratio_variance = if total_weight > RATIO_EPSILON {
            variance_sum / total_weight
        } else {
            0.0
        };

        for pair in segments.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            let hi = left.stretch_ratio.max(right.stretch_ratio);
            let lo = left
                .stretch_ratio
                .min(right.stretch_ratio)
                .max(RATIO_EPSILON);
            let jump = hi / lo;
            if jump - RATIO_EPSILON > policy.max_adjacent_ratio_jump {
                jump_violations.push(AdjacentJumpViolation {
                    left_index: left.index,
                    right_index: right.index,
                    left_ratio: left.stretch_ratio,
                    right_ratio: right.stretch_ratio,
                    jump_factor: jump,
                });
            }
        }

        let recommended_algorithm = if max_ratio > 2.5 || min_ratio < 0.4 {
            StretchAlgorithmKind::TextureAmbient
        } else if ratio_variance > 0.08 {
            StretchAlgorithmKind::ComplexProFormant
        } else {
            policy.algorithm
        };

        let all_within_bounds =
            out_of_bounds.is_empty() && short_segments.is_empty() && jump_violations.is_empty();
        Ok(StretchEvaluationReport {
            all_within_bounds,
            segment_count: segments.len(),
            min_ratio,
            max_ratio,
            weighted_mean_ratio,
            ratio_variance,
            out_of_bounds_segments: out_of_bounds,
            short_segments,
            jump_violations,
            recommended_algorithm,
        })
    }

    pub fn build_time_mapper(
        &self,
        policy: &StretchConstraintPolicy,
    ) -> Result<WarpTimeMapper, WarpSpecError> {
        let segments = self.build_segments(policy)?;
        Ok(WarpTimeMapper { segments })
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.clip_id.0);
        hash = fnv1a_u64(hash, self.sample_rate.0 as u64);
        hash = fnv1a_u64(hash, self.ppq as u64);
        hash = fnv1a_u64(hash, self.tempo_bpm.to_bits());
        hash = fnv1a_u64(hash, self.source_start_frame.0);
        hash = fnv1a_u64(hash, self.source_end_frame.0);
        hash = fnv1a_u64(hash, self.clip_start_tick.0 as u64);
        hash = fnv1a_u64(hash, self.clip_end_tick.0 as u64);
        for (id, marker) in &self.markers {
            hash = fnv1a_u64(hash, id.0);
            hash = fnv1a_u64(hash, marker.source_frame.0);
            hash = fnv1a_u64(hash, marker.target_tick.0 as u64);
            hash = fnv1a_u64(hash, if marker.locked { 1 } else { 0 });
            hash = fnv1a_u64(hash, marker.kind as u64);
            hash = fnv1a_u64(hash, marker.weight.to_bits());
        }
        hash
    }

    fn neighbor_bounds(
        &self,
        id: WarpMarkerId,
    ) -> Result<
        (
            (TimelineTick, bool, WarpMarkerId, SourceFrame),
            (TimelineTick, bool, WarpMarkerId, SourceFrame),
        ),
        WarpSpecError,
    > {
        let sorted = self.sorted_by_source();
        let pos = sorted
            .iter()
            .position(|m| m.id == id)
            .ok_or(WarpSpecError::MarkerNotFound { marker_id: id.0 })?;
        if pos == 0 || pos + 1 >= sorted.len() {
            return Err(WarpSpecError::ProtectedBoundaryMarker { marker_id: id.0 });
        }
        let prev = sorted[pos - 1];
        let next = sorted[pos + 1];
        Ok((
            (prev.target_tick, prev.locked, prev.id, prev.source_frame),
            (next.target_tick, next.locked, next.id, next.source_frame),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeGridDivision {
    WholeNote,
    HalfNote,
    QuarterNote,
    EighthNote,
    SixteenthNote,
    ThirtySecondNote,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGridDivision {
    pub fn step_ticks(self, ppq: u32) -> Result<i64, WarpSpecError> {
        validate_ppq(ppq)?;
        let ticks = match self {
            Self::WholeNote => (ppq as f64) * 4.0,
            Self::HalfNote => (ppq as f64) * 2.0,
            Self::QuarterNote => ppq as f64,
            Self::EighthNote => (ppq as f64) / 2.0,
            Self::SixteenthNote => (ppq as f64) / 4.0,
            Self::ThirtySecondNote => (ppq as f64) / 8.0,
            Self::QuarterTriplet => (ppq as f64) * (2.0 / 3.0),
            Self::EighthTriplet => (ppq as f64) / 3.0,
            Self::SixteenthTriplet => (ppq as f64) / 6.0,
        };
        let rounded = ticks.round() as i64;
        if rounded < 1 {
            return Err(WarpSpecError::InvalidQuantizePolicy {
                reason: "当前 PPQ 过小，无法表示所选量化网格分度".to_string(),
            });
        }
        Ok(rounded)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WholeNote => "全音符",
            Self::HalfNote => "二分音符",
            Self::QuarterNote => "四分音符",
            Self::EighthNote => "八分音符",
            Self::SixteenthNote => "十六分音符",
            Self::ThirtySecondNote => "三十二分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeStrengthPolicy {
    pub division: QuantizeGridDivision,
    pub strength: f64,
    pub swing_percent: f64,
    pub magnet_window_ratio: f64,
    pub min_transient_strength: f64,
    pub preserve_locked: bool,
    pub respect_boundaries: bool,
    pub max_shift_ticks: Option<i64>,
    pub stretch_policy: StretchConstraintPolicy,
}

impl Default for QuantizeStrengthPolicy {
    fn default() -> Self {
        Self {
            division: QuantizeGridDivision::SixteenthNote,
            strength: 0.85,
            swing_percent: 50.0,
            magnet_window_ratio: 0.5,
            min_transient_strength: 0.1,
            preserve_locked: true,
            respect_boundaries: true,
            max_shift_ticks: None,
            stretch_policy: StretchConstraintPolicy::default(),
        }
    }
}

impl QuantizeStrengthPolicy {
    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if !self.strength.is_finite() || !(0.0..=1.0).contains(&self.strength) {
            return Err(WarpSpecError::InvalidQuantizePolicy {
                reason: "量化强度必须位于 [0.0, 1.0] 区间内".to_string(),
            });
        }
        if !self.swing_percent.is_finite() || !(50.0..=75.0).contains(&self.swing_percent) {
            return Err(WarpSpecError::InvalidQuantizePolicy {
                reason: "摇摆比例必须位于 [50.0, 75.0] 区间内".to_string(),
            });
        }
        if !self.magnet_window_ratio.is_finite() || !(0.0..=0.5).contains(&self.magnet_window_ratio)
        {
            return Err(WarpSpecError::InvalidQuantizePolicy {
                reason: "吸附窗口比例必须位于 [0.0, 0.5] 区间内".to_string(),
            });
        }
        if !self.min_transient_strength.is_finite()
            || !(0.0..=1.0).contains(&self.min_transient_strength)
        {
            return Err(WarpSpecError::InvalidQuantizePolicy {
                reason: "量化最小瞬态权重阈值必须位于 [0.0, 1.0] 区间内".to_string(),
            });
        }
        if let Some(max_shift) = self.max_shift_ticks {
            if max_shift < 0 {
                return Err(WarpSpecError::InvalidQuantizePolicy {
                    reason: "最大量化偏移刻度不得为负数".to_string(),
                });
            }
        }
        self.stretch_policy.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeDecisionKind {
    Moved,
    ClampedByBoundary,
    ClampedByStretchLimit,
    ClampedByMaxShift,
    SkippedLocked,
    SkippedBoundaryAnchor,
    SkippedOutsideMagnetWindow,
    SkippedWeakTransient,
    AlreadyOnGrid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeCandidate {
    pub marker_id: WarpMarkerId,
    pub original_tick: TimelineTick,
    pub nearest_grid_tick: TimelineTick,
    pub proposed_tick: TimelineTick,
    pub final_tick: TimelineTick,
    pub applied_delta_ticks: i64,
    pub decision: QuantizeDecisionKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizePlan {
    pub grid_step_ticks: i64,
    pub time_signature: TimeSignature,
    pub candidates: Vec<QuantizeCandidate>,
    pub moved_count: usize,
    pub clamped_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeReport {
    pub moved_count: usize,
    pub clamped_count: usize,
    pub skipped_count: usize,
    pub average_abs_shift_ticks: f64,
    pub max_abs_shift_ticks: i64,
    pub pre_checksum: u64,
    pub post_checksum: u64,
    pub monotonicity: MonotonicityReport,
    pub stretch: StretchEvaluationReport,
}

pub fn nearest_swing_grid_tick(
    tick: TimelineTick,
    grid_origin: TimelineTick,
    step_ticks: i64,
    swing_percent: f64,
) -> TimelineTick {
    let rel = tick.0.saturating_sub(grid_origin.0);
    let pair_span = step_ticks.saturating_mul(2).max(2);
    let pair_index = rel.div_euclid(pair_span);
    let swing_offset = ((pair_span as f64) * (swing_percent / 100.0)).round() as i64;
    let first_point = grid_origin
        .0
        .saturating_add(pair_index.saturating_mul(pair_span));
    let second_point = first_point.saturating_add(swing_offset);
    let next_first = first_point.saturating_add(pair_span);

    let d0 = (tick.0.saturating_sub(first_point)).abs();
    let d1 = (tick.0.saturating_sub(second_point)).abs();
    let d2 = (tick.0.saturating_sub(next_first)).abs();
    if d0 <= d1 && d0 <= d2 {
        TimelineTick(first_point)
    } else if d1 <= d2 {
        TimelineTick(second_point)
    } else {
        TimelineTick(next_first)
    }
}

pub fn build_quantize_plan(
    map: &WarpMarkerMap,
    policy: &QuantizeStrengthPolicy,
    time_signature: TimeSignature,
) -> Result<QuantizePlan, WarpSpecError> {
    policy.validate()?;
    let _ = time_signature.ticks_per_bar(map.ppq)?;
    let step_ticks = policy.division.step_ticks(map.ppq)?;
    let magnet_window = ((step_ticks as f64) * policy.magnet_window_ratio).round() as i64;
    let min_gap = policy.stretch_policy.min_segment_target_ticks;

    let sorted = map.sorted_by_source();
    let mut candidates = Vec::with_capacity(sorted.len());
    let mut working_ticks: BTreeMap<WarpMarkerId, i64> =
        sorted.iter().map(|m| (m.id, m.target_tick.0)).collect();
    let mut moved_count = 0usize;
    let mut clamped_count = 0usize;
    let mut skipped_count = 0usize;

    for idx in 0..sorted.len() {
        let marker = sorted[idx];
        let orig = marker.target_tick;
        let nearest =
            nearest_swing_grid_tick(orig, map.clip_start_tick, step_ticks, policy.swing_percent);

        if marker.kind.is_boundary() {
            skipped_count += 1;
            candidates.push(QuantizeCandidate {
                marker_id: marker.id,
                original_tick: orig,
                nearest_grid_tick: nearest,
                proposed_tick: orig,
                final_tick: orig,
                applied_delta_ticks: 0,
                decision: QuantizeDecisionKind::SkippedBoundaryAnchor,
            });
            continue;
        }
        if marker.locked && policy.preserve_locked {
            skipped_count += 1;
            candidates.push(QuantizeCandidate {
                marker_id: marker.id,
                original_tick: orig,
                nearest_grid_tick: nearest,
                proposed_tick: orig,
                final_tick: orig,
                applied_delta_ticks: 0,
                decision: QuantizeDecisionKind::SkippedLocked,
            });
            continue;
        }
        if marker.weight < policy.min_transient_strength {
            skipped_count += 1;
            candidates.push(QuantizeCandidate {
                marker_id: marker.id,
                original_tick: orig,
                nearest_grid_tick: nearest,
                proposed_tick: orig,
                final_tick: orig,
                applied_delta_ticks: 0,
                decision: QuantizeDecisionKind::SkippedWeakTransient,
            });
            continue;
        }

        let raw_delta = nearest.0.saturating_sub(orig.0);
        if raw_delta == 0 {
            skipped_count += 1;
            candidates.push(QuantizeCandidate {
                marker_id: marker.id,
                original_tick: orig,
                nearest_grid_tick: nearest,
                proposed_tick: orig,
                final_tick: orig,
                applied_delta_ticks: 0,
                decision: QuantizeDecisionKind::AlreadyOnGrid,
            });
            continue;
        }
        if raw_delta.abs() > magnet_window {
            skipped_count += 1;
            candidates.push(QuantizeCandidate {
                marker_id: marker.id,
                original_tick: orig,
                nearest_grid_tick: nearest,
                proposed_tick: orig,
                final_tick: orig,
                applied_delta_ticks: 0,
                decision: QuantizeDecisionKind::SkippedOutsideMagnetWindow,
            });
            continue;
        }

        let mut delta = ((raw_delta as f64) * policy.strength).round() as i64;
        let mut decision = QuantizeDecisionKind::Moved;
        if let Some(max_shift) = policy.max_shift_ticks {
            if delta.abs() > max_shift {
                delta = delta.signum().saturating_mul(max_shift);
                decision = QuantizeDecisionKind::ClampedByMaxShift;
            }
        }

        let proposed = TimelineTick(orig.0.saturating_add(delta));
        let prev = sorted[idx - 1];
        let next = sorted[idx + 1];
        let prev_tick = *working_ticks.get(&prev.id).unwrap_or(&prev.target_tick.0);
        let next_tick = *working_ticks.get(&next.id).unwrap_or(&next.target_tick.0);

        let mut min_allowed = prev_tick.saturating_add(min_gap);
        let mut max_allowed = next_tick.saturating_sub(min_gap);
        if policy.respect_boundaries {
            min_allowed = min_allowed.max(map.clip_start_tick.0.saturating_add(min_gap));
            max_allowed = max_allowed.min(map.clip_end_tick.0.saturating_sub(min_gap));
        }

        let mut final_val = proposed.0;
        if final_val < min_allowed || final_val > max_allowed {
            final_val = final_val.clamp(min_allowed, max_allowed);
            decision = QuantizeDecisionKind::ClampedByBoundary;
        }

        let left_nominal = map.sample_rate.frames_to_ticks(
            marker.source_frame.0.saturating_sub(prev.source_frame.0),
            map.tempo_bpm,
            map.ppq,
        )?;
        let right_nominal = map.sample_rate.frames_to_ticks(
            next.source_frame.0.saturating_sub(marker.source_frame.0),
            map.tempo_bpm,
            map.ppq,
        )?;

        let left_min = prev_tick
            .saturating_add((left_nominal * policy.stretch_policy.min_ratio).ceil() as i64);
        let left_max = prev_tick
            .saturating_add((left_nominal * policy.stretch_policy.max_ratio).floor() as i64);
        let right_min = next_tick
            .saturating_sub((right_nominal * policy.stretch_policy.max_ratio).floor() as i64);
        let right_max = next_tick
            .saturating_sub((right_nominal * policy.stretch_policy.min_ratio).ceil() as i64);

        let stretch_lo = left_min.max(right_min).max(min_allowed);
        let stretch_hi = left_max.min(right_max).min(max_allowed);

        if stretch_lo <= stretch_hi && (final_val < stretch_lo || final_val > stretch_hi) {
            final_val = final_val.clamp(stretch_lo, stretch_hi);
            decision = QuantizeDecisionKind::ClampedByStretchLimit;
        }

        working_ticks.insert(marker.id, final_val);
        let applied_delta = final_val.saturating_sub(orig.0);
        if applied_delta == 0 {
            skipped_count += 1;
        } else if decision == QuantizeDecisionKind::Moved {
            moved_count += 1;
        } else {
            clamped_count += 1;
        }

        candidates.push(QuantizeCandidate {
            marker_id: marker.id,
            original_tick: orig,
            nearest_grid_tick: nearest,
            proposed_tick: proposed,
            final_tick: TimelineTick(final_val),
            applied_delta_ticks: applied_delta,
            decision,
        });
    }

    Ok(QuantizePlan {
        grid_step_ticks: step_ticks,
        time_signature,
        candidates,
        moved_count,
        clamped_count,
        skipped_count,
    })
}

pub fn apply_quantize_plan(
    map: &mut WarpMarkerMap,
    plan: &QuantizePlan,
    stretch_policy: &StretchConstraintPolicy,
) -> Result<QuantizeReport, WarpSpecError> {
    stretch_policy.validate()?;
    let baseline = map.snapshot();
    let pre_checksum = baseline.checksum;
    let mut sum_abs_shift = 0i64;
    let mut max_abs_shift = 0i64;
    let mut moved_count = 0usize;
    let mut clamped_count = 0usize;
    let mut skipped_count = 0usize;

    for candidate in &plan.candidates {
        if !map.markers.contains_key(&candidate.marker_id) {
            map.restore_snapshot(&baseline);
            return Err(WarpSpecError::QuantizePlanMismatch {
                marker_id: candidate.marker_id.0,
            });
        }
        if candidate.applied_delta_ticks == 0 {
            skipped_count += 1;
            continue;
        }
        if let Some(marker) = map.markers.get_mut(&candidate.marker_id) {
            if marker.kind.is_boundary() {
                map.restore_snapshot(&baseline);
                return Err(WarpSpecError::ProtectedBoundaryMarker {
                    marker_id: candidate.marker_id.0,
                });
            }
            if marker.locked {
                map.restore_snapshot(&baseline);
                return Err(WarpSpecError::LockedMarkerModification {
                    marker_id: candidate.marker_id.0,
                });
            }
            marker.target_tick = candidate.final_tick;
        }
        let abs_shift = candidate.applied_delta_ticks.abs();
        sum_abs_shift = sum_abs_shift.saturating_add(abs_shift);
        if abs_shift > max_abs_shift {
            max_abs_shift = abs_shift;
        }
        if candidate.decision == QuantizeDecisionKind::Moved {
            moved_count += 1;
        } else {
            clamped_count += 1;
        }
    }

    let monotonicity = map.validate_monotonicity(Some(&baseline));
    if !monotonicity.is_valid {
        map.restore_snapshot(&baseline);
        let first_issue = monotonicity.issues.first();
        return Err(WarpSpecError::TargetOrderViolation {
            left_id: first_issue
                .and_then(|i| i.left_marker_id)
                .map(|m| m.0)
                .unwrap_or(0),
            right_id: first_issue
                .and_then(|i| i.right_marker_id)
                .map(|m| m.0)
                .unwrap_or(0),
            left_tick: 0,
            right_tick: 0,
        });
    }

    let stretch = match map.evaluate_stretch(stretch_policy) {
        Ok(report) => report,
        Err(err) => {
            map.restore_snapshot(&baseline);
            return Err(err);
        }
    };

    if stretch_policy.constraint_mode == StretchConstraintMode::RejectOutOfBounds
        && !stretch.all_within_bounds
    {
        let seg_idx = stretch.out_of_bounds_segments.first().copied().unwrap_or(0);
        map.restore_snapshot(&baseline);
        return Err(WarpSpecError::StretchRatioOutOfBounds {
            segment_index: seg_idx,
            ratio: stretch.max_ratio,
            min_ratio: stretch_policy.min_ratio,
            max_ratio: stretch_policy.max_ratio,
        });
    }

    let active_moves = moved_count + clamped_count;
    let avg_shift = if active_moves > 0 {
        (sum_abs_shift as f64) / (active_moves as f64)
    } else {
        0.0
    };
    let post_checksum = map.compute_checksum();

    Ok(QuantizeReport {
        moved_count,
        clamped_count,
        skipped_count,
        average_abs_shift_ticks: avg_shift,
        max_abs_shift_ticks: max_abs_shift,
        pre_checksum,
        post_checksum,
        monotonicity,
        stretch,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpTimeMapper {
    segments: Vec<WarpSegment>,
}

impl WarpTimeMapper {
    pub fn segments(&self) -> &[WarpSegment] {
        &self.segments
    }

    pub fn map_source_to_tick(&self, source_frame: SourceFrame) -> Result<f64, WarpSpecError> {
        let first = self
            .segments
            .first()
            .ok_or(WarpSpecError::NoWarpSegmentsAvailable)?;
        let last = self
            .segments
            .last()
            .ok_or(WarpSpecError::NoWarpSegmentsAvailable)?;
        if source_frame <= first.source_start_frame {
            return Ok(first.target_start_tick.0 as f64);
        }
        if source_frame >= last.source_end_frame {
            return Ok(last.target_end_tick.0 as f64);
        }
        let idx = self
            .segments
            .binary_search_by(|seg| {
                if source_frame < seg.source_start_frame {
                    std::cmp::Ordering::Greater
                } else if source_frame > seg.source_end_frame {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .unwrap_or(0);
        let seg = &self.segments[idx];
        let frac = if seg.source_duration_frames > 0 {
            (source_frame.0.saturating_sub(seg.source_start_frame.0) as f64)
                / (seg.source_duration_frames as f64)
        } else {
            0.0
        };
        Ok((seg.target_start_tick.0 as f64) + frac * (seg.target_duration_ticks as f64))
    }

    pub fn map_tick_to_source(&self, tick: TimelineTick) -> Result<f64, WarpSpecError> {
        let first = self
            .segments
            .first()
            .ok_or(WarpSpecError::NoWarpSegmentsAvailable)?;
        let last = self
            .segments
            .last()
            .ok_or(WarpSpecError::NoWarpSegmentsAvailable)?;
        if tick <= first.target_start_tick {
            return Ok(first.source_start_frame.0 as f64);
        }
        if tick >= last.target_end_tick {
            return Ok(last.source_end_frame.0 as f64);
        }
        let idx = self
            .segments
            .binary_search_by(|seg| {
                if tick < seg.target_start_tick {
                    std::cmp::Ordering::Greater
                } else if tick > seg.target_end_tick {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .unwrap_or(0);
        let seg = &self.segments[idx];
        let frac = if seg.target_duration_ticks > 0 {
            (tick.0.saturating_sub(seg.target_start_tick.0) as f64)
                / (seg.target_duration_ticks as f64)
        } else {
            0.0
        };
        Ok((seg.source_start_frame.0 as f64) + frac * (seg.source_duration_frames as f64))
    }

    pub fn local_stretch_ratio_at_frame(
        &self,
        source_frame: SourceFrame,
    ) -> Result<f64, WarpSpecError> {
        if self.segments.is_empty() {
            return Err(WarpSpecError::NoWarpSegmentsAvailable);
        }
        for seg in &self.segments {
            if source_frame >= seg.source_start_frame && source_frame <= seg.source_end_frame {
                return Ok(seg.stretch_ratio);
            }
        }
        if source_frame < self.segments[0].source_start_frame {
            Ok(self.segments[0].stretch_ratio)
        } else {
            Ok(self.segments[self.segments.len() - 1].stretch_ratio)
        }
    }

    pub fn build_resample_schedule(
        &self,
        step_ticks: i64,
    ) -> Result<Vec<(TimelineTick, f64, f64)>, WarpSpecError> {
        if step_ticks <= 0 {
            return Err(WarpSpecError::InvalidQuantizePolicy {
                reason: "重采样调度步长必须大于 0".to_string(),
            });
        }
        let first = self
            .segments
            .first()
            .ok_or(WarpSpecError::NoWarpSegmentsAvailable)?;
        let last = self
            .segments
            .last()
            .ok_or(WarpSpecError::NoWarpSegmentsAvailable)?;
        let mut schedule = Vec::new();
        let mut tick = first.target_start_tick.0;
        while tick <= last.target_end_tick.0 {
            let src = self.map_tick_to_source(TimelineTick(tick))?;
            let ratio = self.local_stretch_ratio_at_frame(SourceFrame(src.round() as u64))?;
            schedule.push((TimelineTick(tick), src, ratio));
            tick = tick.saturating_add(step_ticks);
        }
        Ok(schedule)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpAuditReport {
    pub clip_id: ClipId,
    pub marker_count: usize,
    pub locked_marker_count: usize,
    pub segment_count: usize,
    pub monotonicity: MonotonicityReport,
    pub stretch: StretchEvaluationReport,
    pub unique_transient_ids: BTreeSet<TransientId>,
    pub checksum: u64,
}

pub fn build_warp_audit_report(
    map: &WarpMarkerMap,
    policy: &StretchConstraintPolicy,
    locked_baseline: Option<&WarpMapSnapshot>,
) -> Result<WarpAuditReport, WarpSpecError> {
    let monotonicity = map.validate_monotonicity(locked_baseline);
    let stretch = map.evaluate_stretch(policy)?;
    let locked_marker_count = map.markers_map().values().filter(|m| m.locked).count();
    let unique_transient_ids: BTreeSet<TransientId> = map
        .markers_map()
        .values()
        .filter_map(|m| m.transient_id)
        .collect();
    Ok(WarpAuditReport {
        clip_id: map.clip_id,
        marker_count: map.marker_count(),
        locked_marker_count,
        segment_count: stretch.segment_count,
        monotonicity,
        stretch,
        unique_transient_ids,
        checksum: map.compute_checksum(),
    })
}

pub fn repair_target_monotonicity(
    map: &mut WarpMarkerMap,
    min_gap_ticks: i64,
) -> Result<usize, WarpSpecError> {
    if min_gap_ticks <= 0 {
        return Err(WarpSpecError::InvalidStretchPolicy {
            reason: "修复单调性的最小刻度间距必须大于 0".to_string(),
        });
    }
    let sorted_ids: Vec<WarpMarkerId> = map.sorted_by_source().iter().map(|m| m.id).collect();
    if sorted_ids.len() < 2 {
        return Ok(0);
    }

    let mut adjusted = 0usize;
    let mut prev_tick = map.clip_start_tick.0;
    for (idx, id) in sorted_ids.iter().enumerate() {
        if idx == 0 {
            if let Some(m) = map.markers.get_mut(id) {
                if m.target_tick != map.clip_start_tick {
                    m.target_tick = map.clip_start_tick;
                    adjusted += 1;
                }
                prev_tick = m.target_tick.0;
            }
            continue;
        }
        if idx + 1 == sorted_ids.len() {
            if let Some(m) = map.markers.get_mut(id) {
                if m.target_tick != map.clip_end_tick {
                    m.target_tick = map.clip_end_tick;
                    adjusted += 1;
                }
            }
            continue;
        }
        let remaining_after = (sorted_ids.len() - 1 - idx) as i64;
        let max_allowed = map
            .clip_end_tick
            .0
            .saturating_sub(remaining_after.saturating_mul(min_gap_ticks));
        let min_allowed = prev_tick.saturating_add(min_gap_ticks);
        if min_allowed > max_allowed {
            return Err(WarpSpecError::SegmentTooShort {
                segment_index: idx,
                source_frames: 0,
                target_ticks: max_allowed.saturating_sub(prev_tick),
            });
        }
        if let Some(m) = map.markers.get_mut(id) {
            if m.target_tick.0 < min_allowed || m.target_tick.0 > max_allowed {
                if m.locked {
                    return Err(WarpSpecError::LockedBoundaryViolation {
                        marker_id: id.0,
                        proposed_tick: m.target_tick.0,
                        limit_tick: min_allowed,
                    });
                }
                m.target_tick = TimelineTick(m.target_tick.0.clamp(min_allowed, max_allowed));
                adjusted += 1;
            }
            prev_tick = m.target_tick.0;
        }
    }
    Ok(adjusted)
}

pub fn compute_anchors_checksum(anchors: &[TransientAnchor]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_u64(hash, anchors.len() as u64);
    for anchor in anchors {
        hash = fnv1a_u64(hash, anchor.id.0);
        hash = fnv1a_u64(hash, anchor.source_frame.0);
        hash = fnv1a_u64(hash, anchor.strength.to_bits());
        hash = fnv1a_u64(hash, anchor.kind as u64);
    }
    hash
}

fn validate_ppq(ppq: u32) -> Result<(), WarpSpecError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(WarpSpecError::InvalidPpq { value: ppq });
    }
    Ok(())
}

fn validate_tempo_bpm(tempo_bpm: f64) -> Result<(), WarpSpecError> {
    if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
        return Err(WarpSpecError::InvalidTempoBpm { value: tempo_bpm });
    }
    Ok(())
}

fn compute_window_energy(slice: &[f32]) -> (f64, f64) {
    let mut sq_sum = 0.0_f64;
    let mut hf_sq_sum = 0.0_f64;
    let mut prev = slice[0] as f64;
    for sample in slice {
        let s = if sample.is_finite() {
            *sample as f64
        } else {
            0.0
        };
        sq_sum += s * s;
        let diff = s - prev;
        hf_sq_sum += diff * diff;
        prev = s;
    }
    let denom = slice.len() as f64;
    ((sq_sum / denom).sqrt(), (hf_sq_sum / denom).sqrt())
}

fn compute_hf_ratio(total_rms: f64, hf_rms: f64) -> f64 {
    if total_rms <= SILENCE_FLOOR_ENERGY {
        return 0.0;
    }
    (hf_rms / (total_rms * 2.0)).clamp(0.0, 1.0)
}

fn compute_prominence_db(value: f64, baseline: f64) -> f64 {
    let base = baseline.max(SILENCE_FLOOR_ENERGY);
    let val = value.max(SILENCE_FLOOR_ENERGY);
    (20.0 * (val / base).log10()).clamp(0.0, 60.0)
}

fn classify_anchor(strength: f64, hf_ratio: f64, slope: f64) -> TransientAnchorKind {
    if hf_ratio >= 0.58 {
        TransientAnchorKind::HiHat
    } else if hf_ratio <= 0.22 && strength >= 0.45 {
        TransientAnchorKind::Kick
    } else if hf_ratio > 0.22 && hf_ratio < 0.58 && slope >= 0.05 {
        TransientAnchorKind::Snare
    } else if slope < 0.03 {
        TransientAnchorKind::TonalAttack
    } else {
        TransientAnchorKind::GeneralOnset
    }
}

fn snap_zero_crossing(samples: &[f32], center: u64, max_radius: usize) -> u64 {
    if max_radius == 0 || samples.len() < 2 {
        return center;
    }
    let c = (center as usize).min(samples.len() - 1);
    let lo = c.saturating_sub(max_radius);
    let hi = (c + max_radius).min(samples.len() - 1);
    let mut best = c;
    let mut best_dist = usize::MAX;
    for idx in lo..hi {
        let a = samples[idx];
        let b = samples[idx + 1];
        if (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0) {
            let dist = idx.abs_diff(c);
            if dist < best_dist {
                best_dist = dist;
                best = idx;
            }
        }
    }
    best as u64
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    for byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}
