use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 192000;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 300.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 9600;
const MIN_SLICE_GAP_MS: f64 = 5.0;
const MAX_SLICE_GAP_MS: f64 = 2000.0;
const MAX_ZERO_CROSS_MS: f64 = 15.0;
const MAX_FADE_MS: f64 = 50.0;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_ALLOWED_SLICES: usize = 128;
const EPSILON_AMPLITUDE: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliceToSamplerError {
    EmptyAudioBuffer,
    InvalidSampleRate(u32),
    InvalidTempoBpm,
    InvalidPpq(u32),
    InvalidSensitivity,
    InvalidMinSliceGap,
    InvalidZeroCrossRadius,
    InvalidFadeDuration,
    InvalidEnergyWindow(usize),
    InvalidMaxSlices(usize),
    InvalidPadRange,
    InvalidQuantizeStrength,
    InvalidSwingRatio,
    InvalidMidiChannel(u8),
    InvalidVelocityBounds {
        floor: u8,
        ceiling: u8,
    },
    InvalidFixedVelocity(u8),
    NonFiniteSample(usize),
    PadOverflow {
        slice_count: usize,
        pad_capacity: usize,
    },
    CustomLayoutEmpty,
    DuplicatePadNote(u8),
    DuplicateSliceId(u64),
    SliceRangeInvalid {
        index: usize,
    },
    UnknownSliceId(u64),
    EmptySlicesForKit,
    InvalidKitName,
    InvalidKitOffset,
}

impl fmt::Display for SliceToSamplerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAudioBuffer => write!(f, "音频缓冲区为空，无法执行瞬态切片"),
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率 {rate} 超出允许范围（8000 至 192000 赫兹）")
            }
            Self::InvalidTempoBpm => {
                write!(f, "速度参数无效，必须为 20.0 至 300.0 之间的有限数值")
            }
            Self::InvalidPpq(ppq) => {
                write!(f, "每四分音符刻度数 {ppq} 超出允许范围（24 至 9600）")
            }
            Self::InvalidSensitivity => {
                write!(f, "瞬态敏感度无效，必须为 0.0 至 1.0 之间的有限数值")
            }
            Self::InvalidMinSliceGap => {
                write!(
                    f,
                    "最小切片间隔无效，必须为 5.0 至 2000.0 毫秒之间的有限数值"
                )
            }
            Self::InvalidZeroCrossRadius => {
                write!(
                    f,
                    "零交点搜索半径无效，必须为 0.0 至 15.0 毫秒之间的有限数值"
                )
            }
            Self::InvalidFadeDuration => {
                write!(
                    f,
                    "微淡入淡出参数无效，时长须在 0.0 至 50.0 毫秒之间且占比合理"
                )
            }
            Self::InvalidEnergyWindow(size) => {
                write!(f, "能量分析窗口长度 {size} 无效，必须为 8 至 4096 帧")
            }
            Self::InvalidMaxSlices(limit) => {
                write!(f, "最大切片数量 {limit} 无效，必须为 1 至 128")
            }
            Self::InvalidPadRange => write!(f, "打击垫起始键位或映射范围超出 MIDI 0 至 127"),
            Self::InvalidQuantizeStrength => {
                write!(f, "量化强度无效，必须为 0.0 至 1.0 之间的有限数值")
            }
            Self::InvalidSwingRatio => {
                write!(f, "摇摆比例无效，必须为 0.5 至 0.75 之间的有限数值")
            }
            Self::InvalidMidiChannel(ch) => {
                write!(f, "MIDI 通道编号 {ch} 无效，允许范围为 0 至 15")
            }
            Self::InvalidVelocityBounds { floor, ceiling } => {
                write!(
                    f,
                    "力度范围无效（下限 {floor}，上限 {ceiling}），须满足 1 <= 下限 <= 上限 <= 127"
                )
            }
            Self::InvalidFixedVelocity(vel) => {
                write!(f, "固定力度值 {vel} 无效，允许范围为 1 至 127")
            }
            Self::NonFiniteSample(idx) => {
                write!(f, "音频缓冲区索引 {idx} 包含非有限采样值")
            }
            Self::PadOverflow {
                slice_count,
                pad_capacity,
            } => write!(
                f,
                "切片数量 {slice_count} 超出采样器打击垫可用容量 {pad_capacity}"
            ),
            Self::CustomLayoutEmpty => write!(f, "自定义打击垫键位表不能为空"),
            Self::DuplicatePadNote(note) => {
                write!(f, "打击垫键位映射存在重复 MIDI 音高：{note}")
            }
            Self::DuplicateSliceId(id) => {
                write!(f, "切片标识存在重复：{id}")
            }
            Self::SliceRangeInvalid { index } => {
                write!(f, "第 {index} 个切片的起止帧区间无效或未保持单调递增")
            }
            Self::UnknownSliceId(id) => {
                write!(f, "找不到指定的切片标识：{id}")
            }
            Self::EmptySlicesForKit => write!(f, "切片列表为空，无法构建采样器打击垫组"),
            Self::InvalidKitName => write!(f, "采样器套鼓名称不能为空或仅包含空白字符"),
            Self::InvalidKitOffset => write!(f, "重映射起始键位后存在打击垫越界，无法完成平移"),
        }
    }
}

