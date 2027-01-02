use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 9_600;
const MAX_BAR_COUNT: usize = 64;
const MAX_ALLOWED_SLICES: usize = 4_096;
const MAX_MERGE_WINDOW_MS: f64 = 250.0;
const MAX_TEMPLATE_ID_CHARS: usize = 64;
const MAX_TEMPLATE_LABEL_CHARS: usize = 96;
const MIN_SWING_RATIO: f64 = 0.50;
const MAX_SWING_RATIO: f64 = 0.75;
const MIN_TIME_SIG_NUMERATOR: u8 = 1;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MAX_TIME_SIG_DENOMINATOR: u8 = 32;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const DEFAULT_ACCENT_DELTA: f64 = 0.15;
const DEFAULT_ACCENT_FLOOR: f64 = 0.80;

#[derive(Debug, Clone, PartialEq)]
pub enum GrooveSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        bpm: f64,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBarCount {
        bar_count: usize,
    },
    InvalidThreshold {
        name: &'static str,
        value: f64,
    },
    InvalidSliceWindow {
        start_sample: u64,
        end_sample: u64,
    },
    InvalidSlicePeak {
        slice_id: u32,
        peak_sample: u64,
    },
    OutOfOrderTransient {
        previous_sample: u64,
        current_sample: u64,
    },
    EmptySliceList,
    DuplicateSliceId {
        slice_id: u32,
    },
    DuplicateTemplateId {
        template_id: String,
    },
    TemplateNotFound {
        template_id: String,
    },
    InvalidTemplateId,
    InvalidTemplateLabel,
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidVelocityCurve {
        parameter: f64,
    },
    InvalidSwingRatio {
        swing_ratio: f64,
    },
    InvalidStrengthFactor {
        name: &'static str,
        factor: f64,
    },
    InvalidDurationRatio {
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidMergeWindow {
        window_ms: f64,
    },
    InvalidEnergyValue {
        slice_id: u32,
        value: f64,
    },
    InvalidConfidenceValue {
        slice_id: u32,
        value: f64,
    },
    InvalidSpectralCentroid {
        slice_id: u32,
        value: f64,
    },
    InvalidBlendWeight {
        weight: f64,
    },
    IncompatibleTemplates {
        reason: &'static str,
    },
    CapacityExceeded {
        limit: usize,
        actual: usize,
    },
    EmptyAcceptedSlices,
    NumericOverflow {
        context: &'static str,
    },
}

impl fmt::Display for GrooveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：{sample_rate_hz}"
                )
            }
            Self::InvalidTempo { bpm } => {
                write!(
                    f,
                    "速度超出允许范围（{MIN_TEMPO_BPM}..={MAX_TEMPO_BPM} BPM）：{bpm}"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "每四分音符刻度数超出允许范围（{MIN_PPQ}..={MAX_PPQ}）：{ppq}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "无效拍号：{numerator}/{denominator}")
            }
            Self::InvalidBarCount { bar_count } => {
                write!(f, "小节数超出允许范围（1..={MAX_BAR_COUNT}）：{bar_count}")
            }
            Self::InvalidThreshold { name, value } => {
                write!(f, "阈值参数 {name} 非法（须位于 0.0..=1.0）：{value}")
            }
            Self::InvalidSliceWindow {
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "切片采样区间非法：起始 {start_sample}，结束 {end_sample}"
                )
            }
            Self::InvalidSlicePeak {
                slice_id,
                peak_sample,
            } => {
                write!(f, "切片 {slice_id} 峰值采样位置超出区间：{peak_sample}")
            }
            Self::OutOfOrderTransient {
                previous_sample,
                current_sample,
            } => {
                write!(
                    f,
                    "瞬态起点未按时间非递减排序：前序 {previous_sample}，当前 {current_sample}"
                )
            }
            Self::EmptySliceList => write!(f, "输入瞬态切片列表为空"),
            Self::DuplicateSliceId { slice_id } => write!(f, "存在重复的切片编号：{slice_id}"),
            Self::DuplicateTemplateId { template_id } => {
                write!(f, "律动模板编号已存在：{template_id}")
            }
            Self::TemplateNotFound { template_id } => {
                write!(f, "未找到律动模板：{template_id}")
            }
            Self::InvalidTemplateId => {
                write!(
                    f,
                    "律动模板编号不能为空、含空白字符或超过 {MAX_TEMPLATE_ID_CHARS} 字符"
                )
            }
            Self::InvalidTemplateLabel => {
                write!(
                    f,
                    "律动模板名称不能为空或超过 {MAX_TEMPLATE_LABEL_CHARS} 字符"
                )
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道超出范围（0..={MAX_MIDI_CHANNEL}）：{channel}")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高超出范围（0..={MAX_MIDI_NOTE}）：{note}")
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "MIDI 力度区间非法（须满足 1 <= 最小值 <= 最大值 <= 127）：{min_velocity}..={max_velocity}"
                )
            }
            Self::InvalidVelocityCurve { parameter } => {
                write!(f, "力度映射曲线参数非法：{parameter}")
            }
            Self::InvalidSwingRatio { swing_ratio } => {
                write!(
                    f,
                    "摇摆比例超出允许范围（{MIN_SWING_RATIO}..={MAX_SWING_RATIO}）：{swing_ratio}"
                )
            }
            Self::InvalidStrengthFactor { name, factor } => {
                write!(f, "强度系数 {name} 非法（须位于 0.0..=1.0）：{factor}")
            }
            Self::InvalidDurationRatio {
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "时值门限比例非法（须满足 0.05 <= 最小值 <= 最大值 <= 4.0）：{min_ratio}..={max_ratio}"
                )
            }
            Self::InvalidMergeWindow { window_ms } => {
                write!(
                    f,
                    "合并窗口毫秒数超出允许范围（0.0..={MAX_MERGE_WINDOW_MS}）：{window_ms}"
                )
            }
            Self::InvalidEnergyValue { slice_id, value } => {
                write!(f, "切片 {slice_id} 能量值非法（须位于 0.0..=1.0）：{value}")
            }
            Self::InvalidConfidenceValue { slice_id, value } => {
                write!(f, "切片 {slice_id} 置信度非法（须位于 0.0..=1.0）：{value}")
            }
            Self::InvalidSpectralCentroid { slice_id, value } => {
                write!(f, "切片 {slice_id} 频谱质心非法（须为非负有限值）：{value}")
            }
            Self::InvalidBlendWeight { weight } => {
                write!(f, "模板融合权重非法（须位于 0.0..=1.0）：{weight}")
            }
            Self::IncompatibleTemplates { reason } => {
                write!(f, "律动模板不兼容，无法融合：{reason}")
            }
            Self::CapacityExceeded { limit, actual } => {
                write!(f, "数量超出上限：上限 {limit}，实际 {actual}")
            }
            Self::EmptyAcceptedSlices => write!(f, "过滤后无可用瞬态切片可构建律动模板"),
            Self::NumericOverflow { context } => write!(f, "数值计算溢出或无效：{context}"),
        }
    }
}