impl std::error::Error for SliceToSamplerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZeroCrossPolicy {
    Disabled,
    #[default]
    Nearest,
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeCurveKind {
    Linear,
    #[default]
    EqualPower,
    SCurve,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PadPlaybackMode {
    #[default]
    OneShot,
    Gate,
    ChokeGroup(u8),
    LoopForward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PadOverflowPolicy {
    #[default]
    Error,
    TruncateToCapacity,
    MergeTailIntoLastPad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PadMappingLayout {
    Chromatic { root_note: u8 },
    GmDrumRow { root_note: u8 },
    WhiteKeysOnly { root_note: u8 },
    CustomTable(Vec<u8>),
}

impl Default for PadMappingLayout {
    fn default() -> Self {
        Self::Chromatic { root_note: 36 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VelocityMapCurve {
    #[default]
    Linear,
    Soft,
    Hard,
    Fixed(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantizeGrid {
    Off,
    Quarter,
    Eighth,
    #[default]
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGrid {
    pub fn step_ticks(self, ppq: u32) -> Option<u64> {
        let p = u64::from(ppq);
        match self {
            Self::Off => None,
            Self::Quarter => Some(p.max(1)),
            Self::Eighth => Some((p / 2).max(1)),
            Self::Sixteenth => Some((p / 4).max(1)),
            Self::ThirtySecond => Some((p / 8).max(1)),
            Self::EighthTriplet => Some((p / 3).max(1)),
            Self::SixteenthTriplet => Some((p / 6).max(1)),
        }
    }

    pub fn is_swing_capable(self) -> bool {
        matches!(self, Self::Eighth | Self::Sixteenth)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientSliceConfig {
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub ppq: u32,
    pub sensitivity: f64,
    pub min_slice_gap_ms: f64,
    pub energy_window_frames: usize,
    pub energy_floor_db: f64,
    pub zero_cross_policy: ZeroCrossPolicy,
    pub zero_cross_search_ms: f64,
    pub max_slices: usize,
    pub include_leading_region: bool,
}

impl Default for TransientSliceConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000,
            tempo_bpm: 120.0,
            ppq: 480,
            sensitivity: 0.55,
            min_slice_gap_ms: 45.0,
            energy_window_frames: 64,
            energy_floor_db: -54.0,
            zero_cross_policy: ZeroCrossPolicy::Nearest,
            zero_cross_search_ms: 3.0,
            max_slices: 64,
            include_leading_region: true,
        }
    }
}

impl TransientSliceConfig {
    pub fn drums_tight(sample_rate_hz: u32, tempo_bpm: f64) -> Self {
        Self {
            sample_rate_hz,
            tempo_bpm,
            ppq: 480,
            sensitivity: 0.65,
            min_slice_gap_ms: 35.0,
            energy_window_frames: 48,
            energy_floor_db: -52.0,
            zero_cross_policy: ZeroCrossPolicy::Rising,
            zero_cross_search_ms: 2.5,
            max_slices: 64,
            include_leading_region: true,
        }
    }

    pub fn percussion_balanced(sample_rate_hz: u32, tempo_bpm: f64) -> Self {
        Self {
            sample_rate_hz,
            tempo_bpm,
            ppq: 480,
            sensitivity: 0.55,
            min_slice_gap_ms: 55.0,
            energy_window_frames: 80,
            energy_floor_db: -56.0,
            zero_cross_policy: ZeroCrossPolicy::Nearest,
            zero_cross_search_ms: 3.5,
            max_slices: 64,
            include_leading_region: true,
        }
    }

    pub fn vocal_syllables(sample_rate_hz: u32, tempo_bpm: f64) -> Self {
        Self {
            sample_rate_hz,
            tempo_bpm,
            ppq: 480,
            sensitivity: 0.45,
            min_slice_gap_ms: 90.0,
            energy_window_frames: 128,
            energy_floor_db: -50.0,
            zero_cross_policy: ZeroCrossPolicy::Nearest,
            zero_cross_search_ms: 5.0,
            max_slices: 48,
            include_leading_region: true,
        }
    }

    pub fn validate(&self) -> Result<(), SliceToSamplerError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(SliceToSamplerError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(SliceToSamplerError::InvalidTempoBpm);
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(SliceToSamplerError::InvalidPpq(self.ppq));
        }
        if !self.sensitivity.is_finite() || self.sensitivity < 0.0 || self.sensitivity > 1.0 {
            return Err(SliceToSamplerError::InvalidSensitivity);
        }
        if !self.min_slice_gap_ms.is_finite()
            || self.min_slice_gap_ms < MIN_SLICE_GAP_MS
            || self.min_slice_gap_ms > MAX_SLICE_GAP_MS
        {
            return Err(SliceToSamplerError::InvalidMinSliceGap);
        }
        if self.energy_window_frames < 8 || self.energy_window_frames > 4096 {
            return Err(SliceToSamplerError::InvalidEnergyWindow(
                self.energy_window_frames,
            ));
        }
        if !self.energy_floor_db.is_finite()
            || self.energy_floor_db < -120.0
            || self.energy_floor_db > 0.0
        {
            return Err(SliceToSamplerError::InvalidSensitivity);
        }
        if !self.zero_cross_search_ms.is_finite()
            || self.zero_cross_search_ms < 0.0
            || self.zero_cross_search_ms > MAX_ZERO_CROSS_MS
        {
            return Err(SliceToSamplerError::InvalidZeroCrossRadius);
        }
        if self.max_slices == 0 || self.max_slices > MAX_ALLOWED_SLICES {
            return Err(SliceToSamplerError::InvalidMaxSlices(self.max_slices));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicroFadeSpec {
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub max_slice_ratio: f64,
    pub curve: FadeCurveKind,
    pub protect_attack_transient: bool,
}

impl Default for MicroFadeSpec {
    fn default() -> Self {
        Self {
            fade_in_ms: 0.8,
            fade_out_ms: 3.5,
            max_slice_ratio: 0.25,
            curve: FadeCurveKind::EqualPower,
            protect_attack_transient: true,
        }
    }
}

impl MicroFadeSpec {
    pub fn validate(&self) -> Result<(), SliceToSamplerError> {
        if !self.fade_in_ms.is_finite()
            || self.fade_in_ms < 0.0
            || self.fade_in_ms > MAX_FADE_MS
            || !self.fade_out_ms.is_finite()
            || self.fade_out_ms < 0.0
            || self.fade_out_ms > MAX_FADE_MS
            || !self.max_slice_ratio.is_finite()
            || self.max_slice_ratio <= 0.0
            || self.max_slice_ratio > 0.49
        {
            return Err(SliceToSamplerError::InvalidFadeDuration);
        }
        Ok(())
    }

    pub fn plan_for_slice(&self, sample_rate_hz: u32, slice_frames: usize) -> MicroFadePlan {
        if slice_frames <= 1 {
            return MicroFadePlan {
                fade_in_frames: 0,
                fade_out_frames: 0,
                curve: self.curve,
                clamped_by_length: false,
            };
        }
        let max_each = ((slice_frames as f64) * self.max_slice_ratio).floor() as usize;
        let max_each = max_each.min(slice_frames / 2);
        let effective_in_ms = if self.protect_attack_transient {
            self.fade_in_ms.min(1.5)
        } else {
            self.fade_in_ms
        };
        let desired_in = ms_to_frames(effective_in_ms, sample_rate_hz);
        let desired_out = ms_to_frames(self.fade_out_ms, sample_rate_hz);
        let fade_in_frames = desired_in.min(max_each);
        let fade_out_frames = desired_out.min(max_each);
        let clamped_by_length = fade_in_frames < desired_in || fade_out_frames < desired_out;
        MicroFadePlan {
            fade_in_frames,
            fade_out_frames,
            curve: self.curve,
            clamped_by_length,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MicroFadePlan {
    pub fade_in_frames: usize,
    pub fade_out_frames: usize,
    pub curve: FadeCurveKind,
    pub clamped_by_length: bool,
}

impl MicroFadePlan {
    pub fn eval_gain(&self, local_frame: usize, slice_frames: usize) -> f64 {
        if slice_frames == 0 || local_frame >= slice_frames {
            return 0.0;
        }
        let mut gain = 1.0_f64;
        if self.fade_in_frames > 0 && local_frame < self.fade_in_frames {
            let t = if self.fade_in_frames == 1 {
                0.0
            } else {
                (local_frame as f64) / ((self.fade_in_frames - 1) as f64)
            };
            gain *= eval_fade_curve(self.curve, t.clamp(0.0, 1.0));
        }
        if self.fade_out_frames > 0 {
            let rem = slice_frames.saturating_sub(1).saturating_sub(local_frame);
            if rem < self.fade_out_frames {
                let t = if self.fade_out_frames == 1 {
                    0.0
                } else {
                    (rem as f64) / ((self.fade_out_frames - 1) as f64)
                };
                gain *= eval_fade_curve(self.curve, t.clamp(0.0, 1.0));
            }
        }
        gain.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectedTransient {
    pub raw_frame: usize,
    pub aligned_frame: usize,
    pub zero_cross_delta_frames: isize,
    pub zero_cross_found: bool,
    pub onset_strength: f64,
    pub local_peak_abs: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientSliceRegion {
    pub slice_id: u64,
    pub index: usize,
    pub start_frame: usize,
    pub end_frame: usize,
    pub frame_len: usize,
    pub duration_ms: f64,
    pub peak_abs: f64,
    pub rms_linear: f64,
    pub rms_db: f64,
    pub onset_strength: f64,
    pub attack_sharpness: f64,
    pub zero_cross_delta_frames: isize,
    pub zero_cross_found: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SamplerPadConfig {
    pub kit_name_zh: String,
    pub layout: PadMappingLayout,
    pub overflow_policy: PadOverflowPolicy,
    pub default_playback_mode: PadPlaybackMode,
    pub auto_choke_group_for_short_tails: Option<u8>,
    pub short_tail_threshold_ms: f64,
    pub fade_spec: MicroFadeSpec,
    pub velocity_floor: u8,
    pub velocity_ceiling: u8,
}

impl Default for SamplerPadConfig {
    fn default() -> Self {
        Self {
            kit_name_zh: String::from("瞬态切片打击垫组"),
            layout: PadMappingLayout::Chromatic { root_note: 36 },
            overflow_policy: PadOverflowPolicy::Error,
            default_playback_mode: PadPlaybackMode::OneShot,
            auto_choke_group_for_short_tails: None,
            short_tail_threshold_ms: 180.0,
            fade_spec: MicroFadeSpec::default(),
            velocity_floor: 24,
            velocity_ceiling: 127,
        }
    }
}

impl SamplerPadConfig {
    pub fn validate(&self) -> Result<(), SliceToSamplerError> {
        if self.kit_name_zh.trim().is_empty() {
            return Err(SliceToSamplerError::InvalidKitName);
        }
        self.fade_spec.validate()?;
        if self.velocity_floor == 0
            || self.velocity_ceiling > MAX_MIDI_NOTE
            || self.velocity_floor > self.velocity_ceiling
        {
            return Err(SliceToSamplerError::InvalidVelocityBounds {
                floor: self.velocity_floor,
                ceiling: self.velocity_ceiling,
            });
        }
        match &self.layout {
            PadMappingLayout::Chromatic { root_note }
            | PadMappingLayout::GmDrumRow { root_note }
            | PadMappingLayout::WhiteKeysOnly { root_note } => {
                if *root_note > MAX_MIDI_NOTE {
                    return Err(SliceToSamplerError::InvalidPadRange);
                }
            }
            PadMappingLayout::CustomTable(table) => {
                if table.is_empty() {
                    return Err(SliceToSamplerError::CustomLayoutEmpty);
                }
                let mut seen = BTreeSet::new();
                for &note in table {
                    if note > MAX_MIDI_NOTE {
                        return Err(SliceToSamplerError::InvalidPadRange);
                    }
                    if !seen.insert(note) {
                        return Err(SliceToSamplerError::DuplicatePadNote(note));
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SamplerPadEntry {
    pub pad_index: usize,
    pub midi_note: u8,
    pub slice_id: u64,
    pub label_zh: String,
    pub start_frame: usize,
    pub end_frame: usize,
    pub frame_len: usize,
    pub playback_mode: PadPlaybackMode,
    pub choke_group: Option<u8>,
    pub fade_plan: MicroFadePlan,
    pub velocity_floor: u8,
    pub velocity_ceiling: u8,
    pub gain_db: f64,
    pub pan: f64,
    pub peak_abs: f64,
    pub onset_strength: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SamplerKitSpec {
    pub name_zh: String,
    pub sample_rate_hz: u32,
    pub source_total_frames: usize,
    pub layout: PadMappingLayout,
    pub pads: BTreeMap<u8, SamplerPadEntry>,
    pub slice_to_note: BTreeMap<u64, u8>,
    pub choke_groups: BTreeMap<u8, BTreeSet<u8>>,
    pub merged_tail_slice_ids: Vec<u64>,
    pub truncated_slice_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiGrooveConfig {
    pub midi_channel: u8,
    pub quantize_grid: QuantizeGrid,
    pub quantize_strength: f64,
    pub swing_ratio: f64,
    pub velocity_curve: VelocityMapCurve,
    pub base_velocity: u8,
    pub velocity_floor: u8,
    pub velocity_ceiling: u8,
    pub preserve_gate_length: bool,
    pub min_note_ticks: u64,
    pub avoid_same_note_overlap: bool,
}

impl Default for MidiGrooveConfig {
    fn default() -> Self {
        Self {
            midi_channel: 9,
            quantize_grid: QuantizeGrid::Sixteenth,
            quantize_strength: 0.0,
            swing_ratio: 0.5,
            velocity_curve: VelocityMapCurve::Linear,
            base_velocity: 100,
            velocity_floor: 28,
            velocity_ceiling: 127,
            preserve_gate_length: true,
            min_note_ticks: 30,
            avoid_same_note_overlap: true,
        }
    }
}

impl MidiGrooveConfig {
    pub fn validate(&self) -> Result<(), SliceToSamplerError> {
        if self.midi_channel > MAX_MIDI_CHANNEL {
            return Err(SliceToSamplerError::InvalidMidiChannel(self.midi_channel));
        }
        if !self.quantize_strength.is_finite()
            || self.quantize_strength < 0.0
            || self.quantize_strength > 1.0
        {
            return Err(SliceToSamplerError::InvalidQuantizeStrength);
        }
        if !self.swing_ratio.is_finite() || self.swing_ratio < 0.5 || self.swing_ratio > 0.75 {
            return Err(SliceToSamplerError::InvalidSwingRatio);
        }
        if self.velocity_floor == 0
            || self.velocity_ceiling > MAX_MIDI_NOTE
            || self.velocity_floor > self.velocity_ceiling
        {
            return Err(SliceToSamplerError::InvalidVelocityBounds {
                floor: self.velocity_floor,
                ceiling: self.velocity_ceiling,
            });
        }
        if let VelocityMapCurve::Fixed(vel) = self.velocity_curve
            && (vel == 0 || vel > MAX_MIDI_NOTE)
        {
            return Err(SliceToSamplerError::InvalidFixedVelocity(vel));
        }
        if self.base_velocity == 0 || self.base_velocity > MAX_MIDI_NOTE {
            return Err(SliceToSamplerError::InvalidFixedVelocity(
                self.base_velocity,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub event_index: usize,
    pub slice_id: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub raw_start_tick: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub timing_offset_ticks: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiGrooveSequence {
    pub tempo_bpm: f64,
    pub ppq: u32,
    pub channel: u8,
    pub total_ticks: u64,
    pub events: Vec<MidiNoteEvent>,
    pub groove_offsets_by_step: BTreeMap<u32, i64>,
    pub overlap_trimmed_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceToSamplerRequest {
    pub slice_config: TransientSliceConfig,
    pub pad_config: SamplerPadConfig,
    pub midi_config: MidiGrooveConfig,
}

impl Default for SliceToSamplerRequest {
    fn default() -> Self {
        Self {
            slice_config: TransientSliceConfig::default(),
            pad_config: SamplerPadConfig::default(),
            midi_config: MidiGrooveConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceToSamplerSummary {
    pub transient_count: usize,
    pub slice_count: usize,
    pub mapped_pad_count: usize,
    pub midi_event_count: usize,
    pub zero_cross_aligned_count: usize,
    pub fade_clamped_count: usize,
    pub merged_tail_count: usize,
    pub truncated_slice_count: usize,
    pub overlap_trimmed_count: usize,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceToSamplerPlan {
    pub transients: Vec<DetectedTransient>,
    pub slices: Vec<TransientSliceRegion>,
    pub kit: SamplerKitSpec,
    pub groove: MidiGrooveSequence,
    pub summary: SliceToSamplerSummary,
}

pub fn align_to_zero_crossing(
    samples: &[f32],
    target_frame: usize,
    search_radius_frames: usize,
    policy: ZeroCrossPolicy,
    min_bound: usize,
    max_bound: usize,
) -> (usize, bool) {
    if samples.len() < 2 || policy == ZeroCrossPolicy::Disabled || search_radius_frames == 0 {
        return (target_frame.clamp(min_bound, max_bound), false);
    }
    let upper_limit = max_bound.min(samples.len() - 1);
    let lower_limit = min_bound.min(upper_limit);
    let clamped_target = target_frame.clamp(lower_limit, upper_limit);
    let start = clamped_target
        .saturating_sub(search_radius_frames)
        .max(lower_limit);
    let end = clamped_target
        .saturating_add(search_radius_frames)
        .min(upper_limit);

    let mut best_frame: Option<usize> = None;
    let mut best_dist = usize::MAX;
    if start < end {
        for idx in (start + 1)..=end {
            let prev = samples[idx - 1];
            let curr = samples[idx];
            let matched = match policy {
                ZeroCrossPolicy::Disabled => false,
                ZeroCrossPolicy::Nearest => {
                    (prev <= 0.0 && curr >= 0.0 && (prev < 0.0 || curr > 0.0))
                        || (prev >= 0.0 && curr <= 0.0 && (prev > 0.0 || curr < 0.0))
                }
                ZeroCrossPolicy::Rising => prev <= 0.0 && curr > 0.0,
                ZeroCrossPolicy::Falling => prev >= 0.0 && curr < 0.0,
            };
            if !matched {
                continue;
            }
            let dist = idx.abs_diff(clamped_target);
            if dist < best_dist || (dist == best_dist && Some(idx) < best_frame) {
                best_dist = dist;
                best_frame = Some(idx);
            }
        }
    }

    match best_frame {
        Some(frame) => (frame, true),
        None => (clamped_target, false),
    }
}

pub fn detect_transients(
    samples: &[f32],
    config: &TransientSliceConfig,
) -> Result<Vec<DetectedTransient>, SliceToSamplerError> {
    config.validate()?;
    validate_audio_samples(samples)?;

    let len = samples.len();
    let window = config.energy_window_frames.min(len);
    let hop = (window / 4).max(1);
    let min_gap_frames = ms_to_frames(config.min_slice_gap_ms, config.sample_rate_hz).max(1);
    let search_radius = ms_to_frames(config.zero_cross_search_ms, config.sample_rate_hz);
    let floor_linear = db_to_linear(config.energy_floor_db);

    let mut frame_positions = Vec::new();
    let mut flux_values = Vec::new();
    let mut peak_values = Vec::new();
    let mut prev_energy = 0.0_f64;

    let mut pos = 0_usize;
    while pos < len {
        let end = (pos + window).min(len);
        let mut sum_sq = 0.0_f64;
        let mut local_peak = 0.0_f64;
        for i in pos..end {
            let s = f64::from(samples[i]);
            let abs_s = s.abs();
            if abs_s > local_peak {
                local_peak = abs_s;
            }
            let diff = if i > 0 {
                (s - f64::from(samples[i - 1])).abs()
            } else {
                abs_s
            };
            let weighted = s * s + 0.35 * diff * diff;
            sum_sq += weighted;
        }
        let energy = (sum_sq / ((end - pos) as f64)).sqrt();
        let flux = (energy - prev_energy).max(0.0);
        prev_energy = energy;

        frame_positions.push(pos);
        flux_values.push(flux);
        peak_values.push(local_peak);

        if end == len {
            break;
        }
        pos += hop;
    }

    let max_flux = flux_values
        .iter()
        .copied()
        .fold(0.0_f64, |acc, v| acc.max(v));
    if max_flux <= EPSILON_AMPLITUDE {
        return Ok(Vec::new());
    }

    let mean_flux = flux_values.iter().sum::<f64>() / (flux_values.len() as f64);
    let threshold_scale = 2.6 - 2.15 * config.sensitivity;
    let abs_threshold = (mean_flux * threshold_scale)
        .max(max_flux * (0.35 - 0.28 * config.sensitivity))
        .max(floor_linear * 0.5);

    let mut raw_candidates = Vec::new();
    let count = flux_values.len();
    for i in 0..count {
        let flux = flux_values[i];
        if flux < abs_threshold || peak_values[i] < floor_linear {
            continue;
        }
        let prev_f = if i > 0 { flux_values[i - 1] } else { 0.0 };
        let next_f = if i + 1 < count {
            flux_values[i + 1]
        } else {
            0.0
        };
        if flux < prev_f || flux < next_f {
            continue;
        }
        let block_start = frame_positions[i];
        let block_end = (block_start + window).min(len);
        let refined_frame = refine_onset_frame(samples, block_start, block_end, floor_linear);
        let strength = (flux / max_flux).clamp(0.0, 1.0);
        raw_candidates.push((refined_frame, strength, peak_values[i]));
    }

    let mut filtered: Vec<(usize, f64, f64)> = Vec::new();
    for cand in raw_candidates {
        if let Some(last) = filtered.last_mut()
            && cand.0.saturating_sub(last.0) < min_gap_frames
        {
            if cand.1 > last.1 {
                *last = cand;
            }
            continue;
        }
        filtered.push(cand);
    }

    if filtered.len() > config.max_slices {
        filtered.truncate(config.max_slices);
    }

    let mut results = Vec::with_capacity(filtered.len());
    let mut prev_aligned = 0_usize;
    for (idx, (raw_frame, onset_strength, local_peak_abs)) in filtered.into_iter().enumerate() {
        let min_bound = if idx == 0 {
            0
        } else {
            prev_aligned.saturating_add(1).min(len - 1)
        };
        let (aligned_frame, zero_cross_found) = align_to_zero_crossing(
            samples,
            raw_frame,
            search_radius,
            config.zero_cross_policy,
            min_bound,
            len - 1,
        );
        let delta = (aligned_frame as isize) - (raw_frame as isize);
        prev_aligned = aligned_frame;
        results.push(DetectedTransient {
            raw_frame,
            aligned_frame,
            zero_cross_delta_frames: delta,
            zero_cross_found,
            onset_strength,
            local_peak_abs,
        });
    }

    Ok(results)
}

pub fn slice_audio_buffer(
    samples: &[f32],
    config: &TransientSliceConfig,
) -> Result<(Vec<DetectedTransient>, Vec<TransientSliceRegion>), SliceToSamplerError> {
    let transients = detect_transients(samples, config)?;
    let len = samples.len();
    let mut boundaries: Vec<(usize, Option<&DetectedTransient>)> = Vec::new();

    if transients.is_empty() {
        boundaries.push((0, None));
    } else {
        if config.include_leading_region && transients[0].aligned_frame > 0 {
            boundaries.push((0, None));
        }
        for tr in &transients {
            if let Some((last_pos, _)) = boundaries.last()
                && tr.aligned_frame <= *last_pos
            {
                continue;
            }
            boundaries.push((tr.aligned_frame, Some(tr)));
        }
    }

    if boundaries.len() > config.max_slices {
        boundaries.truncate(config.max_slices);
    }

    let mut slices = Vec::with_capacity(boundaries.len());
    for (idx, (start_frame, maybe_tr)) in boundaries.iter().enumerate() {
        let end_frame = if idx + 1 < boundaries.len() {
            boundaries[idx + 1].0
        } else {
            len
        };
        if end_frame <= *start_frame {
            continue;
        }
        let region_slice = &samples[*start_frame..end_frame];
        let (peak_abs, rms_linear) = measure_region_levels(region_slice);
        let rms_db = linear_to_db(rms_linear);
        let attack_sharpness = if rms_linear > EPSILON_AMPLITUDE {
            (peak_abs / rms_linear).clamp(1.0, 32.0)
        } else {
            1.0
        };
        let frame_len = end_frame - *start_frame;
        let duration_ms = frames_to_ms(frame_len, config.sample_rate_hz);
        let (onset_strength, zero_cross_delta_frames, zero_cross_found) = match maybe_tr {
            Some(tr) => (
                tr.onset_strength,
                tr.zero_cross_delta_frames,
                tr.zero_cross_found,
            ),
            None => ((peak_abs / 1.0).clamp(0.0, 1.0), 0, *start_frame == 0),
        };
        slices.push(TransientSliceRegion {
            slice_id: (idx as u64) + 1,
            index: idx,
            start_frame: *start_frame,
            end_frame,
            frame_len,
            duration_ms,
            peak_abs,
            rms_linear,
            rms_db,
            onset_strength,
            attack_sharpness,
            zero_cross_delta_frames,
            zero_cross_found,
        });
    }

    Ok((transients, slices))
}

pub fn apply_micro_fades(samples: &[f32], fade_plan: &MicroFadePlan) -> Vec<f32> {
    let len = samples.len();
    let mut out = Vec::with_capacity(len);
    for (i, &s) in samples.iter().enumerate() {
        let g = fade_plan.eval_gain(i, len);
        out.push(((f64::from(s)) * g) as f32);
    }
    out
}

pub fn build_sampler_kit(
    slices: &[TransientSliceRegion],
    sample_rate_hz: u32,
    source_total_frames: usize,
    config: &SamplerPadConfig,
) -> Result<SamplerKitSpec, SliceToSamplerError> {
    config.validate()?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SliceToSamplerError::InvalidSampleRate(sample_rate_hz));
    }
    if slices.is_empty() {
        return Err(SliceToSamplerError::EmptySlicesForKit);
    }

    let mut seen_ids = BTreeSet::new();
    let mut prev_end = 0_usize;
    for (idx, slice) in slices.iter().enumerate() {
        if !seen_ids.insert(slice.slice_id) {
            return Err(SliceToSamplerError::DuplicateSliceId(slice.slice_id));
        }
        if slice.end_frame <= slice.start_frame
            || slice.end_frame > source_total_frames
            || (idx > 0 && slice.start_frame < prev_end)
        {
            return Err(SliceToSamplerError::SliceRangeInvalid { index: idx });
        }
        prev_end = slice.end_frame;
    }

    let candidate_notes = generate_pad_notes(&config.layout, slices.len());
    let pad_capacity = candidate_notes.len();
    let mut effective_count = slices.len();
    let mut merged_tail_slice_ids = Vec::new();
    let mut truncated_slice_count = 0_usize;

    if slices.len() > pad_capacity {
        match config.overflow_policy {
            PadOverflowPolicy::Error => {
                return Err(SliceToSamplerError::PadOverflow {
                    slice_count: slices.len(),
                    pad_capacity,
                });
            }
            PadOverflowPolicy::TruncateToCapacity => {
                truncated_slice_count = slices.len() - pad_capacity;
                effective_count = pad_capacity;
            }
            PadOverflowPolicy::MergeTailIntoLastPad => {
                effective_count = pad_capacity;
                for slice in &slices[pad_capacity..] {
                    merged_tail_slice_ids.push(slice.slice_id);
                }
            }
        }
    }

    let mut pads = BTreeMap::new();
    let mut slice_to_note = BTreeMap::new();
    let mut choke_groups: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();

    for idx in 0..effective_count {
        let slice = &slices[idx];
        let midi_note = candidate_notes[idx];
        let is_merged_last = idx + 1 == effective_count && !merged_tail_slice_ids.is_empty();
        let end_frame = if is_merged_last {
            slices[slices.len() - 1].end_frame
        } else {
            slice.end_frame
        };
        let frame_len = end_frame - slice.start_frame;
        let duration_ms = frames_to_ms(frame_len, sample_rate_hz);

        let (playback_mode, choke_group) = match config.default_playback_mode {
            PadPlaybackMode::ChokeGroup(group) => (PadPlaybackMode::ChokeGroup(group), Some(group)),
            other => match config.auto_choke_group_for_short_tails {
                Some(group) if duration_ms <= config.short_tail_threshold_ms => {
                    (PadPlaybackMode::ChokeGroup(group), Some(group))
                }
                _ => (other, None),
            },
        };
        if let Some(group) = choke_group {
            choke_groups.entry(group).or_default().insert(midi_note);
        }

        let fade_plan = config.fade_spec.plan_for_slice(sample_rate_hz, frame_len);
        let entry = SamplerPadEntry {
            pad_index: idx,
            midi_note,
            slice_id: slice.slice_id,
            label_zh: format!("切片 {:02}（{}）", idx + 1, midi_note_name(midi_note)),
            start_frame: slice.start_frame,
            end_frame,
            frame_len,
            playback_mode,
            choke_group,
            fade_plan,
            velocity_floor: config.velocity_floor,
            velocity_ceiling: config.velocity_ceiling,
            gain_db: 0.0,
            pan: 0.0,
            peak_abs: slice.peak_abs,
            onset_strength: slice.onset_strength,
        };

        pads.insert(midi_note, entry);
        slice_to_note.insert(slice.slice_id, midi_note);
    }

    Ok(SamplerKitSpec {
        name_zh: config.kit_name_zh.clone(),
        sample_rate_hz,
        source_total_frames,
        layout: config.layout.clone(),
        pads,
        slice_to_note,
        choke_groups,
        merged_tail_slice_ids,
        truncated_slice_count,
    })
}

pub fn build_midi_groove(
    slices: &[TransientSliceRegion],
    kit: &SamplerKitSpec,
    slice_config: &TransientSliceConfig,
    midi_config: &MidiGrooveConfig,
) -> Result<MidiGrooveSequence, SliceToSamplerError> {
    slice_config.validate()?;
    midi_config.validate()?;

    let mut events = Vec::new();
    let mut groove_offsets_by_step = BTreeMap::new();
    let grid_step = midi_config.quantize_grid.step_ticks(slice_config.ppq);

    for slice in slices {
        let Some(&note) = kit.slice_to_note.get(&slice.slice_id) else {
            continue;
        };
        let raw_start_tick = frames_to_ticks(
            slice.start_frame,
            slice_config.sample_rate_hz,
            slice_config.tempo_bpm,
            slice_config.ppq,
        );
        let raw_end_tick = frames_to_ticks(
            slice.end_frame,
            slice_config.sample_rate_hz,
            slice_config.tempo_bpm,
            slice_config.ppq,
        );

        let (start_tick, timing_offset_ticks) = match grid_step {
            Some(step) if midi_config.quantize_strength > 0.0 => {
                let nearest_index = (raw_start_tick + step / 2) / step;
                let mut target_tick = nearest_index.saturating_mul(step);
                if midi_config.quantize_grid.is_swing_capable()
                    && midi_config.swing_ratio > 0.5
                    && nearest_index % 2 == 1
                {
                    let swing_shift =
                        ((step as f64) * 2.0 * (midi_config.swing_ratio - 0.5)).round() as u64;
                    target_tick = target_tick.saturating_add(swing_shift);
                }
                let blended = ((raw_start_tick as f64)
                    + ((target_tick as f64) - (raw_start_tick as f64))
                        * midi_config.quantize_strength)
                    .round()
                    .max(0.0) as u64;
                let offset = (raw_start_tick as i64).saturating_sub(target_tick as i64);
                groove_offsets_by_step.insert(nearest_index as u32, offset);
                (blended, offset)
            }
            _ => (raw_start_tick, 0),
        };

        let raw_duration = raw_end_tick.saturating_sub(raw_start_tick);
        let min_dur = midi_config.min_note_ticks.max(1);
        let duration_ticks = if midi_config.preserve_gate_length {
            raw_duration.max(min_dur)
        } else {
            min_dur
        };

        let velocity = map_velocity(
            slice.onset_strength,
            midi_config.velocity_curve,
            midi_config.base_velocity,
            midi_config.velocity_floor,
            midi_config.velocity_ceiling,
        );

        events.push(MidiNoteEvent {
            event_index: events.len(),
            slice_id: slice.slice_id,
            channel: midi_config.midi_channel,
            note,
            velocity,
            raw_start_tick,
            start_tick,
            duration_ticks,
            timing_offset_ticks,
        });
    }

    events.sort_by_key(|ev| (ev.start_tick, ev.note, ev.slice_id));
    for (idx, ev) in events.iter_mut().enumerate() {
        ev.event_index = idx;
    }

    let mut overlap_trimmed_count = 0_usize;
    if midi_config.avoid_same_note_overlap {
        let mut last_by_note: BTreeMap<u8, usize> = BTreeMap::new();
        for idx in 0..events.len() {
            let note = events[idx].note;
            let curr_start = events[idx].start_tick;
            if let Some(&prev_idx) = last_by_note.get(&note) {
                let prev_end = events[prev_idx]
                    .start_tick
                    .saturating_add(events[prev_idx].duration_ticks);
                if prev_end > curr_start {
                    let next_dur = curr_start
                        .saturating_sub(events[prev_idx].start_tick)
                        .max(1);
                    events[prev_idx].duration_ticks = next_dur;
                    overlap_trimmed_count += 1;
                }
            }
            last_by_note.insert(note, idx);
        }
    }

    let total_ticks = events
        .iter()
        .map(|ev| ev.start_tick.saturating_add(ev.duration_ticks))
        .max()
        .unwrap_or(0);

    Ok(MidiGrooveSequence {
        tempo_bpm: slice_config.tempo_bpm,
        ppq: slice_config.ppq,
        channel: midi_config.midi_channel,
        total_ticks,
        events,
        groove_offsets_by_step,
        overlap_trimmed_count,
    })
}

pub fn build_slice_to_sampler_plan(
    samples: &[f32],
    request: &SliceToSamplerRequest,
) -> Result<SliceToSamplerPlan, SliceToSamplerError> {
    request.slice_config.validate()?;
    request.pad_config.validate()?;
    request.midi_config.validate()?;

    let (transients, slices) = slice_audio_buffer(samples, &request.slice_config)?;
    let kit = build_sampler_kit(
        &slices,
        request.slice_config.sample_rate_hz,
        samples.len(),
        &request.pad_config,
    )?;
    let groove = build_midi_groove(&slices, &kit, &request.slice_config, &request.midi_config)?;

    let zero_cross_aligned_count = transients.iter().filter(|tr| tr.zero_cross_found).count();
    let fade_clamped_count = kit
        .pads
        .values()
        .filter(|pad| pad.fade_plan.clamped_by_length)
        .count();
    let fingerprint = compute_plan_fingerprint(&slices, &kit, &groove);

    let summary = SliceToSamplerSummary {
        transient_count: transients.len(),
        slice_count: slices.len(),
        mapped_pad_count: kit.pads.len(),
        midi_event_count: groove.events.len(),
        zero_cross_aligned_count,
        fade_clamped_count,
        merged_tail_count: kit.merged_tail_slice_ids.len(),
        truncated_slice_count: kit.truncated_slice_count,
        overlap_trimmed_count: groove.overlap_trimmed_count,
        fingerprint_hex: format!("{fingerprint:016x}"),
    };

    Ok(SliceToSamplerPlan {
        transients,
        slices,
        kit,
        groove,
        summary,
    })
}

pub fn export_slice_audio_regions(
    samples: &[f32],
    kit: &SamplerKitSpec,
) -> Result<BTreeMap<u8, Vec<f32>>, SliceToSamplerError> {
    validate_audio_samples(samples)?;
    let mut out = BTreeMap::new();
    for (&note, pad) in &kit.pads {
        if pad.end_frame > samples.len() || pad.end_frame <= pad.start_frame {
            return Err(SliceToSamplerError::SliceRangeInvalid {
                index: pad.pad_index,
            });
        }
        let region = &samples[pad.start_frame..pad.end_frame];
        let faded = apply_micro_fades(region, &pad.fade_plan);
        out.insert(note, faded);
    }
    Ok(out)
}

pub fn remap_kit_root_note(
    kit: &SamplerKitSpec,
    groove: &MidiGrooveSequence,
    semitone_offset: i16,
) -> Result<(SamplerKitSpec, MidiGrooveSequence), SliceToSamplerError> {
    let mut note_remap = BTreeMap::new();
    let mut new_pads = BTreeMap::new();
    let mut new_slice_to_note = BTreeMap::new();
    let mut new_choke_groups: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();

    for (&old_note, entry) in &kit.pads {
        let shifted = i16::from(old_note) + semitone_offset;
        if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&shifted) {
            return Err(SliceToSamplerError::InvalidKitOffset);
        }
        let new_note = shifted as u8;
        let mut updated = entry.clone();
        updated.midi_note = new_note;
        updated.label_zh = format!(
            "切片 {:02}（{}）",
            entry.pad_index + 1,
            midi_note_name(new_note)
        );
        if let Some(group) = updated.choke_group {
            new_choke_groups.entry(group).or_default().insert(new_note);
        }
        note_remap.insert(old_note, new_note);
        new_slice_to_note.insert(updated.slice_id, new_note);
        new_pads.insert(new_note, updated);
    }

    let new_layout = match &kit.layout {
        PadMappingLayout::Chromatic { root_note } => {
            let shifted = i16::from(*root_note) + semitone_offset;
            if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&shifted) {
                return Err(SliceToSamplerError::InvalidKitOffset);
            }
            PadMappingLayout::Chromatic {
                root_note: shifted as u8,
            }
        }
        PadMappingLayout::GmDrumRow { root_note } => {
            let shifted = i16::from(*root_note) + semitone_offset;
            if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&shifted) {
                return Err(SliceToSamplerError::InvalidKitOffset);
            }
            PadMappingLayout::GmDrumRow {
                root_note: shifted as u8,
            }
        }
        PadMappingLayout::WhiteKeysOnly { root_note } => {
            let shifted = i16::from(*root_note) + semitone_offset;
            if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&shifted) {
                return Err(SliceToSamplerError::InvalidKitOffset);
            }
            PadMappingLayout::WhiteKeysOnly {
                root_note: shifted as u8,
            }
        }
        PadMappingLayout::CustomTable(table) => {
            let mut next = Vec::with_capacity(table.len());
            for &old in table {
                let shifted = i16::from(old) + semitone_offset;
                if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&shifted) {
                    return Err(SliceToSamplerError::InvalidKitOffset);
                }
                next.push(shifted as u8);
            }
            PadMappingLayout::CustomTable(next)
        }
    };

    let mut new_events = Vec::with_capacity(groove.events.len());
    for ev in &groove.events {
        let mut updated = ev.clone();
        if let Some(&mapped) = note_remap.get(&ev.note) {
            updated.note = mapped;
        }
        new_events.push(updated);
    }

    let next_kit = SamplerKitSpec {
        name_zh: kit.name_zh.clone(),
        sample_rate_hz: kit.sample_rate_hz,
        source_total_frames: kit.source_total_frames,
        layout: new_layout,
        pads: new_pads,
        slice_to_note: new_slice_to_note,
        choke_groups: new_choke_groups,
        merged_tail_slice_ids: kit.merged_tail_slice_ids.clone(),
        truncated_slice_count: kit.truncated_slice_count,
    };
    let next_groove = MidiGrooveSequence {
        tempo_bpm: groove.tempo_bpm,
        ppq: groove.ppq,
        channel: groove.channel,
        total_ticks: groove.total_ticks,
        events: new_events,
        groove_offsets_by_step: groove.groove_offsets_by_step.clone(),
        overlap_trimmed_count: groove.overlap_trimmed_count,
    };

    Ok((next_kit, next_groove))
}

pub fn verify_plan_invariants(plan: &SliceToSamplerPlan) -> Result<(), SliceToSamplerError> {
    let mut prev_end = 0_usize;
    for (idx, slice) in plan.slices.iter().enumerate() {
        if slice.end_frame <= slice.start_frame || (idx > 0 && slice.start_frame < prev_end) {
            return Err(SliceToSamplerError::SliceRangeInvalid { index: idx });
        }
        prev_end = slice.end_frame;
    }
    for (&note, pad) in &plan.kit.pads {
        if note > MAX_MIDI_NOTE || pad.midi_note != note {
            return Err(SliceToSamplerError::InvalidPadRange);
        }
        if plan.kit.slice_to_note.get(&pad.slice_id) != Some(&note) {
            return Err(SliceToSamplerError::UnknownSliceId(pad.slice_id));
        }
    }
    for ev in &plan.groove.events {
        if ev.channel > MAX_MIDI_CHANNEL {
            return Err(SliceToSamplerError::InvalidMidiChannel(ev.channel));
        }
        if ev.velocity == 0 || ev.velocity > MAX_MIDI_NOTE {
            return Err(SliceToSamplerError::InvalidFixedVelocity(ev.velocity));
        }
        if !plan.kit.pads.contains_key(&ev.note) {
            return Err(SliceToSamplerError::InvalidPadRange);
        }
    }
    Ok(())
}

fn validate_audio_samples(samples: &[f32]) -> Result<(), SliceToSamplerError> {
    if samples.is_empty() {
        return Err(SliceToSamplerError::EmptyAudioBuffer);
    }
    for (idx, &sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(SliceToSamplerError::NonFiniteSample(idx));
        }
    }
    Ok(())
}

fn refine_onset_frame(
    samples: &[f32],
    block_start: usize,
    block_end: usize,
    floor_linear: f64,
) -> usize {
    let mut peak = 0.0_f64;
    let mut peak_idx = block_start;
    for (idx, &s) in samples[block_start..block_end].iter().enumerate() {
        let abs_s = f64::from(s).abs();
        if abs_s > peak {
            peak = abs_s;
            peak_idx = block_start + idx;
        }
    }
    let onset_gate = (peak * 0.2).max(floor_linear * 0.5);
    for (idx, &s) in samples[block_start..=peak_idx].iter().enumerate() {
        if f64::from(s).abs() >= onset_gate {
            return block_start + idx;
        }
    }
    peak_idx
}

fn measure_region_levels(samples: &[f32]) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let mut peak = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &s in samples {
        let v = f64::from(s);
        let a = v.abs();
        if a > peak {
            peak = a;
        }
        sum_sq += v * v;
    }
    let rms = (sum_sq / (samples.len() as f64)).sqrt();
    (peak, rms)
}

fn generate_pad_notes(layout: &PadMappingLayout, desired_count: usize) -> Vec<u8> {
    match layout {
        PadMappingLayout::Chromatic { root_note } => {
            let max_avail = usize::from(MAX_MIDI_NOTE - *root_note) + 1;
            let count = desired_count.min(max_avail);
            (0..count).map(|i| *root_note + (i as u8)).collect()
        }
        PadMappingLayout::GmDrumRow { root_note } => {
            let offsets: [u8; 16] = [0, 2, 4, 5, 7, 9, 11, 12, 1, 3, 6, 8, 10, 13, 14, 15];
            let mut out = Vec::new();
            let mut bank = 0_u8;
            while out.len() < desired_count {
                let mut pushed_any = false;
                for off in offsets {
                    let note = u16::from(*root_note) + u16::from(bank) * 16 + u16::from(off);
                    if note <= u16::from(MAX_MIDI_NOTE) {
                        out.push(note as u8);
                        pushed_any = true;
                        if out.len() == desired_count {
                            break;
                        }
                    }
                }
                if !pushed_any {
                    break;
                }
                bank = bank.saturating_add(1);
            }
            out
        }
        PadMappingLayout::WhiteKeysOnly { root_note } => {
            let mut out = Vec::new();
            let mut curr = *root_note;
            loop {
                let pc = curr % 12;
                let is_white = matches!(pc, 0 | 2 | 4 | 5 | 7 | 9 | 11);
                if is_white {
                    out.push(curr);
                    if out.len() == desired_count {
                        break;
                    }
                }
                if curr == MAX_MIDI_NOTE {
                    break;
                }
                curr += 1;
            }
            out
        }
        PadMappingLayout::CustomTable(table) => table.clone(),
    }
}

fn eval_fade_curve(curve: FadeCurveKind, t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    match curve {
        FadeCurveKind::Linear => x,
        FadeCurveKind::EqualPower => (x * core::f64::consts::FRAC_PI_2).sin(),
        FadeCurveKind::SCurve => x * x * (3.0 - 2.0 * x),
        FadeCurveKind::Exponential => x * x,
    }
}

fn map_velocity(
    onset_strength: f64,
    curve: VelocityMapCurve,
    base_velocity: u8,
    floor: u8,
    ceiling: u8,
) -> u8 {
    if let VelocityMapCurve::Fixed(fixed) = curve {
        return fixed.clamp(1, MAX_MIDI_NOTE);
    }
    let s = onset_strength.clamp(0.0, 1.0);
    let shaped = match curve {
        VelocityMapCurve::Linear => s,
        VelocityMapCurve::Soft => s.sqrt(),
        VelocityMapCurve::Hard => s * s,
        VelocityMapCurve::Fixed(_) => s,
    };
    let span = f64::from(ceiling.saturating_sub(floor));
    let blend = 0.75 * (f64::from(floor) + span * shaped) + 0.25 * f64::from(base_velocity);
    blend.round().clamp(f64::from(floor), f64::from(ceiling)) as u8
}

fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> usize {
    if ms <= 0.0 {
        return 0;
    }
    ((ms * 0.001) * f64::from(sample_rate_hz)).round().max(0.0) as usize
}

fn frames_to_ms(frames: usize, sample_rate_hz: u32) -> f64 {
    (frames as f64) * 1000.0 / f64::from(sample_rate_hz)
}

fn frames_to_ticks(frames: usize, sample_rate_hz: u32, tempo_bpm: f64, ppq: u32) -> u64 {
    let seconds = (frames as f64) / f64::from(sample_rate_hz);
    let beats = seconds * (tempo_bpm / 60.0);
    (beats * f64::from(ppq)).round().max(0.0) as u64
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= EPSILON_AMPLITUDE {
        -120.0
    } else {
        (20.0 * linear.log10()).max(-120.0)
    }
}

fn midi_note_name(note: u8) -> String {
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = (i32::from(note) / 12) - 1;
    let name = names[usize::from(note % 12)];
    format!("{name}{octave}")
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_plan_fingerprint(
    slices: &[TransientSliceRegion],
    kit: &SamplerKitSpec,
    groove: &MidiGrooveSequence,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &(slices.len() as u64).to_le_bytes());
    for slice in slices {
        fnv1a_update(&mut hash, &slice.slice_id.to_le_bytes());
        fnv1a_update(&mut hash, &(slice.start_frame as u64).to_le_bytes());
        fnv1a_update(&mut hash, &(slice.end_frame as u64).to_le_bytes());
    }
    fnv1a_update(&mut hash, &(kit.pads.len() as u64).to_le_bytes());
    for (&note, pad) in &kit.pads {
        fnv1a_update(&mut hash, &[note]);
        fnv1a_update(&mut hash, &pad.slice_id.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &(pad.fade_plan.fade_in_frames as u64).to_le_bytes(),
        );
        fnv1a_update(
            &mut hash,
            &(pad.fade_plan.fade_out_frames as u64).to_le_bytes(),
        );
    }
    fnv1a_update(&mut hash, &(groove.events.len() as u64).to_le_bytes());
    for ev in &groove.events {
        fnv1a_update(&mut hash, &[ev.channel, ev.note, ev.velocity]);
        fnv1a_update(&mut hash, &ev.start_tick.to_le_bytes());
        fnv1a_update(&mut hash, &ev.duration_ticks.to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