impl Error for GrooveSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SliceBandHint {
    LowPercussive,
    MidSnare,
    HighHat,
    FullBand,
    Custom(u8),
}

impl SliceBandHint {
    pub fn default_midi_note(self) -> u8 {
        match self {
            Self::LowPercussive => 36,
            Self::MidSnare => 38,
            Self::HighHat => 42,
            Self::FullBand => 40,
            Self::Custom(offset) => 60u8.saturating_add(offset % 24),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityMappingCurve {
    Linear,
    Power { exponent: f64 },
    Logarithmic { boost: f64 },
    SoftCompressed { knee: f64 },
}

impl VelocityMappingCurve {
    pub fn validate(self) -> Result<(), GrooveSpecError> {
        match self {
            Self::Linear => Ok(()),
            Self::Power { exponent } => {
                if !exponent.is_finite() || !(0.2..=4.0).contains(&exponent) {
                    return Err(GrooveSpecError::InvalidVelocityCurve {
                        parameter: exponent,
                    });
                }
                Ok(())
            }
            Self::Logarithmic { boost } => {
                if !boost.is_finite() || !(0.5..=20.0).contains(&boost) {
                    return Err(GrooveSpecError::InvalidVelocityCurve { parameter: boost });
                }
                Ok(())
            }
            Self::SoftCompressed { knee } => {
                if !knee.is_finite() || !(0.1..=0.95).contains(&knee) {
                    return Err(GrooveSpecError::InvalidVelocityCurve { parameter: knee });
                }
                Ok(())
            }
        }
    }

    pub fn apply(self, normalized: f64) -> Result<f64, GrooveSpecError> {
        self.validate()?;
        if !normalized.is_finite() {
            return Err(GrooveSpecError::InvalidThreshold {
                name: "normalized_intensity",
                value: normalized,
            });
        }
        let clamped = normalized.clamp(0.0, 1.0);
        let mapped = match self {
            Self::Linear => clamped,
            Self::Power { exponent } => clamped.powf(exponent),
            Self::Logarithmic { boost } => (1.0 + boost * clamped).ln() / (1.0 + boost).ln(),
            Self::SoftCompressed { knee } => {
                if clamped <= knee {
                    clamped
                } else {
                    let excess = (clamped - knee) / (1.0 - knee);
                    knee + (1.0 - knee) * (excess / (1.0 + excess)) * 2.0
                }
            }
        };
        Ok(mapped.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeGridDivision {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl QuantizeGridDivision {
    pub fn steps_per_whole_note(self) -> usize {
        match self {
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::EighthTriplet => 12,
            Self::Sixteenth => 16,
            Self::SixteenthTriplet => 24,
            Self::ThirtySecond => 32,
        }
    }

    pub fn ticks_per_step(self, ppq: u32) -> Result<u64, GrooveSpecError> {
        validate_ppq(ppq)?;
        let ppq_u64 = u64::from(ppq);
        let ticks = match self {
            Self::Quarter => ppq_u64,
            Self::Eighth => ppq_u64 / 2,
            Self::EighthTriplet => ppq_u64 / 3,
            Self::Sixteenth => ppq_u64 / 4,
            Self::SixteenthTriplet => ppq_u64 / 6,
            Self::ThirtySecond => ppq_u64 / 8,
        };
        Ok(ticks.max(1))
    }

    pub fn supports_swing(self) -> bool {
        matches!(self, Self::Eighth | Self::Sixteenth)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, GrooveSpecError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(self) -> Result<(), GrooveSpecError> {
        let valid_num = (MIN_TIME_SIG_NUMERATOR..=MAX_TIME_SIG_NUMERATOR).contains(&self.numerator);
        let valid_den = self.denominator >= 1
            && self.denominator <= MAX_TIME_SIG_DENOMINATOR
            && self.denominator.is_power_of_two();
        if !valid_num || !valid_den {
            return Err(GrooveSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn steps_per_bar(self, grid: QuantizeGridDivision) -> Result<usize, GrooveSpecError> {
        self.validate()?;
        let numerator = usize::from(self.numerator);
        let denominator = usize::from(self.denominator);
        let raw = grid.steps_per_whole_note().checked_mul(numerator).ok_or(
            GrooveSpecError::NumericOverflow {
                context: "每小节步数乘法",
            },
        )?;
        Ok((raw / denominator).max(1))
    }

    pub fn ticks_per_bar(self, ppq: u32) -> Result<u64, GrooveSpecError> {
        self.validate()?;
        validate_ppq(ppq)?;
        let quarter_per_bar = 4.0 * f64::from(self.numerator) / f64::from(self.denominator);
        let ticks = (quarter_per_bar * f64::from(ppq)).round();
        if !ticks.is_finite() || ticks < 1.0 {
            return Err(GrooveSpecError::NumericOverflow {
                context: "每小节刻度数",
            });
        }
        Ok(ticks as u64)
    }

    pub fn bar_duration_ms(self, bpm: f64) -> Result<f64, GrooveSpecError> {
        self.validate()?;
        validate_tempo(bpm)?;
        let quarter_notes = 4.0 * f64::from(self.numerator) / f64::from(self.denominator);
        Ok(quarter_notes * 60_000.0 / bpm)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientSlice {
    pub slice_id: u32,
    pub onset_sample: u64,
    pub peak_sample: u64,
    pub end_sample: u64,
    pub peak_linear: f64,
    pub rms_energy: f64,
    pub confidence: f64,
    pub band_hint: SliceBandHint,
    pub spectral_centroid_hz: f64,
}

impl TransientSlice {
    pub fn validate(&self) -> Result<(), GrooveSpecError> {
        if self.end_sample <= self.onset_sample {
            return Err(GrooveSpecError::InvalidSliceWindow {
                start_sample: self.onset_sample,
                end_sample: self.end_sample,
            });
        }
        if self.peak_sample < self.onset_sample || self.peak_sample > self.end_sample {
            return Err(GrooveSpecError::InvalidSlicePeak {
                slice_id: self.slice_id,
                peak_sample: self.peak_sample,
            });
        }
        if !self.peak_linear.is_finite() || !(0.0..=1.0).contains(&self.peak_linear) {
            return Err(GrooveSpecError::InvalidEnergyValue {
                slice_id: self.slice_id,
                value: self.peak_linear,
            });
        }
        if !self.rms_energy.is_finite() || !(0.0..=1.0).contains(&self.rms_energy) {
            return Err(GrooveSpecError::InvalidEnergyValue {
                slice_id: self.slice_id,
                value: self.rms_energy,
            });
        }
        if !self.confidence.is_finite() || !(0.0..=1.0).contains(&self.confidence) {
            return Err(GrooveSpecError::InvalidConfidenceValue {
                slice_id: self.slice_id,
                value: self.confidence,
            });
        }
        if !self.spectral_centroid_hz.is_finite() || self.spectral_centroid_hz < 0.0 {
            return Err(GrooveSpecError::InvalidSpectralCentroid {
                slice_id: self.slice_id,
                value: self.spectral_centroid_hz,
            });
        }
        Ok(())
    }

    pub fn duration_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.onset_sample)
    }

    pub fn attack_samples(&self) -> u64 {
        self.peak_sample.saturating_sub(self.onset_sample)
    }

    pub fn duration_ms(&self, sample_rate_hz: u32) -> Result<f64, GrooveSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(self.duration_samples() as f64 * 1_000.0 / f64::from(sample_rate_hz))
    }

    pub fn effective_intensity(&self) -> f64 {
        (0.65 * self.peak_linear + 0.35 * self.rms_energy).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceToMidiConfig {
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub grid: QuantizeGridDivision,
    pub bar_count: usize,
    pub min_confidence: f64,
    pub min_peak_linear: f64,
    pub merge_window_ms: f64,
    pub max_slice_count: usize,
    pub velocity_curve: VelocityMappingCurve,
    pub min_midi_velocity: u8,
    pub max_midi_velocity: u8,
    pub default_midi_channel: u8,
    pub default_note_map: BTreeMap<SliceBandHint, u8>,
    pub fallback_midi_note: u8,
    pub min_gate_ratio: f64,
    pub max_gate_ratio: f64,
    pub swing_ratio: f64,
    pub max_timing_offset_ticks: i64,
}

impl Default for SliceToMidiConfig {
    fn default() -> Self {
        let mut default_note_map = BTreeMap::new();
        default_note_map.insert(SliceBandHint::LowPercussive, 36);
        default_note_map.insert(SliceBandHint::MidSnare, 38);
        default_note_map.insert(SliceBandHint::HighHat, 42);
        default_note_map.insert(SliceBandHint::FullBand, 40);
        Self {
            sample_rate_hz: 48_000,
            tempo_bpm: 120.0,
            ppq: 480,
            time_signature: TimeSignature::default(),
            grid: QuantizeGridDivision::Sixteenth,
            bar_count: 1,
            min_confidence: 0.25,
            min_peak_linear: 0.05,
            merge_window_ms: 12.0,
            max_slice_count: 512,
            velocity_curve: VelocityMappingCurve::Linear,
            min_midi_velocity: 20,
            max_midi_velocity: 127,
            default_midi_channel: 9,
            default_note_map,
            fallback_midi_note: 36,
            min_gate_ratio: 0.20,
            max_gate_ratio: 2.00,
            swing_ratio: 0.50,
            max_timing_offset_ticks: 60,
        }
    }
}

impl SliceToMidiConfig {
    pub fn validate(&self) -> Result<(), GrooveSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_tempo(self.tempo_bpm)?;
        validate_ppq(self.ppq)?;
        self.time_signature.validate()?;
        if self.bar_count == 0 || self.bar_count > MAX_BAR_COUNT {
            return Err(GrooveSpecError::InvalidBarCount {
                bar_count: self.bar_count,
            });
        }
        validate_unit_threshold("min_confidence", self.min_confidence)?;
        validate_unit_threshold("min_peak_linear", self.min_peak_linear)?;
        if !self.merge_window_ms.is_finite()
            || self.merge_window_ms < 0.0
            || self.merge_window_ms > MAX_MERGE_WINDOW_MS
        {
            return Err(GrooveSpecError::InvalidMergeWindow {
                window_ms: self.merge_window_ms,
            });
        }
        if self.max_slice_count == 0 || self.max_slice_count > MAX_ALLOWED_SLICES {
            return Err(GrooveSpecError::CapacityExceeded {
                limit: MAX_ALLOWED_SLICES,
                actual: self.max_slice_count,
            });
        }
        self.velocity_curve.validate()?;
        if self.min_midi_velocity < MIN_MIDI_VELOCITY
            || self.max_midi_velocity > MAX_MIDI_VELOCITY
            || self.min_midi_velocity > self.max_midi_velocity
        {
            return Err(GrooveSpecError::InvalidVelocityRange {
                min_velocity: self.min_midi_velocity,
                max_velocity: self.max_midi_velocity,
            });
        }
        if self.default_midi_channel > MAX_MIDI_CHANNEL {
            return Err(GrooveSpecError::InvalidMidiChannel {
                channel: self.default_midi_channel,
            });
        }
        if self.fallback_midi_note > MAX_MIDI_NOTE {
            return Err(GrooveSpecError::InvalidMidiNote {
                note: self.fallback_midi_note,
            });
        }
        for note in self.default_note_map.values() {
            if *note > MAX_MIDI_NOTE {
                return Err(GrooveSpecError::InvalidMidiNote { note: *note });
            }
        }
        if !self.min_gate_ratio.is_finite()
            || !self.max_gate_ratio.is_finite()
            || self.min_gate_ratio < 0.05
            || self.max_gate_ratio > 4.0
            || self.min_gate_ratio > self.max_gate_ratio
        {
            return Err(GrooveSpecError::InvalidDurationRatio {
                min_ratio: self.min_gate_ratio,
                max_ratio: self.max_gate_ratio,
            });
        }
        if !self.swing_ratio.is_finite()
            || !(MIN_SWING_RATIO..=MAX_SWING_RATIO).contains(&self.swing_ratio)
        {
            return Err(GrooveSpecError::InvalidSwingRatio {
                swing_ratio: self.swing_ratio,
            });
        }
        if self.max_timing_offset_ticks < 0 {
            return Err(GrooveSpecError::NumericOverflow {
                context: "最大微时序偏移刻度不能为负",
            });
        }
        Ok(())
    }

    pub fn resolve_midi_note(&self, hint: SliceBandHint) -> u8 {
        self.default_note_map
            .get(&hint)
            .copied()
            .unwrap_or_else(|| self.fallback_midi_note.min(MAX_MIDI_NOTE))
    }

    pub fn total_steps(&self) -> Result<usize, GrooveSpecError> {
        let per_bar = self.time_signature.steps_per_bar(self.grid)?;
        per_bar
            .checked_mul(self.bar_count)
            .ok_or(GrooveSpecError::NumericOverflow {
                context: "模板总步数",
            })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveStepSlot {
    pub step_index: usize,
    pub bar_index: usize,
    pub grid_tick: u64,
    pub timing_offset_ticks: i64,
    pub timing_offset_ms: f64,
    pub normalized_velocity: f64,
    pub velocity_offset: i16,
    pub gate_ratio: f64,
    pub confidence: f64,
    pub hit_count: usize,
    pub dominant_band: SliceBandHint,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveMidiNote {
    pub source_slice_id: u32,
    pub step_index: usize,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub grid_tick: u64,
    pub timing_offset_ticks: i64,
    pub duration_ticks: u64,
    pub band_hint: SliceBandHint,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiGrooveTemplate {
    pub template_id: String,
    pub label: String,
    pub source_tempo_bpm: f64,
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub grid: QuantizeGridDivision,
    pub bar_count: usize,
    pub total_steps: usize,
    pub swing_estimate_ratio: f64,
    pub accent_step_indices: BTreeSet<usize>,
    pub steps: BTreeMap<usize, GrooveStepSlot>,
    pub notes: Vec<GrooveMidiNote>,
    pub tags: BTreeSet<String>,
}

impl MidiGrooveTemplate {
    pub fn validate(&self) -> Result<(), GrooveSpecError> {
        validate_template_id(&self.template_id)?;
        validate_template_label(&self.label)?;
        validate_tempo(self.source_tempo_bpm)?;
        validate_ppq(self.ppq)?;
        self.time_signature.validate()?;
        if self.bar_count == 0 || self.bar_count > MAX_BAR_COUNT {
            return Err(GrooveSpecError::InvalidBarCount {
                bar_count: self.bar_count,
            });
        }
        if !self.swing_estimate_ratio.is_finite()
            || !(MIN_SWING_RATIO..=MAX_SWING_RATIO).contains(&self.swing_estimate_ratio)
        {
            return Err(GrooveSpecError::InvalidSwingRatio {
                swing_ratio: self.swing_estimate_ratio,
            });
        }
        for (key, slot) in &self.steps {
            if *key != slot.step_index || *key >= self.total_steps {
                return Err(GrooveSpecError::NumericOverflow {
                    context: "律动步槽位索引越界",
                });
            }
            if !slot.normalized_velocity.is_finite()
                || !(0.0..=1.0).contains(&slot.normalized_velocity)
            {
                return Err(GrooveSpecError::InvalidThreshold {
                    name: "normalized_velocity",
                    value: slot.normalized_velocity,
                });
            }
            if !slot.confidence.is_finite() || !(0.0..=1.0).contains(&slot.confidence) {
                return Err(GrooveSpecError::InvalidThreshold {
                    name: "confidence",
                    value: slot.confidence,
                });
            }
        }
        for accent in &self.accent_step_indices {
            if *accent >= self.total_steps {
                return Err(GrooveSpecError::NumericOverflow {
                    context: "重音步索引越界",
                });
            }
        }
        for midi_note in &self.notes {
            if midi_note.channel > MAX_MIDI_CHANNEL {
                return Err(GrooveSpecError::InvalidMidiChannel {
                    channel: midi_note.channel,
                });
            }
            if midi_note.note > MAX_MIDI_NOTE {
                return Err(GrooveSpecError::InvalidMidiNote {
                    note: midi_note.note,
                });
            }
            if midi_note.velocity < MIN_MIDI_VELOCITY || midi_note.velocity > MAX_MIDI_VELOCITY {
                return Err(GrooveSpecError::InvalidVelocityRange {
                    min_velocity: midi_note.velocity,
                    max_velocity: MAX_MIDI_VELOCITY,
                });
            }
        }
        Ok(())
    }

    pub fn active_step_count(&self) -> usize {
        self.steps.len()
    }

    pub fn density_ratio(&self) -> f64 {
        if self.total_steps == 0 {
            return 0.0;
        }
        self.steps.len() as f64 / self.total_steps as f64
    }

    pub fn mean_abs_offset_ms(&self) -> f64 {
        if self.steps.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.steps.values().map(|s| s.timing_offset_ms.abs()).sum();
        sum / self.steps.len() as f64
    }

    pub fn max_abs_offset_ticks(&self) -> i64 {
        self.steps
            .values()
            .map(|s| s.timing_offset_ticks.abs())
            .max()
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveApplyParams {
    pub timing_strength: f64,
    pub velocity_strength: f64,
    pub duration_strength: f64,
    pub swing_override: Option<f64>,
    pub humanize_max_offset_ticks: u32,
    pub seed: u64,
}

impl Default for GrooveApplyParams {
    fn default() -> Self {
        Self {
            timing_strength: 1.0,
            velocity_strength: 0.75,
            duration_strength: 0.5,
            swing_override: None,
            humanize_max_offset_ticks: 0,
            seed: 1,
        }
    }
}

impl GrooveApplyParams {
    pub fn validate(&self) -> Result<(), GrooveSpecError> {
        validate_strength("timing_strength", self.timing_strength)?;
        validate_strength("velocity_strength", self.velocity_strength)?;
        validate_strength("duration_strength", self.duration_strength)?;
        if let Some(swing) = self.swing_override
            && (!swing.is_finite() || !(MIN_SWING_RATIO..=MAX_SWING_RATIO).contains(&swing))
        {
            return Err(GrooveSpecError::InvalidSwingRatio { swing_ratio: swing });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetMidiEvent {
    pub event_id: u64,
    pub channel: u8,
    pub note: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveExtractionReport {
    pub input_slice_count: usize,
    pub filtered_low_confidence_count: usize,
    pub filtered_low_peak_count: usize,
    pub merged_slice_count: usize,
    pub accepted_slice_count: usize,
    pub out_of_range_clamped_count: usize,
    pub active_steps: usize,
    pub total_steps: usize,
    pub estimated_swing_ratio: f64,
    pub mean_abs_timing_offset_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveTemplateExtractionResult {
    pub template: MidiGrooveTemplate,
    pub report: GrooveExtractionReport,
}

#[derive(Debug, Clone, Default)]
pub struct GrooveTemplateRegistry {
    templates: BTreeMap<String, MidiGrooveTemplate>,
}

impl GrooveTemplateRegistry {
    pub fn new() -> Self {
        Self {
            templates: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, template: MidiGrooveTemplate) -> Result<(), GrooveSpecError> {
        template.validate()?;
        if self.templates.contains_key(&template.template_id) {
            return Err(GrooveSpecError::DuplicateTemplateId {
                template_id: template.template_id,
            });
        }
        self.templates
            .insert(template.template_id.clone(), template);
        Ok(())
    }

    pub fn get(&self, template_id: &str) -> Option<&MidiGrooveTemplate> {
        self.templates.get(template_id)
    }

    pub fn remove(&mut self, template_id: &str) -> Result<MidiGrooveTemplate, GrooveSpecError> {
        self.templates
            .remove(template_id)
            .ok_or_else(|| GrooveSpecError::TemplateNotFound {
                template_id: template_id.to_owned(),
            })
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    pub fn ids(&self) -> Vec<String> {
        self.templates.keys().cloned().collect()
    }

    pub fn list_by_grid(&self, grid: QuantizeGridDivision) -> Vec<&MidiGrooveTemplate> {
        self.templates.values().filter(|t| t.grid == grid).collect()
    }

    pub fn list_by_tag(&self, tag: &str) -> Vec<&MidiGrooveTemplate> {
        self.templates
            .values()
            .filter(|t| t.tags.contains(tag))
            .collect()
    }

    pub fn blend_templates(
        &self,
        first_id: &str,
        second_id: &str,
        weight_second: f64,
        new_id: &str,
        new_label: &str,
    ) -> Result<MidiGrooveTemplate, GrooveSpecError> {
        let first =
            self.templates
                .get(first_id)
                .ok_or_else(|| GrooveSpecError::TemplateNotFound {
                    template_id: first_id.to_owned(),
                })?;
        let second =
            self.templates
                .get(second_id)
                .ok_or_else(|| GrooveSpecError::TemplateNotFound {
                    template_id: second_id.to_owned(),
                })?;
        blend_two_templates(first, second, weight_second, new_id, new_label)
    }
}

pub fn estimate_slice_band_hint(spectral_centroid_hz: f64) -> SliceBandHint {
    if !spectral_centroid_hz.is_finite() || spectral_centroid_hz < 0.0 {
        return SliceBandHint::FullBand;
    }
    if spectral_centroid_hz < 250.0 {
        SliceBandHint::LowPercussive
    } else if spectral_centroid_hz < 2_500.0 {
        SliceBandHint::MidSnare
    } else {
        SliceBandHint::HighHat
    }
}

pub fn sample_to_tick(
    sample: u64,
    sample_rate_hz: u32,
    bpm: f64,
    ppq: u32,
) -> Result<f64, GrooveSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_tempo(bpm)?;
    validate_ppq(ppq)?;
    let seconds = sample as f64 / f64::from(sample_rate_hz);
    let beats = seconds * bpm / 60.0;
    let tick = beats * f64::from(ppq);
    if !tick.is_finite() || tick < 0.0 {
        return Err(GrooveSpecError::NumericOverflow {
            context: "采样位置转刻度",
        });
    }
    Ok(tick)
}

pub fn tick_to_ms(tick: f64, bpm: f64, ppq: u32) -> Result<f64, GrooveSpecError> {
    validate_tempo(bpm)?;
    validate_ppq(ppq)?;
    if !tick.is_finite() {
        return Err(GrooveSpecError::NumericOverflow {
            context: "刻度转毫秒",
        });
    }
    let beats = tick / f64::from(ppq);
    Ok(beats * 60_000.0 / bpm)
}

pub fn map_energy_to_midi_velocity(
    intensity: f64,
    curve: VelocityMappingCurve,
    min_velocity: u8,
    max_velocity: u8,
) -> Result<u8, GrooveSpecError> {
    if min_velocity < MIN_MIDI_VELOCITY
        || max_velocity > MAX_MIDI_VELOCITY
        || min_velocity > max_velocity
    {
        return Err(GrooveSpecError::InvalidVelocityRange {
            min_velocity,
            max_velocity,
        });
    }
    let curved = curve.apply(intensity)?;
    let span = f64::from(max_velocity - min_velocity);
    let raw = f64::from(min_velocity) + curved * span;
    Ok(raw
        .round()
        .clamp(f64::from(min_velocity), f64::from(max_velocity)) as u8)
}

pub fn compute_swing_ratio_from_steps(
    steps: &BTreeMap<usize, GrooveStepSlot>,
    grid: QuantizeGridDivision,
    ticks_per_step: u64,
) -> f64 {
    if !grid.supports_swing() || ticks_per_step == 0 {
        return MIN_SWING_RATIO;
    }
    let mut odd_offset_sum = 0.0;
    let mut odd_count = 0usize;
    for slot in steps.values() {
        if slot.step_index % 2 == 1 {
            odd_offset_sum += slot.timing_offset_ticks as f64;
            odd_count += 1;
        }
    }
    if odd_count == 0 {
        return MIN_SWING_RATIO;
    }
    let mean_odd_offset = odd_offset_sum / odd_count as f64;
    let pair_ticks = (ticks_per_step.saturating_mul(2)) as f64;
    let ratio = MIN_SWING_RATIO + mean_odd_offset / pair_ticks;
    ratio.clamp(MIN_SWING_RATIO, MAX_SWING_RATIO)
}

pub fn extract_midi_groove_template(
    template_id: &str,
    label: &str,
    slices: &[TransientSlice],
    config: &SliceToMidiConfig,
) -> Result<GrooveTemplateExtractionResult, GrooveSpecError> {
    validate_template_id(template_id)?;
    validate_template_label(label)?;
    config.validate()?;
    if slices.is_empty() {
        return Err(GrooveSpecError::EmptySliceList);
    }
    if slices.len() > config.max_slice_count {
        return Err(GrooveSpecError::CapacityExceeded {
            limit: config.max_slice_count,
            actual: slices.len(),
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut prev_onset: Option<u64> = None;
    let mut filtered_low_confidence = 0usize;
    let mut filtered_low_peak = 0usize;
    let mut candidate_slices: Vec<TransientSlice> = Vec::new();

    for slice in slices {
        slice.validate()?;
        if !seen_ids.insert(slice.slice_id) {
            return Err(GrooveSpecError::DuplicateSliceId {
                slice_id: slice.slice_id,
            });
        }
        if let Some(prev) = prev_onset
            && slice.onset_sample < prev
        {
            return Err(GrooveSpecError::OutOfOrderTransient {
                previous_sample: prev,
                current_sample: slice.onset_sample,
            });
        }
        prev_onset = Some(slice.onset_sample);

        if slice.confidence < config.min_confidence {
            filtered_low_confidence += 1;
            continue;
        }
        if slice.peak_linear < config.min_peak_linear {
            filtered_low_peak += 1;
            continue;
        }
        candidate_slices.push(slice.clone());
    }

    let merge_window_samples =
        (config.merge_window_ms * f64::from(config.sample_rate_hz) / 1_000.0).round() as u64;
    let mut merged: Vec<TransientSlice> = Vec::new();
    let mut merged_count = 0usize;

    for slice in candidate_slices {
        if let Some(last) = merged.last_mut()
            && slice.onset_sample.saturating_sub(last.onset_sample) <= merge_window_samples
        {
            merged_count += 1;
            if slice.effective_intensity() > last.effective_intensity() {
                let kept_end = last.end_sample.max(slice.end_sample);
                *last = slice;
                last.end_sample = kept_end;
            } else {
                last.end_sample = last.end_sample.max(slice.end_sample);
                last.confidence = last.confidence.max(slice.confidence);
            }
            continue;
        }
        merged.push(slice);
    }

    if merged.is_empty() {
        return Err(GrooveSpecError::EmptyAcceptedSlices);
    }

    let ticks_per_step = config.grid.ticks_per_step(config.ppq)?;
    let steps_per_bar = config.time_signature.steps_per_bar(config.grid)?;
    let total_steps = config.total_steps()?;
    let max_total_ticks = (total_steps as u64).saturating_mul(ticks_per_step);

    struct StepAccum {
        offset_sum: f64,
        offset_ms_sum: f64,
        velocity_sum: f64,
        gate_sum: f64,
        confidence_sum: f64,
        hit_count: usize,
        band_weights: BTreeMap<SliceBandHint, f64>,
    }

    let mut accums: BTreeMap<usize, StepAccum> = BTreeMap::new();
    let mut notes: Vec<GrooveMidiNote> = Vec::with_capacity(merged.len());
    let mut out_of_range_clamped = 0usize;

    for slice in &merged {
        let onset_tick = sample_to_tick(
            slice.onset_sample,
            config.sample_rate_hz,
            config.tempo_bpm,
            config.ppq,
        )?;
        let end_tick = sample_to_tick(
            slice.end_sample,
            config.sample_rate_hz,
            config.tempo_bpm,
            config.ppq,
        )?;

        let bounded_tick = if onset_tick >= max_total_ticks as f64 {
            out_of_range_clamped += 1;
            max_total_ticks.saturating_sub(ticks_per_step) as f64
        } else {
            onset_tick
        };

        let raw_step = (bounded_tick / ticks_per_step as f64).round() as usize;
        let step_index = raw_step.min(total_steps.saturating_sub(1));
        let grid_tick = (step_index as u64).saturating_mul(ticks_per_step);
        let raw_offset = (bounded_tick - grid_tick as f64).round() as i64;
        let clamped_offset = raw_offset.clamp(
            -config.max_timing_offset_ticks,
            config.max_timing_offset_ticks,
        );
        if clamped_offset != raw_offset {
            out_of_range_clamped += 1;
        }
        let offset_ms = tick_to_ms(clamped_offset as f64, config.tempo_bpm, config.ppq)?;
        let start_tick = if clamped_offset >= 0 {
            grid_tick.saturating_add(clamped_offset as u64)
        } else {
            grid_tick.saturating_sub(clamped_offset.unsigned_abs())
        };

        let intensity = slice.effective_intensity();
        let velocity = map_energy_to_midi_velocity(
            intensity,
            config.velocity_curve,
            config.min_midi_velocity,
            config.max_midi_velocity,
        )?;
        let normalized_velocity = f64::from(velocity) / f64::from(MAX_MIDI_VELOCITY);

        let raw_duration_ticks = (end_tick - onset_tick).max(1.0);
        let raw_gate_ratio = raw_duration_ticks / ticks_per_step as f64;
        let gate_ratio = raw_gate_ratio.clamp(config.min_gate_ratio, config.max_gate_ratio);
        let duration_ticks = ((gate_ratio * ticks_per_step as f64).round() as u64).max(1);
        let midi_note_num = config.resolve_midi_note(slice.band_hint);

        notes.push(GrooveMidiNote {
            source_slice_id: slice.slice_id,
            step_index,
            channel: config.default_midi_channel,
            note: midi_note_num,
            velocity,
            start_tick,
            grid_tick,
            timing_offset_ticks: clamped_offset,
            duration_ticks,
            band_hint: slice.band_hint,
            confidence: slice.confidence,
        });

        let entry = accums.entry(step_index).or_insert_with(|| StepAccum {
            offset_sum: 0.0,
            offset_ms_sum: 0.0,
            velocity_sum: 0.0,
            gate_sum: 0.0,
            confidence_sum: 0.0,
            hit_count: 0,
            band_weights: BTreeMap::new(),
        });
        entry.offset_sum += clamped_offset as f64;
        entry.offset_ms_sum += offset_ms;
        entry.velocity_sum += normalized_velocity;
        entry.gate_sum += gate_ratio;
        entry.confidence_sum += slice.confidence;
        entry.hit_count += 1;
        *entry.band_weights.entry(slice.band_hint).or_insert(0.0) += intensity;
    }

    let mut steps = BTreeMap::new();
    let mut velocity_total = 0.0;
    for (step_index, acc) in accums {
        let count_f = acc.hit_count as f64;
        let mean_offset = (acc.offset_sum / count_f).round() as i64;
        let mean_offset_ms = acc.offset_ms_sum / count_f;
        let mean_norm_vel = (acc.velocity_sum / count_f).clamp(0.0, 1.0);
        let mean_gate =
            (acc.gate_sum / count_f).clamp(config.min_gate_ratio, config.max_gate_ratio);
        let mean_conf = (acc.confidence_sum / count_f).clamp(0.0, 1.0);
        let dominant_band = acc
            .band_weights
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .map(|(b, _)| b)
            .unwrap_or(SliceBandHint::FullBand);
        let velocity_offset = ((mean_norm_vel - 0.5) * 127.0).round().clamp(-127.0, 127.0) as i16;
        velocity_total += mean_norm_vel;
        steps.insert(
            step_index,
            GrooveStepSlot {
                step_index,
                bar_index: step_index / steps_per_bar,
                grid_tick: (step_index as u64).saturating_mul(ticks_per_step),
                timing_offset_ticks: mean_offset,
                timing_offset_ms: mean_offset_ms,
                normalized_velocity: mean_norm_vel,
                velocity_offset,
                gate_ratio: mean_gate,
                confidence: mean_conf,
                hit_count: acc.hit_count,
                dominant_band,
            },
        );
    }

    let mean_vel = if steps.is_empty() {
        0.0
    } else {
        velocity_total / steps.len() as f64
    };
    let mut accent_step_indices = BTreeSet::new();
    for (idx, slot) in &steps {
        if slot.normalized_velocity >= DEFAULT_ACCENT_FLOOR
            || slot.normalized_velocity >= mean_vel + DEFAULT_ACCENT_DELTA
        {
            accent_step_indices.insert(*idx);
        }
    }

    let estimated_swing_ratio = if config.swing_ratio > MIN_SWING_RATIO {
        config.swing_ratio
    } else {
        compute_swing_ratio_from_steps(&steps, config.grid, ticks_per_step)
    };

    let mut tags = BTreeSet::new();
    tags.insert("瞬态切片提取".to_owned());
    if estimated_swing_ratio > 0.54 {
        tags.insert("摇摆律动".to_owned());
    } else {
        tags.insert("直拍律动".to_owned());
    }

    let template = MidiGrooveTemplate {
        template_id: template_id.to_owned(),
        label: label.to_owned(),
        source_tempo_bpm: config.tempo_bpm,
        ppq: config.ppq,
        time_signature: config.time_signature,
        grid: config.grid,
        bar_count: config.bar_count,
        total_steps,
        swing_estimate_ratio: estimated_swing_ratio,
        accent_step_indices,
        steps,
        notes,
        tags,
    };
    template.validate()?;

    let report = GrooveExtractionReport {
        input_slice_count: slices.len(),
        filtered_low_confidence_count: filtered_low_confidence,
        filtered_low_peak_count: filtered_low_peak,
        merged_slice_count: merged_count,
        accepted_slice_count: merged.len(),
        out_of_range_clamped_count: out_of_range_clamped,
        active_steps: template.active_step_count(),
        total_steps: template.total_steps,
        estimated_swing_ratio,
        mean_abs_timing_offset_ms: template.mean_abs_offset_ms(),
    };

    Ok(GrooveTemplateExtractionResult { template, report })
}

pub fn apply_groove_template(
    template: &MidiGrooveTemplate,
    events: &[TargetMidiEvent],
    params: &GrooveApplyParams,
) -> Result<Vec<TargetMidiEvent>, GrooveSpecError> {
    template.validate()?;
    params.validate()?;
    if template.total_steps == 0 {
        return Err(GrooveSpecError::NumericOverflow {
            context: "律动模板总步数为零",
        });
    }

    let ticks_per_step = template.grid.ticks_per_step(template.ppq)?;
    let cycle_steps = template.total_steps;
    let swing_ratio = params
        .swing_override
        .unwrap_or(template.swing_estimate_ratio);
    let mut output = Vec::with_capacity(events.len());

    for (idx, event) in events.iter().enumerate() {
        if event.channel > MAX_MIDI_CHANNEL {
            return Err(GrooveSpecError::InvalidMidiChannel {
                channel: event.channel,
            });
        }
        if event.note > MAX_MIDI_NOTE {
            return Err(GrooveSpecError::InvalidMidiNote { note: event.note });
        }

        let nearest_step =
            ((event.start_tick as f64 / ticks_per_step as f64).round() as usize) % cycle_steps;
        let mut start_tick = event.start_tick as i64;
        let mut duration_ticks = event.duration_ticks.max(1);
        let mut velocity = i32::from(event.velocity.max(MIN_MIDI_VELOCITY));

        if let Some(slot) = template.steps.get(&nearest_step) {
            let timing_delta =
                (slot.timing_offset_ticks as f64 * params.timing_strength).round() as i64;
            start_tick += timing_delta;

            let target_vel = (slot.normalized_velocity * f64::from(MAX_MIDI_VELOCITY)).round();
            let blended_vel = f64::from(velocity) * (1.0 - params.velocity_strength)
                + target_vel * params.velocity_strength;
            velocity = blended_vel.round() as i32;

            let target_dur = slot.gate_ratio * ticks_per_step as f64;
            let blended_dur = duration_ticks as f64 * (1.0 - params.duration_strength)
                + target_dur * params.duration_strength;
            duration_ticks = (blended_dur.round() as u64).max(1);
        } else if nearest_step % 2 == 1 && template.grid.supports_swing() {
            let swing_shift = ((swing_ratio - MIN_SWING_RATIO)
                * (ticks_per_step.saturating_mul(2)) as f64)
                * params.timing_strength;
            start_tick += swing_shift.round() as i64;
        }

        if params.humanize_max_offset_ticks > 0 {
            let jitter = deterministic_jitter(
                params.seed,
                event.event_id.wrapping_add(idx as u64),
                params.humanize_max_offset_ticks,
            );
            start_tick += jitter;
        }

        output.push(TargetMidiEvent {
            event_id: event.event_id,
            channel: event.channel,
            note: event.note,
            start_tick: start_tick.max(0) as u64,
            duration_ticks,
            velocity: velocity.clamp(i32::from(MIN_MIDI_VELOCITY), i32::from(MAX_MIDI_VELOCITY))
                as u8,
        });
    }

    Ok(output)
}

pub fn blend_two_templates(
    first: &MidiGrooveTemplate,
    second: &MidiGrooveTemplate,
    weight_second: f64,
    new_id: &str,
    new_label: &str,
) -> Result<MidiGrooveTemplate, GrooveSpecError> {
    first.validate()?;
    second.validate()?;
    validate_template_id(new_id)?;
    validate_template_label(new_label)?;
    if !weight_second.is_finite() || !(0.0..=1.0).contains(&weight_second) {
        return Err(GrooveSpecError::InvalidBlendWeight {
            weight: weight_second,
        });
    }
    if first.grid != second.grid {
        return Err(GrooveSpecError::IncompatibleTemplates {
            reason: "量化网格精度不一致",
        });
    }
    if first.total_steps != second.total_steps {
        return Err(GrooveSpecError::IncompatibleTemplates {
            reason: "模板总步数不一致",
        });
    }
    if first.ppq != second.ppq {
        return Err(GrooveSpecError::IncompatibleTemplates {
            reason: "每四分音符刻度数不一致",
        });
    }

    let w1 = 1.0 - weight_second;
    let w2 = weight_second;
    let mut keys = BTreeSet::new();
    keys.extend(first.steps.keys().copied());
    keys.extend(second.steps.keys().copied());

    let mut steps = BTreeMap::new();
    let mut accent_step_indices = BTreeSet::new();
    for key in keys {
        let slot = match (first.steps.get(&key), second.steps.get(&key)) {
            (Some(a), Some(b)) => GrooveStepSlot {
                step_index: key,
                bar_index: a.bar_index,
                grid_tick: a.grid_tick,
                timing_offset_ticks: (a.timing_offset_ticks as f64 * w1
                    + b.timing_offset_ticks as f64 * w2)
                    .round() as i64,
                timing_offset_ms: a.timing_offset_ms * w1 + b.timing_offset_ms * w2,
                normalized_velocity: (a.normalized_velocity * w1 + b.normalized_velocity * w2)
                    .clamp(0.0, 1.0),
                velocity_offset: (f64::from(a.velocity_offset) * w1
                    + f64::from(b.velocity_offset) * w2)
                    .round()
                    .clamp(-127.0, 127.0) as i16,
                gate_ratio: a.gate_ratio * w1 + b.gate_ratio * w2,
                confidence: (a.confidence * w1 + b.confidence * w2).clamp(0.0, 1.0),
                hit_count: a.hit_count.saturating_add(b.hit_count),
                dominant_band: if w2 >= 0.5 {
                    b.dominant_band
                } else {
                    a.dominant_band
                },
            },
            (Some(a), None) => a.clone(),
            (None, Some(b)) => b.clone(),
            (None, None) => continue,
        };
        if slot.normalized_velocity >= DEFAULT_ACCENT_FLOOR {
            accent_step_indices.insert(key);
        }
        steps.insert(key, slot);
    }

    let mut tags = first.tags.clone();
    tags.extend(second.tags.iter().cloned());
    tags.insert("双模板融合".to_owned());

    let blended = MidiGrooveTemplate {
        template_id: new_id.to_owned(),
        label: new_label.to_owned(),
        source_tempo_bpm: first.source_tempo_bpm * w1 + second.source_tempo_bpm * w2,
        ppq: first.ppq,
        time_signature: first.time_signature,
        grid: first.grid,
        bar_count: first.bar_count,
        total_steps: first.total_steps,
        swing_estimate_ratio: (first.swing_estimate_ratio * w1 + second.swing_estimate_ratio * w2)
            .clamp(MIN_SWING_RATIO, MAX_SWING_RATIO),
        accent_step_indices,
        steps,
        notes: Vec::new(),
        tags,
    };
    blended.validate()?;
    Ok(blended)
}

fn deterministic_jitter(seed: u64, key: u64, max_abs: u32) -> i64 {
    let mut x = seed.wrapping_add(key.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    let span = u64::from(max_abs).saturating_mul(2).saturating_add(1);
    (x % span) as i64 - i64::from(max_abs)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), GrooveSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(GrooveSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_tempo(bpm: f64) -> Result<(), GrooveSpecError> {
    if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
        return Err(GrooveSpecError::InvalidTempo { bpm });
    }
    Ok(())
}

fn validate_ppq(ppq: u32) -> Result<(), GrooveSpecError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(GrooveSpecError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_unit_threshold(name: &'static str, value: f64) -> Result<(), GrooveSpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(GrooveSpecError::InvalidThreshold { name, value });
    }
    Ok(())
}

fn validate_strength(name: &'static str, factor: f64) -> Result<(), GrooveSpecError> {
    if !factor.is_finite() || !(0.0..=1.0).contains(&factor) {
        return Err(GrooveSpecError::InvalidStrengthFactor { name, factor });
    }
    Ok(())
}

fn validate_template_id(id: &str) -> Result<(), GrooveSpecError> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_TEMPLATE_ID_CHARS
        || trimmed.chars().any(char::is_whitespace)
    {
        return Err(GrooveSpecError::InvalidTemplateId);
    }
    Ok(())
}

fn validate_template_label(label: &str) -> Result<(), GrooveSpecError> {
    let trimmed = label.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_TEMPLATE_LABEL_CHARS {
        return Err(GrooveSpecError::InvalidTemplateLabel);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
