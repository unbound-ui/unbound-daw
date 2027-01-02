use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 64;
const MAX_STEM_ID_LEN: usize = 128;
const MIN_THRESHOLD_DBFS: f64 = -144.0;
const MAX_THRESHOLD_DBFS: f64 = -6.0;
const MAX_HYSTERESIS_DB: f64 = 24.0;
const SILENCE_FLOOR_DBFS: f64 = -160.0;
const MIN_WINDOW_MS: f64 = 1.0;
const MAX_WINDOW_MS: f64 = 2_000.0;
const MAX_HOLD_MS: f64 = 60_000.0;
const MAX_PAD_MS: f64 = 10_000.0;
const MAX_FADE_MS: f64 = 10_000.0;
const MAX_TAIL_CAP_MS: f64 = 300_000.0;
const MAX_ZERO_CROSS_MS: f64 = 200.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const DC_WARNING_THRESHOLD: f64 = 0.005;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StemId(String);

impl StemId {
    pub fn new(raw: impl Into<String>) -> Result<Self, TailTrimError> {
        let value = raw.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(TailTrimError::InvalidStemId {
                reason: String::from("分轨标识不能为空"),
            });
        }
        if trimmed.len() > MAX_STEM_ID_LEN {
            return Err(TailTrimError::InvalidStemId {
                reason: format!("分轨标识长度超出上限（最大 {} 字节）", MAX_STEM_ID_LEN),
            });
        }
        if trimmed.chars().any(|ch| ch.is_control()) {
            return Err(TailTrimError::InvalidStemId {
                reason: String::from("分轨标识包含非法控制字符"),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for StemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemRole {
    Master,
    MusicBus,
    Vocal,
    Drums,
    Bass,
    Synth,
    EffectsReturn,
    Ambience,
    Dialog,
    Custom,
}

impl StemRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Master => "主输出母线",
            Self::MusicBus => "音乐编组母线",
            Self::Vocal => "人声分轨",
            Self::Drums => "鼓组分轨",
            Self::Bass => "低音分轨",
            Self::Synth => "合成器分轨",
            Self::EffectsReturn => "效果返回轨",
            Self::Ambience => "环境氛围轨",
            Self::Dialog => "对白分轨",
            Self::Custom => "自定义分轨",
        }
    }

    pub fn code_u8(self) -> u8 {
        match self {
            Self::Master => 1,
            Self::MusicBus => 2,
            Self::Vocal => 3,
            Self::Drums => 4,
            Self::Bass => 5,
            Self::Synth => 6,
            Self::EffectsReturn => 7,
            Self::Ambience => 8,
            Self::Dialog => 9,
            Self::Custom => 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnergyMetric {
    PeakDbfs,
    RmsDbfs,
    TruePeakApproxDbfs,
    PeakAndRmsBoth,
}

impl EnergyMetric {
    pub fn code_u8(self) -> u8 {
        match self {
            Self::PeakDbfs => 1,
            Self::RmsDbfs => 2,
            Self::TruePeakApproxDbfs => 3,
            Self::PeakAndRmsBoth => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MultiChannelCombineMode {
    MaxAcrossChannels,
    EnergySumRms,
    AllChannelsSilent,
}

impl MultiChannelCombineMode {
    pub fn code_u8(self) -> u8 {
        match self {
            Self::MaxAcrossChannels => 1,
            Self::EnergySumRms => 2,
            Self::AllChannelsSilent => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoundarySnapMode {
    ExactSample,
    ZeroCrossingForward,
    ZeroCrossingNearest,
    BeatGridQuantize,
    BarGridQuantize,
    FrameBlockAlign,
}

impl BoundarySnapMode {
    pub fn code_u8(self) -> u8 {
        match self {
            Self::ExactSample => 1,
            Self::ZeroCrossingForward => 2,
            Self::ZeroCrossingNearest => 3,
            Self::BeatGridQuantize => 4,
            Self::BarGridQuantize => 5,
            Self::FrameBlockAlign => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FullSilencePolicy {
    KeepMinimalFrame,
    KeepNominalRange,
    EmitEmptyMarker,
    RejectAsError,
}

impl FullSilencePolicy {
    pub fn code_u8(self) -> u8 {
        match self {
            Self::KeepMinimalFrame => 1,
            Self::KeepNominalRange => 2,
            Self::EmitEmptyMarker => 3,
            Self::RejectAsError => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemGroupSyncMode {
    IndependentPerStem,
    LockToLongestTail,
    LockToLongestWithMinFloor { min_tail_ms: u32 },
}

impl StemGroupSyncMode {
    pub fn code_u8(self) -> u8 {
        match self {
            Self::IndependentPerStem => 1,
            Self::LockToLongestTail => 2,
            Self::LockToLongestWithMinFloor { .. } => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurveShape {
    Linear,
    EqualPowerSine,
    ExponentialDecay,
    SCurveSmoothstep,
}

impl FadeCurveShape {
    pub fn code_u8(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::EqualPowerSine => 2,
            Self::ExponentialDecay => 3,
            Self::SCurveSmoothstep => 4,
        }
    }

    pub fn gain_at(self, progress: f64, is_fade_in: bool) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        let u = if is_fade_in { t } else { 1.0 - t };
        match self {
            Self::Linear => u,
            Self::EqualPowerSine => (u * FRAC_PI_2).sin(),
            Self::ExponentialDecay => {
                if u <= 0.0 {
                    0.0
                } else if u >= 1.0 {
                    1.0
                } else {
                    let db = -60.0 * (1.0 - u);
                    dbfs_to_linear(db)
                }
            }
            Self::SCurveSmoothstep => u * u * (3.0 - 2.0 * u),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TailCapBehavior {
    ClampWithFadeOut,
    ClampHard,
    WarnOnly,
}

impl TailCapBehavior {
    pub fn code_u8(self) -> u8 {
        match self {
            Self::ClampWithFadeOut => 1,
            Self::ClampHard => 2,
            Self::WarnOnly => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TailTrimError {
    InvalidStemId {
        reason: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidThresholdDbfs {
        field: String,
        value_millis: i64,
    },
    NonFiniteParameter {
        field: String,
    },
    InvalidHysteresis {
        threshold_db_millis: i64,
        hysteresis_db_millis: i64,
    },
    InvalidWindowSpec {
        reason: String,
    },
    InvalidGuardSpec {
        reason: String,
    },
    InvalidBufferLength {
        stem_id: String,
        samples_len: usize,
        channels: u16,
    },
    NonFiniteSample {
        stem_id: String,
        sample_index: usize,
    },
    InvalidNominalRange {
        stem_id: String,
        start_frame: u64,
        end_frame: u64,
        total_frames: u64,
    },
    SampleRateMismatch {
        stem_id: String,
        buffer_rate_hz: u32,
        policy_rate_hz: u32,
    },
    DuplicateStemId {
        stem_id: String,
    },
    StemNotFound {
        stem_id: String,
    },
    FullSilenceRejected {
        stem_id: String,
    },
    InvalidTrimBounds {
        stem_id: String,
        trim_start: u64,
        trim_end: u64,
        total_frames: u64,
    },
    InvalidGroupName {
        reason: String,
    },
}

impl TailTrimError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidStemId { reason } => format!("分轨标识无效：{}", reason),
            Self::InvalidSampleRate { sample_rate_hz } => format!(
                "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidChannelCount { channels } => {
                format!("声道数 {} 无效（允许范围 1..={}）", channels, MAX_CHANNELS)
            }
            Self::InvalidThresholdDbfs {
                field,
                value_millis,
            } => format!(
                "门限参数「{}」数值 {:.3} dBFS 超出有效范围（{:.1}..={:.1} dBFS）",
                field,
                (*value_millis as f64) / 1000.0,
                MIN_THRESHOLD_DBFS,
                MAX_THRESHOLD_DBFS
            ),
            Self::NonFiniteParameter { field } => {
                format!("参数「{}」包含非有限浮点值（NaN 或无穷大）", field)
            }
            Self::InvalidHysteresis {
                threshold_db_millis,
                hysteresis_db_millis,
            } => format!(
                "迟滞参数 {:.3} dB 无效（基础门限 {:.3} dBFS，要求 0.0..={:.1} dB 且重开门限不超过 0.0 dBFS）",
                (*hysteresis_db_millis as f64) / 1000.0,
                (*threshold_db_millis as f64) / 1000.0,
                MAX_HYSTERESIS_DB
            ),
            Self::InvalidWindowSpec { reason } => format!("检测窗口配置无效：{}", reason),
            Self::InvalidGuardSpec { reason } => format!("裁剪保护与对齐配置无效：{}", reason),
            Self::InvalidBufferLength {
                stem_id,
                samples_len,
                channels,
            } => format!(
                "分轨「{}」音频样本数 {} 无法被声道数 {} 整除",
                stem_id, samples_len, channels
            ),
            Self::NonFiniteSample {
                stem_id,
                sample_index,
            } => format!(
                "分轨「{}」在第 {} 个交错样本处存在非有限浮点值",
                stem_id, sample_index
            ),
            Self::InvalidNominalRange {
                stem_id,
                start_frame,
                end_frame,
                total_frames,
            } => format!(
                "分轨「{}」名义渲染区间 [{}..{}) 越界或为空（总帧数 {}）",
                stem_id, start_frame, end_frame, total_frames
            ),
            Self::SampleRateMismatch {
                stem_id,
                buffer_rate_hz,
                policy_rate_hz,
            } => format!(
                "分轨「{}」采样率 {} Hz 与门限策略采样率 {} Hz 不一致",
                stem_id, buffer_rate_hz, policy_rate_hz
            ),
            Self::DuplicateStemId { stem_id } => {
                format!("批量渲染会话中存在重复分轨标识「{}」", stem_id)
            }
            Self::StemNotFound { stem_id } => format!("未找到分轨「{}」", stem_id),
            Self::FullSilenceRejected { stem_id } => {
                format!("分轨「{}」全段低于静音门限，已按策略拒绝输出", stem_id)
            }
            Self::InvalidTrimBounds {
                stem_id,
                trim_start,
                trim_end,
                total_frames,
            } => format!(
                "分轨「{}」裁剪区间 [{}..{}) 非法（缓冲区总帧数 {}）",
                stem_id, trim_start, trim_end, total_frames
            ),
            Self::InvalidGroupName { reason } => format!("同步分组名称无效：{}", reason),
        }
    }
}

impl fmt::Display for TailTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh().as_str())
    }
}

impl Error for TailTrimError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ThresholdSpec {
    pub silence_threshold_dbfs: f64,
    pub reopen_hysteresis_db: f64,
    pub metric: EnergyMetric,
    pub channel_combine: MultiChannelCombineMode,
}

impl ThresholdSpec {
    pub fn validate(&self) -> Result<(), TailTrimError> {
        if !self.silence_threshold_dbfs.is_finite() {
            return Err(TailTrimError::NonFiniteParameter {
                field: String::from("silence_threshold_dbfs"),
            });
        }
        if !self.reopen_hysteresis_db.is_finite() {
            return Err(TailTrimError::NonFiniteParameter {
                field: String::from("reopen_hysteresis_db"),
            });
        }
        if self.silence_threshold_dbfs < MIN_THRESHOLD_DBFS
            || self.silence_threshold_dbfs > MAX_THRESHOLD_DBFS
        {
            return Err(TailTrimError::InvalidThresholdDbfs {
                field: String::from("silence_threshold_dbfs"),
                value_millis: (self.silence_threshold_dbfs * 1000.0).round() as i64,
            });
        }
        if self.reopen_hysteresis_db < 0.0
            || self.reopen_hysteresis_db > MAX_HYSTERESIS_DB
            || (self.silence_threshold_dbfs + self.reopen_hysteresis_db) > 0.0
        {
            return Err(TailTrimError::InvalidHysteresis {
                threshold_db_millis: (self.silence_threshold_dbfs * 1000.0).round() as i64,
                hysteresis_db_millis: (self.reopen_hysteresis_db * 1000.0).round() as i64,
            });
        }
        Ok(())
    }

    pub fn reopen_threshold_dbfs(&self) -> f64 {
        self.silence_threshold_dbfs + self.reopen_hysteresis_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetectionWindowSpec {
    pub sample_rate_hz: u32,
    pub window_ms: f64,
    pub hop_ms: f64,
    pub min_consecutive_silence_ms: f64,
    pub dc_offset_compensate: bool,
}

impl DetectionWindowSpec {
    pub fn validate(&self) -> Result<(), TailTrimError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(TailTrimError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.window_ms.is_finite() {
            return Err(TailTrimError::NonFiniteParameter {
                field: String::from("window_ms"),
            });
        }
        if !self.hop_ms.is_finite() {
            return Err(TailTrimError::NonFiniteParameter {
                field: String::from("hop_ms"),
            });
        }
        if !self.min_consecutive_silence_ms.is_finite() {
            return Err(TailTrimError::NonFiniteParameter {
                field: String::from("min_consecutive_silence_ms"),
            });
        }
        if self.window_ms < MIN_WINDOW_MS || self.window_ms > MAX_WINDOW_MS {
            return Err(TailTrimError::InvalidWindowSpec {
                reason: format!(
                    "窗口时长 {:.2} ms 超出范围（{:.1}..={:.1} ms）",
                    self.window_ms, MIN_WINDOW_MS, MAX_WINDOW_MS
                ),
            });
        }
        if self.hop_ms <= 0.0 || self.hop_ms > self.window_ms {
            return Err(TailTrimError::InvalidWindowSpec {
                reason: format!(
                    "步进时长 {:.2} ms 必须大于 0 且不超过窗口时长 {:.2} ms",
                    self.hop_ms, self.window_ms
                ),
            });
        }
        if self.min_consecutive_silence_ms < 0.0 || self.min_consecutive_silence_ms > MAX_HOLD_MS {
            return Err(TailTrimError::InvalidWindowSpec {
                reason: format!(
                    "连续静音确认时长 {:.2} ms 超出范围（0.0..={:.1} ms）",
                    self.min_consecutive_silence_ms, MAX_HOLD_MS
                ),
            });
        }
        Ok(())
    }

    pub fn window_frames(&self) -> usize {
        ms_to_frames(self.window_ms, self.sample_rate_hz).max(1) as usize
    }

    pub fn hop_frames(&self) -> usize {
        ms_to_frames(self.hop_ms, self.sample_rate_hz).max(1) as usize
    }

    pub fn hold_frames(&self) -> u64 {
        ms_to_frames(self.min_consecutive_silence_ms, self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimGuardSpec {
    pub trim_leading_silence: bool,
    pub trim_trailing_silence: bool,
    pub leading_preroll_ms: f64,
    pub trailing_postroll_ms: f64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub fade_curve: FadeCurveShape,
    pub max_tail_extension_ms: f64,
    pub tail_cap_behavior: TailCapBehavior,
    pub full_silence_policy: FullSilencePolicy,
    pub snap_mode: BoundarySnapMode,
    pub zero_crossing_search_ms: f64,
    pub snap_block_frames: u32,
    pub tempo_bpm: f64,
    pub beats_per_bar: u8,
}

impl TrimGuardSpec {
    pub fn validate(&self) -> Result<(), TailTrimError> {
        let checks = [
            (
                "leading_preroll_ms",
                self.leading_preroll_ms,
                0.0,
                MAX_PAD_MS,
            ),
            (
                "trailing_postroll_ms",
                self.trailing_postroll_ms,
                0.0,
                MAX_PAD_MS,
            ),
            ("fade_in_ms", self.fade_in_ms, 0.0, MAX_FADE_MS),
            ("fade_out_ms", self.fade_out_ms, 0.0, MAX_FADE_MS),
            (
                "max_tail_extension_ms",
                self.max_tail_extension_ms,
                0.0,
                MAX_TAIL_CAP_MS,
            ),
            (
                "zero_crossing_search_ms",
                self.zero_crossing_search_ms,
                0.0,
                MAX_ZERO_CROSS_MS,
            ),
            ("tempo_bpm", self.tempo_bpm, MIN_TEMPO_BPM, MAX_TEMPO_BPM),
        ];
        for (field, value, min_v, max_v) in checks {
            if !value.is_finite() {
                return Err(TailTrimError::NonFiniteParameter {
                    field: String::from(field),
                });
            }
            if value < min_v || value > max_v {
                return Err(TailTrimError::InvalidGuardSpec {
                    reason: format!(
                        "参数「{}」数值 {:.3} 超出允许范围（{:.1}..={:.1}）",
                        field, value, min_v, max_v
                    ),
                });
            }
        }
        if matches!(self.snap_mode, BoundarySnapMode::FrameBlockAlign)
            && self.snap_block_frames == 0
        {
            return Err(TailTrimError::InvalidGuardSpec {
                reason: String::from("帧块对齐模式下 snap_block_frames 必须大于 0"),
            });
        }
        if matches!(self.snap_mode, BoundarySnapMode::BarGridQuantize) && self.beats_per_bar == 0 {
            return Err(TailTrimError::InvalidGuardSpec {
                reason: String::from("小节网格量化模式下 beats_per_bar 必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemTailTrimPolicy {
    pub threshold: ThresholdSpec,
    pub window: DetectionWindowSpec,
    pub guard: TrimGuardSpec,
}

impl StemTailTrimPolicy {
    pub fn validate(&self) -> Result<(), TailTrimError> {
        self.threshold.validate()?;
        self.window.validate()?;
        self.guard.validate()?;
        Ok(())
    }

    pub fn preset_mastering_strict(sample_rate_hz: u32) -> Result<Self, TailTrimError> {
        let policy = Self {
            threshold: ThresholdSpec {
                silence_threshold_dbfs: -84.0,
                reopen_hysteresis_db: 3.0,
                metric: EnergyMetric::PeakAndRmsBoth,
                channel_combine: MultiChannelCombineMode::MaxAcrossChannels,
            },
            window: DetectionWindowSpec {
                sample_rate_hz,
                window_ms: 25.0,
                hop_ms: 5.0,
                min_consecutive_silence_ms: 300.0,
                dc_offset_compensate: true,
            },
            guard: TrimGuardSpec {
                trim_leading_silence: false,
                trim_trailing_silence: true,
                leading_preroll_ms: 10.0,
                trailing_postroll_ms: 150.0,
                fade_in_ms: 0.0,
                fade_out_ms: 50.0,
                fade_curve: FadeCurveShape::EqualPowerSine,
                max_tail_extension_ms: 20_000.0,
                tail_cap_behavior: TailCapBehavior::ClampWithFadeOut,
                full_silence_policy: FullSilencePolicy::KeepNominalRange,
                snap_mode: BoundarySnapMode::ZeroCrossingNearest,
                zero_crossing_search_ms: 20.0,
                snap_block_frames: 512,
                tempo_bpm: 120.0,
                beats_per_bar: 4,
            },
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn preset_stem_export_standard(sample_rate_hz: u32) -> Result<Self, TailTrimError> {
        let policy = Self {
            threshold: ThresholdSpec {
                silence_threshold_dbfs: -72.0,
                reopen_hysteresis_db: 3.0,
                metric: EnergyMetric::RmsDbfs,
                channel_combine: MultiChannelCombineMode::MaxAcrossChannels,
            },
            window: DetectionWindowSpec {
                sample_rate_hz,
                window_ms: 20.0,
                hop_ms: 5.0,
                min_consecutive_silence_ms: 250.0,
                dc_offset_compensate: true,
            },
            guard: TrimGuardSpec {
                trim_leading_silence: false,
                trim_trailing_silence: true,
                leading_preroll_ms: 5.0,
                trailing_postroll_ms: 100.0,
                fade_in_ms: 0.0,
                fade_out_ms: 30.0,
                fade_curve: FadeCurveShape::SCurveSmoothstep,
                max_tail_extension_ms: 12_000.0,
                tail_cap_behavior: TailCapBehavior::ClampWithFadeOut,
                full_silence_policy: FullSilencePolicy::KeepNominalRange,
                snap_mode: BoundarySnapMode::ZeroCrossingForward,
                zero_crossing_search_ms: 15.0,
                snap_block_frames: 256,
                tempo_bpm: 120.0,
                beats_per_bar: 4,
            },
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn preset_loop_seamless(
        sample_rate_hz: u32,
        tempo_bpm: f64,
        beats_per_bar: u8,
    ) -> Result<Self, TailTrimError> {
        let policy = Self {
            threshold: ThresholdSpec {
                silence_threshold_dbfs: -66.0,
                reopen_hysteresis_db: 2.0,
                metric: EnergyMetric::PeakDbfs,
                channel_combine: MultiChannelCombineMode::MaxAcrossChannels,
            },
            window: DetectionWindowSpec {
                sample_rate_hz,
                window_ms: 10.0,
                hop_ms: 2.5,
                min_consecutive_silence_ms: 100.0,
                dc_offset_compensate: true,
            },
            guard: TrimGuardSpec {
                trim_leading_silence: false,
                trim_trailing_silence: true,
                leading_preroll_ms: 0.0,
                trailing_postroll_ms: 0.0,
                fade_in_ms: 0.0,
                fade_out_ms: 10.0,
                fade_curve: FadeCurveShape::EqualPowerSine,
                max_tail_extension_ms: 8_000.0,
                tail_cap_behavior: TailCapBehavior::ClampWithFadeOut,
                full_silence_policy: FullSilencePolicy::KeepNominalRange,
                snap_mode: BoundarySnapMode::BarGridQuantize,
                zero_crossing_search_ms: 10.0,
                snap_block_frames: 256,
                tempo_bpm,
                beats_per_bar,
            },
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn preset_sfx_tight_trim(sample_rate_hz: u32) -> Result<Self, TailTrimError> {
        let policy = Self {
            threshold: ThresholdSpec {
                silence_threshold_dbfs: -60.0,
                reopen_hysteresis_db: 3.0,
                metric: EnergyMetric::PeakDbfs,
                channel_combine: MultiChannelCombineMode::MaxAcrossChannels,
            },
            window: DetectionWindowSpec {
                sample_rate_hz,
                window_ms: 10.0,
                hop_ms: 2.0,
                min_consecutive_silence_ms: 80.0,
                dc_offset_compensate: true,
            },
            guard: TrimGuardSpec {
                trim_leading_silence: true,
                trim_trailing_silence: true,
                leading_preroll_ms: 5.0,
                trailing_postroll_ms: 40.0,
                fade_in_ms: 3.0,
                fade_out_ms: 12.0,
                fade_curve: FadeCurveShape::Linear,
                max_tail_extension_ms: 6_000.0,
                tail_cap_behavior: TailCapBehavior::ClampWithFadeOut,
                full_silence_policy: FullSilencePolicy::KeepMinimalFrame,
                snap_mode: BoundarySnapMode::ZeroCrossingNearest,
                zero_crossing_search_ms: 10.0,
                snap_block_frames: 128,
                tempo_bpm: 120.0,
                beats_per_bar: 4,
            },
        };
        policy.validate()?;
        Ok(policy)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemAudioBuffer {
    pub stem_id: StemId,
    pub role: StemRole,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub nominal_start_frame: u64,
    pub nominal_end_frame: u64,
    pub interleaved_samples: Vec<f64>,
    pub sync_group: Option<String>,
}

impl StemAudioBuffer {
    pub fn new(
        stem_id: StemId,
        role: StemRole,
        sample_rate_hz: u32,
        channels: u16,
        nominal_start_frame: u64,
        nominal_end_frame: u64,
        interleaved_samples: Vec<f64>,
        sync_group: Option<String>,
    ) -> Result<Self, TailTrimError> {
        let buffer = Self {
            stem_id,
            role,
            sample_rate_hz,
            channels,
            nominal_start_frame,
            nominal_end_frame,
            interleaved_samples,
            sync_group,
        };
        buffer.validate()?;
        Ok(buffer)
    }

    pub fn validate(&self) -> Result<(), TailTrimError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(TailTrimError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(TailTrimError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        let ch = self.channels as usize;
        if self.interleaved_samples.len() % ch != 0 {
            return Err(TailTrimError::InvalidBufferLength {
                stem_id: self.stem_id.to_string(),
                samples_len: self.interleaved_samples.len(),
                channels: self.channels,
            });
        }
        for (idx, sample) in self.interleaved_samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(TailTrimError::NonFiniteSample {
                    stem_id: self.stem_id.to_string(),
                    sample_index: idx,
                });
            }
        }
        let total = self.total_frames();
        if self.nominal_start_frame > self.nominal_end_frame || self.nominal_end_frame > total {
            return Err(TailTrimError::InvalidNominalRange {
                stem_id: self.stem_id.to_string(),
                start_frame: self.nominal_start_frame,
                end_frame: self.nominal_end_frame,
                total_frames: total,
            });
        }
        if let Some(group) = &self.sync_group {
            validate_group_name(group)?;
        }
        Ok(())
    }

    pub fn total_frames(&self) -> u64 {
        if self.channels == 0 {
            return 0;
        }
        (self.interleaved_samples.len() / (self.channels as usize)) as u64
    }

    pub fn sample_at(&self, frame: u64, channel: u16) -> f64 {
        let ch = self.channels as usize;
        let idx = (frame as usize).saturating_mul(ch) + (channel as usize);
        self.interleaved_samples.get(idx).copied().value_or_zero()
    }
}

trait OptionF64Ext {
    fn value_or_zero(self) -> f64;
}

impl OptionF64Ext for Option<f64> {
    fn value_or_zero(self) -> f64 {
        match self {
            Some(v) => v,
            None => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowEnergyFrame {
    pub start_frame: u64,
    pub end_frame: u64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub true_peak_approx_dbfs: f64,
    pub dc_offset_max: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailDecayProfile {
    pub nominal_end_dbfs: f64,
    pub tail_end_dbfs: f64,
    pub estimated_rt60_ms: Option<f64>,
    pub tail_extension_frames: u64,
    pub tail_extension_ms: f64,
    pub capped_by_max_tail: bool,
    pub dc_offset_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrimWarning {
    MaxTailCapReached {
        stem_id: StemId,
        requested_end_frame: u64,
        capped_end_frame: u64,
    },
    DcOffsetDetected {
        stem_id: StemId,
        max_dc_offset: f64,
    },
    FullSilenceStem {
        stem_id: StemId,
        policy_applied: FullSilencePolicy,
    },
    FadeShortenedToFit {
        stem_id: StemId,
        requested_frames: u64,
        actual_frames: u64,
    },
    SyncGroupExtendedTail {
        stem_id: StemId,
        group_name: String,
        original_end_frame: u64,
        synced_end_frame: u64,
    },
    ZeroCrossingFallback {
        stem_id: StemId,
        requested_frame: u64,
    },
}

impl TrimWarning {
    pub fn message_zh(&self) -> String {
        match self {
            Self::MaxTailCapReached {
                stem_id,
                requested_end_frame,
                capped_end_frame,
            } => format!(
                "分轨「{}」尾音超过最大延伸上限，已从第 {} 帧截断至第 {} 帧",
                stem_id, requested_end_frame, capped_end_frame
            ),
            Self::DcOffsetDetected {
                stem_id,
                max_dc_offset,
            } => format!(
                "分轨「{}」检测到显著直流偏置（最大 {:.5}），建议开启直流偏移补偿",
                stem_id, max_dc_offset
            ),
            Self::FullSilenceStem {
                stem_id,
                policy_applied,
            } => format!(
                "分轨「{}」全段低于静音门限，已按策略 {:?} 处理",
                stem_id, policy_applied
            ),
            Self::FadeShortenedToFit {
                stem_id,
                requested_frames,
                actual_frames,
            } => format!(
                "分轨「{}」淡入淡出长度超出裁剪后有效时长，已从 {} 帧收缩至 {} 帧",
                stem_id, requested_frames, actual_frames
            ),
            Self::SyncGroupExtendedTail {
                stem_id,
                group_name,
                original_end_frame,
                synced_end_frame,
            } => format!(
                "分轨「{}」随同步组「{}」对齐最长尾音，结束帧由 {} 延伸至 {}",
                stem_id, group_name, original_end_frame, synced_end_frame
            ),
            Self::ZeroCrossingFallback {
                stem_id,
                requested_frame,
            } => format!(
                "分轨「{}」在第 {} 帧附近未找到过零点，已回退为精确采样边界",
                stem_id, requested_frame
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemTrimPlan {
    pub stem_id: StemId,
    pub role: StemRole,
    pub sync_group: Option<String>,
    pub source_total_frames: u64,
    pub nominal_start_frame: u64,
    pub nominal_end_frame: u64,
    pub detected_first_active_frame: Option<u64>,
    pub detected_last_active_frame: Option<u64>,
    pub trim_start_frame: u64,
    pub trim_end_frame: u64,
    pub leading_trimmed_frames: u64,
    pub trailing_trimmed_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: FadeCurveShape,
    pub is_all_silent: bool,
    pub tail_profile: TailDecayProfile,
    pub warnings: Vec<TrimWarning>,
    pub plan_fingerprint: String,
}

impl StemTrimPlan {
    pub fn output_frames(&self) -> u64 {
        self.trim_end_frame.saturating_sub(self.trim_start_frame)
    }

    pub fn saved_frames(&self) -> u64 {
        self.source_total_frames
            .saturating_sub(self.output_frames())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimmedStemOutput {
    pub stem_id: StemId,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub output_frames: u64,
    pub interleaved_samples: Vec<f64>,
    pub output_peak_dbfs: f64,
    pub output_rms_dbfs: f64,
    pub pcm_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchTrimReport {
    pub plans: BTreeMap<StemId, StemTrimPlan>,
    pub group_synced_end_frames: BTreeMap<String, u64>,
    pub silent_stems: BTreeSet<StemId>,
    pub capped_stems: BTreeSet<StemId>,
    pub total_source_frames: u64,
    pub total_output_frames: u64,
    pub total_saved_frames: u64,
    pub estimated_saved_bytes_pcm24: u64,
    pub estimated_saved_bytes_f32: u64,
    pub warnings: Vec<TrimWarning>,
    pub session_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchStemRenderSession {
    default_policy: StemTailTrimPolicy,
    role_overrides: BTreeMap<StemRole, StemTailTrimPolicy>,
    group_sync_modes: BTreeMap<String, StemGroupSyncMode>,
    stems: BTreeMap<StemId, StemAudioBuffer>,
}

impl BatchStemRenderSession {
    pub fn new(default_policy: StemTailTrimPolicy) -> Result<Self, TailTrimError> {
        default_policy.validate()?;
        Ok(Self {
            default_policy,
            role_overrides: BTreeMap::new(),
            group_sync_modes: BTreeMap::new(),
            stems: BTreeMap::new(),
        })
    }

    pub fn set_role_policy_override(
        &mut self,
        role: StemRole,
        policy: StemTailTrimPolicy,
    ) -> Result<(), TailTrimError> {
        policy.validate()?;
        self.role_overrides.insert(role, policy);
        Ok(())
    }

    pub fn set_group_sync_mode(
        &mut self,
        group_name: impl Into<String>,
        mode: StemGroupSyncMode,
    ) -> Result<(), TailTrimError> {
        let name = group_name.into();
        validate_group_name(&name)?;
        self.group_sync_modes.insert(name, mode);
        Ok(())
    }

    pub fn add_stem(&mut self, buffer: StemAudioBuffer) -> Result<(), TailTrimError> {
        buffer.validate()?;
        if self.stems.contains_key(&buffer.stem_id) {
            return Err(TailTrimError::DuplicateStemId {
                stem_id: buffer.stem_id.to_string(),
            });
        }
        self.stems.insert(buffer.stem_id.clone(), buffer);
        Ok(())
    }

    pub fn resolve_policy_for_role(&self, role: StemRole) -> &StemTailTrimPolicy {
        match self.role_overrides.get(&role) {
            Some(override_policy) => override_policy,
            None => &self.default_policy,
        }
    }

    pub fn plan_all(&self) -> Result<BatchTrimReport, TailTrimError> {
        let mut plans = BTreeMap::new();
        for (stem_id, buffer) in &self.stems {
            let policy = self.resolve_policy_for_role(buffer.role);
            let plan = plan_stem_tail_trim(buffer, policy)?;
            plans.insert(stem_id.clone(), plan);
        }

        let mut group_members: BTreeMap<String, Vec<StemId>> = BTreeMap::new();
        for (stem_id, plan) in &plans {
            if let Some(group) = &plan.sync_group {
                group_members
                    .entry(group.clone())
                    .or_default()
                    .push(stem_id.clone());
            }
        }

        let mut group_synced_end_frames = BTreeMap::new();
        for (group_name, members) in &group_members {
            let mode = match self.group_sync_modes.get(group_name) {
                Some(m) => *m,
                None => StemGroupSyncMode::IndependentPerStem,
            };
            match mode {
                StemGroupSyncMode::IndependentPerStem => {}
                StemGroupSyncMode::LockToLongestTail
                | StemGroupSyncMode::LockToLongestWithMinFloor { .. } => {
                    let mut target_end = 0_u64;
                    for member_id in members {
                        if let Some(plan) = plans.get(member_id) {
                            let mut candidate = plan.trim_end_frame;
                            if let StemGroupSyncMode::LockToLongestWithMinFloor { min_tail_ms } =
                                mode
                                && let Some(buf) = self.stems.get(member_id)
                            {
                                let floor_frames =
                                    ms_to_frames(min_tail_ms as f64, buf.sample_rate_hz);
                                let floor_end = plan
                                    .nominal_end_frame
                                    .saturating_add(floor_frames)
                                    .min(plan.source_total_frames);
                                candidate = candidate.max(floor_end);
                            }
                            if candidate > target_end {
                                target_end = candidate;
                            }
                        }
                    }
                    group_synced_end_frames.insert(group_name.clone(), target_end);

                    for member_id in members {
                        if let Some(plan) = plans.get_mut(member_id) {
                            let clamped_end = target_end.min(plan.source_total_frames);
                            if clamped_end > plan.trim_end_frame {
                                let original = plan.trim_end_frame;
                                plan.trim_end_frame = clamped_end;
                                plan.trailing_trimmed_frames =
                                    plan.source_total_frames.saturating_sub(clamped_end);
                                if let Some(buf) = self.stems.get(member_id) {
                                    let ext = clamped_end.saturating_sub(plan.nominal_end_frame);
                                    plan.tail_profile.tail_extension_frames = ext;
                                    plan.tail_profile.tail_extension_ms =
                                        frames_to_ms(ext, buf.sample_rate_hz);
                                }
                                plan.warnings.push(TrimWarning::SyncGroupExtendedTail {
                                    stem_id: member_id.clone(),
                                    group_name: group_name.clone(),
                                    original_end_frame: original,
                                    synced_end_frame: clamped_end,
                                });
                                plan.plan_fingerprint = compute_plan_fingerprint(plan);
                            }
                        }
                    }
                }
            }
        }

        let mut silent_stems = BTreeSet::new();
        let mut capped_stems = BTreeSet::new();
        let mut total_source_frames = 0_u64;
        let mut total_output_frames = 0_u64;
        let mut total_saved_frames = 0_u64;
        let mut estimated_saved_bytes_pcm24 = 0_u64;
        let mut estimated_saved_bytes_f32 = 0_u64;
        let mut warnings = Vec::new();

        let mut hash = FNV_OFFSET_BASIS;
        for (stem_id, plan) in &plans {
            if plan.is_all_silent {
                silent_stems.insert(stem_id.clone());
            }
            if plan.tail_profile.capped_by_max_tail {
                capped_stems.insert(stem_id.clone());
            }
            let out_frames = plan.output_frames();
            let saved = plan.saved_frames();
            total_source_frames = total_source_frames.saturating_add(plan.source_total_frames);
            total_output_frames = total_output_frames.saturating_add(out_frames);
            total_saved_frames = total_saved_frames.saturating_add(saved);

            if let Some(buf) = self.stems.get(stem_id) {
                let ch = buf.channels as u64;
                estimated_saved_bytes_pcm24 = estimated_saved_bytes_pcm24
                    .saturating_add(saved.saturating_mul(ch).saturating_mul(3));
                estimated_saved_bytes_f32 = estimated_saved_bytes_f32
                    .saturating_add(saved.saturating_mul(ch).saturating_mul(4));
            }
            warnings.extend(plan.warnings.iter().cloned());
            fnv_mix_bytes(&mut hash, stem_id.as_str().as_bytes());
            fnv_mix_bytes(&mut hash, plan.plan_fingerprint.as_bytes());
        }

        Ok(BatchTrimReport {
            plans,
            group_synced_end_frames,
            silent_stems,
            capped_stems,
            total_source_frames,
            total_output_frames,
            total_saved_frames,
            estimated_saved_bytes_pcm24,
            estimated_saved_bytes_f32,
            warnings,
            session_fingerprint: format!("batch-tail-v1:{:016x}", hash),
        })
    }

    pub fn execute_all(&self) -> Result<BTreeMap<StemId, TrimmedStemOutput>, TailTrimError> {
        let report = self.plan_all()?;
        let mut outputs = BTreeMap::new();
        for (stem_id, plan) in &report.plans {
            let buffer = match self.stems.get(stem_id) {
                Some(b) => b,
                None => {
                    return Err(TailTrimError::StemNotFound {
                        stem_id: stem_id.to_string(),
                    });
                }
            };
            let trimmed = apply_trim_plan(buffer, plan)?;
            outputs.insert(stem_id.clone(), trimmed);
        }
        Ok(outputs)
    }
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return SILENCE_FLOOR_DBFS;
    }
    let db = 20.0 * amplitude.abs().log10();
    if db < SILENCE_FLOOR_DBFS {
        SILENCE_FLOOR_DBFS
    } else {
        db
    }
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() || dbfs <= SILENCE_FLOOR_DBFS {
        return 0.0;
    }
    10.0_f64.powf(dbfs / 20.0)
}

pub fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    ((ms * (sample_rate_hz as f64)) / 1000.0).round() as u64
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    ((frames as f64) * 1000.0) / (sample_rate_hz as f64)
}

pub fn analyze_window_frames(
    buffer: &StemAudioBuffer,
    policy: &StemTailTrimPolicy,
) -> Result<Vec<WindowEnergyFrame>, TailTrimError> {
    buffer.validate()?;
    policy.validate()?;
    if buffer.sample_rate_hz != policy.window.sample_rate_hz {
        return Err(TailTrimError::SampleRateMismatch {
            stem_id: buffer.stem_id.to_string(),
            buffer_rate_hz: buffer.sample_rate_hz,
            policy_rate_hz: policy.window.sample_rate_hz,
        });
    }

    let total_frames = buffer.total_frames() as usize;
    if total_frames == 0 {
        return Ok(Vec::new());
    }

    let win_len = policy.window.window_frames().min(total_frames).max(1);
    let hop_len = policy.window.hop_frames().max(1);
    let channels = buffer.channels as usize;

    let mut frames = Vec::new();
    let mut start = 0_usize;
    let mut currently_active = false;

    loop {
        let end = (start + win_len).min(total_frames);
        let count = end - start;
        let mut ch_peaks = Vec::with_capacity(channels);
        let mut ch_rms_sq = Vec::with_capacity(channels);
        let mut ch_true_peaks = Vec::with_capacity(channels);
        let mut max_dc_offset = 0.0_f64;

        for c in 0..channels {
            let mut sum = 0.0_f64;
            for f in start..end {
                sum += buffer.interleaved_samples[f * channels + c];
            }
            let mean = sum / (count as f64);
            if mean.abs() > max_dc_offset {
                max_dc_offset = mean.abs();
            }
            let dc = if policy.window.dc_offset_compensate {
                mean
            } else {
                0.0
            };

            let mut peak = 0.0_f64;
            let mut sum_sq = 0.0_f64;
            let mut true_peak = 0.0_f64;

            for f in start..end {
                let s = buffer.interleaved_samples[f * channels + c] - dc;
                let a = s.abs();
                if a > peak {
                    peak = a;
                }
                if a > true_peak {
                    true_peak = a;
                }
                sum_sq += s * s;

                if f > start && f + 2 < end {
                    let y0 = buffer.interleaved_samples[(f - 1) * channels + c] - dc;
                    let y1 = s;
                    let y2 = buffer.interleaved_samples[(f + 1) * channels + c] - dc;
                    let y3 = buffer.interleaved_samples[(f + 2) * channels + c] - dc;
                    let mid = (-y0 + 9.0 * y1 + 9.0 * y2 - y3) / 16.0;
                    if mid.abs() > true_peak {
                        true_peak = mid.abs();
                    }
                }
            }

            ch_peaks.push(peak);
            ch_rms_sq.push(sum_sq / (count as f64));
            ch_true_peaks.push(true_peak);
        }

        let (peak_db, rms_db, true_peak_db) = combine_channel_metrics(
            &ch_peaks,
            &ch_rms_sq,
            &ch_true_peaks,
            policy.threshold.channel_combine,
        );

        let effective_threshold = if currently_active {
            policy.threshold.silence_threshold_dbfs
        } else {
            policy.threshold.reopen_threshold_dbfs()
        };

        let is_active = evaluate_metric_active(
            policy.threshold.metric,
            peak_db,
            rms_db,
            true_peak_db,
            effective_threshold,
        );
        currently_active = is_active;

        frames.push(WindowEnergyFrame {
            start_frame: start as u64,
            end_frame: end as u64,
            peak_dbfs: peak_db,
            rms_dbfs: rms_db,
            true_peak_approx_dbfs: true_peak_db,
            dc_offset_max: max_dc_offset,
            is_active,
        });

        if end >= total_frames {
            break;
        }
        start = start.saturating_add(hop_len);
    }

    Ok(frames)
}

pub fn plan_stem_tail_trim(
    buffer: &StemAudioBuffer,
    policy: &StemTailTrimPolicy,
) -> Result<StemTrimPlan, TailTrimError> {
    let windows = analyze_window_frames(buffer, policy)?;
    let total_frames = buffer.total_frames();
    let mut warnings = Vec::new();

    let mut max_dc_seen = 0.0_f64;
    for w in &windows {
        if w.dc_offset_max > max_dc_seen {
            max_dc_seen = w.dc_offset_max;
        }
    }
    let dc_offset_warning = max_dc_seen >= DC_WARNING_THRESHOLD;
    if dc_offset_warning {
        warnings.push(TrimWarning::DcOffsetDetected {
            stem_id: buffer.stem_id.clone(),
            max_dc_offset: max_dc_seen,
        });
    }

    let first_active_frame = windows.iter().find(|w| w.is_active).map(|w| w.start_frame);
    let last_active_frame = detect_tail_end_frame(
        &windows,
        policy.window.hold_frames(),
        buffer.nominal_end_frame,
    );

    let is_all_silent = first_active_frame.is_none() || last_active_frame.is_none();

    if is_all_silent {
        if matches!(
            policy.guard.full_silence_policy,
            FullSilencePolicy::RejectAsError
        ) {
            return Err(TailTrimError::FullSilenceRejected {
                stem_id: buffer.stem_id.to_string(),
            });
        }
        warnings.push(TrimWarning::FullSilenceStem {
            stem_id: buffer.stem_id.clone(),
            policy_applied: policy.guard.full_silence_policy,
        });
        let (trim_start, trim_end) = match policy.guard.full_silence_policy {
            FullSilencePolicy::KeepMinimalFrame => {
                if total_frames == 0 {
                    (0, 0)
                } else {
                    let s = buffer.nominal_start_frame.min(total_frames - 1);
                    (s, (s + 1).min(total_frames))
                }
            }
            FullSilencePolicy::KeepNominalRange => {
                (buffer.nominal_start_frame, buffer.nominal_end_frame)
            }
            FullSilencePolicy::EmitEmptyMarker => {
                (buffer.nominal_start_frame, buffer.nominal_start_frame)
            }
            FullSilencePolicy::RejectAsError => {
                (buffer.nominal_start_frame, buffer.nominal_start_frame)
            }
        };

        let tail_profile = TailDecayProfile {
            nominal_end_dbfs: SILENCE_FLOOR_DBFS,
            tail_end_dbfs: SILENCE_FLOOR_DBFS,
            estimated_rt60_ms: None,
            tail_extension_frames: 0,
            tail_extension_ms: 0.0,
            capped_by_max_tail: false,
            dc_offset_warning,
        };

        let mut plan = StemTrimPlan {
            stem_id: buffer.stem_id.clone(),
            role: buffer.role,
            sync_group: buffer.sync_group.clone(),
            source_total_frames: total_frames,
            nominal_start_frame: buffer.nominal_start_frame,
            nominal_end_frame: buffer.nominal_end_frame,
            detected_first_active_frame: None,
            detected_last_active_frame: None,
            trim_start_frame: trim_start,
            trim_end_frame: trim_end,
            leading_trimmed_frames: trim_start,
            trailing_trimmed_frames: total_frames.saturating_sub(trim_end),
            fade_in_frames: 0,
            fade_out_frames: 0,
            fade_curve: policy.guard.fade_curve,
            is_all_silent: true,
            tail_profile,
            warnings,
            plan_fingerprint: String::new(),
        };
        plan.plan_fingerprint = compute_plan_fingerprint(&plan);
        return Ok(plan);
    }

    let first_active = match first_active_frame {
        Some(v) => v,
        None => 0,
    };
    let last_active = match last_active_frame {
        Some(v) => v,
        None => buffer.nominal_end_frame,
    };

    let preroll_frames = ms_to_frames(policy.guard.leading_preroll_ms, buffer.sample_rate_hz);
    let postroll_frames = ms_to_frames(policy.guard.trailing_postroll_ms, buffer.sample_rate_hz);
    let max_tail_frames = ms_to_frames(policy.guard.max_tail_extension_ms, buffer.sample_rate_hz);

    let raw_start = if policy.guard.trim_leading_silence {
        first_active.saturating_sub(preroll_frames)
    } else {
        buffer.nominal_start_frame
    };

    let raw_end = if policy.guard.trim_trailing_silence {
        last_active
            .saturating_add(postroll_frames)
            .min(total_frames)
    } else {
        total_frames
    };

    let max_allowed_end = buffer
        .nominal_end_frame
        .saturating_add(max_tail_frames)
        .min(total_frames);

    let mut capped_by_max_tail = false;
    let mut force_fade_out = false;
    let mut post_cap_end = raw_end;
    if raw_end > max_allowed_end {
        warnings.push(TrimWarning::MaxTailCapReached {
            stem_id: buffer.stem_id.clone(),
            requested_end_frame: raw_end,
            capped_end_frame: max_allowed_end,
        });
        match policy.guard.tail_cap_behavior {
            TailCapBehavior::ClampWithFadeOut => {
                post_cap_end = max_allowed_end;
                capped_by_max_tail = true;
                force_fade_out = true;
            }
            TailCapBehavior::ClampHard => {
                post_cap_end = max_allowed_end;
                capped_by_max_tail = true;
            }
            TailCapBehavior::WarnOnly => {
                capped_by_max_tail = false;
            }
        }
    }

    let (snapped_start, start_zc_fallback) =
        snap_boundary_frame(buffer, raw_start, &policy.guard, true, 0, post_cap_end);
    if start_zc_fallback {
        warnings.push(TrimWarning::ZeroCrossingFallback {
            stem_id: buffer.stem_id.clone(),
            requested_frame: raw_start,
        });
    }

    let (snapped_end, end_zc_fallback) = snap_boundary_frame(
        buffer,
        post_cap_end,
        &policy.guard,
        false,
        snapped_start,
        total_frames,
    );
    if end_zc_fallback {
        warnings.push(TrimWarning::ZeroCrossingFallback {
            stem_id: buffer.stem_id.clone(),
            requested_frame: post_cap_end,
        });
    }

    let trim_start = snapped_start.min(total_frames);
    let trim_end = snapped_end.max(trim_start).min(total_frames);
    let out_len = trim_end.saturating_sub(trim_start);

    let req_fade_in = if policy.guard.trim_leading_silence && trim_start > 0 {
        ms_to_frames(policy.guard.fade_in_ms, buffer.sample_rate_hz)
    } else {
        0
    };
    let req_fade_out =
        if (policy.guard.trim_trailing_silence && trim_end < total_frames) || force_fade_out {
            ms_to_frames(policy.guard.fade_out_ms, buffer.sample_rate_hz)
        } else {
            0
        };

    let (fade_in_frames, fade_out_frames) =
        clamp_fades_to_length(req_fade_in, req_fade_out, out_len);
    let total_req_fade = req_fade_in.saturating_add(req_fade_out);
    let total_act_fade = fade_in_frames.saturating_add(fade_out_frames);
    if total_act_fade < total_req_fade {
        warnings.push(TrimWarning::FadeShortenedToFit {
            stem_id: buffer.stem_id.clone(),
            requested_frames: total_req_fade,
            actual_frames: total_act_fade,
        });
    }

    let tail_profile = build_tail_decay_profile(
        &windows,
        buffer.nominal_end_frame,
        trim_end,
        buffer.sample_rate_hz,
        capped_by_max_tail,
        dc_offset_warning,
    );

    let mut plan = StemTrimPlan {
        stem_id: buffer.stem_id.clone(),
        role: buffer.role,
        sync_group: buffer.sync_group.clone(),
        source_total_frames: total_frames,
        nominal_start_frame: buffer.nominal_start_frame,
        nominal_end_frame: buffer.nominal_end_frame,
        detected_first_active_frame: Some(first_active),
        detected_last_active_frame: Some(last_active),
        trim_start_frame: trim_start,
        trim_end_frame: trim_end,
        leading_trimmed_frames: trim_start,
        trailing_trimmed_frames: total_frames.saturating_sub(trim_end),
        fade_in_frames,
        fade_out_frames,
        fade_curve: policy.guard.fade_curve,
        is_all_silent: false,
        tail_profile,
        warnings,
        plan_fingerprint: String::new(),
    };
    plan.plan_fingerprint = compute_plan_fingerprint(&plan);
    Ok(plan)
}

pub fn apply_trim_plan(
    buffer: &StemAudioBuffer,
    plan: &StemTrimPlan,
) -> Result<TrimmedStemOutput, TailTrimError> {
    buffer.validate()?;
    let total = buffer.total_frames();
    if plan.trim_start_frame > plan.trim_end_frame || plan.trim_end_frame > total {
        return Err(TailTrimError::InvalidTrimBounds {
            stem_id: buffer.stem_id.to_string(),
            trim_start: plan.trim_start_frame,
            trim_end: plan.trim_end_frame,
            total_frames: total,
        });
    }

    let channels = buffer.channels as usize;
    let out_frames = plan.trim_end_frame - plan.trim_start_frame;
    let mut samples = Vec::with_capacity((out_frames as usize).saturating_mul(channels));

    let fade_in = plan.fade_in_frames.min(out_frames);
    let fade_out = plan.fade_out_frames.min(out_frames);
    let fade_out_start = out_frames.saturating_sub(fade_out);

    let mut peak = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut hash = FNV_OFFSET_BASIS;

    for local_f in 0..out_frames {
        let src_f = (plan.trim_start_frame + local_f) as usize;
        let mut gain = 1.0_f64;
        if fade_in > 0 && local_f < fade_in {
            let p = if fade_in == 1 {
                1.0
            } else {
                (local_f as f64) / ((fade_in - 1) as f64)
            };
            gain *= plan.fade_curve.gain_at(p, true);
        }
        if fade_out > 0 && local_f >= fade_out_start {
            let rel = local_f - fade_out_start;
            let p = if fade_out == 1 {
                1.0
            } else {
                (rel as f64) / ((fade_out - 1) as f64)
            };
            gain *= plan.fade_curve.gain_at(p, false);
        }

        for c in 0..channels {
            let raw = buffer.interleaved_samples[src_f * channels + c];
            let s = normalize_zero(raw * gain);
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            sum_sq += s * s;
            let quant = (s * 1_000_000.0).round() as i64;
            fnv_mix_bytes(&mut hash, &quant.to_le_bytes());
            samples.push(s);
        }
    }

    let rms = if samples.is_empty() {
        0.0
    } else {
        (sum_sq / (samples.len() as f64)).sqrt()
    };

    Ok(TrimmedStemOutput {
        stem_id: buffer.stem_id.clone(),
        sample_rate_hz: buffer.sample_rate_hz,
        channels: buffer.channels,
        output_frames: out_frames,
        interleaved_samples: samples,
        output_peak_dbfs: linear_to_dbfs(peak),
        output_rms_dbfs: linear_to_dbfs(rms),
        pcm_fingerprint: format!("pcm-v1:{:016x}", hash),
    })
}

fn validate_group_name(name: &str) -> Result<(), TailTrimError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(TailTrimError::InvalidGroupName {
            reason: String::from("分组名称不能为空"),
        });
    }
    if trimmed.len() > MAX_STEM_ID_LEN {
        return Err(TailTrimError::InvalidGroupName {
            reason: format!("分组名称长度超出上限（最大 {} 字节）", MAX_STEM_ID_LEN),
        });
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(TailTrimError::InvalidGroupName {
            reason: String::from("分组名称包含非法控制字符"),
        });
    }
    Ok(())
}

fn combine_channel_metrics(
    ch_peaks: &[f64],
    ch_rms_sq: &[f64],
    ch_true_peaks: &[f64],
    mode: MultiChannelCombineMode,
) -> (f64, f64, f64) {
    if ch_peaks.is_empty() {
        return (SILENCE_FLOOR_DBFS, SILENCE_FLOOR_DBFS, SILENCE_FLOOR_DBFS);
    }
    let mut max_peak = 0.0_f64;
    let mut max_rms_sq = 0.0_f64;
    let mut sum_rms_sq = 0.0_f64;
    let mut max_tp = 0.0_f64;

    for i in 0..ch_peaks.len() {
        if ch_peaks[i] > max_peak {
            max_peak = ch_peaks[i];
        }
        if ch_rms_sq[i] > max_rms_sq {
            max_rms_sq = ch_rms_sq[i];
        }
        sum_rms_sq += ch_rms_sq[i];
        if ch_true_peaks[i] > max_tp {
            max_tp = ch_true_peaks[i];
        }
    }

    match mode {
        MultiChannelCombineMode::MaxAcrossChannels | MultiChannelCombineMode::AllChannelsSilent => {
            (
                linear_to_dbfs(max_peak),
                linear_to_dbfs(max_rms_sq.sqrt()),
                linear_to_dbfs(max_tp),
            )
        }
        MultiChannelCombineMode::EnergySumRms => {
            let avg_rms = (sum_rms_sq / (ch_rms_sq.len() as f64)).sqrt();
            (
                linear_to_dbfs(max_peak),
                linear_to_dbfs(avg_rms),
                linear_to_dbfs(max_tp),
            )
        }
    }
}

fn evaluate_metric_active(
    metric: EnergyMetric,
    peak_db: f64,
    rms_db: f64,
    true_peak_db: f64,
    threshold_db: f64,
) -> bool {
    match metric {
        EnergyMetric::PeakDbfs => peak_db >= threshold_db,
        EnergyMetric::RmsDbfs => rms_db >= threshold_db,
        EnergyMetric::TruePeakApproxDbfs => true_peak_db >= threshold_db,
        EnergyMetric::PeakAndRmsBoth => peak_db >= threshold_db || rms_db >= threshold_db,
    }
}

fn detect_tail_end_frame(
    windows: &[WindowEnergyFrame],
    hold_frames: u64,
    nominal_end_frame: u64,
) -> Option<u64> {
    let mut last_active_end: Option<u64> = None;
    let mut silent_since: Option<u64> = None;
    let mut confirmed_tail_end: Option<u64> = None;

    for w in windows {
        if w.is_active {
            last_active_end = Some(w.end_frame);
            silent_since = None;
            confirmed_tail_end = None;
        } else if let Some(active_end) = last_active_end {
            let s_start = match silent_since {
                Some(v) => v,
                None => {
                    silent_since = Some(w.start_frame);
                    w.start_frame
                }
            };
            if w.end_frame >= nominal_end_frame
                && w.end_frame.saturating_sub(s_start) >= hold_frames
                && confirmed_tail_end.is_none()
            {
                confirmed_tail_end = Some(active_end);
            }
        }
    }

    match confirmed_tail_end {
        Some(v) => Some(v),
        None => last_active_end,
    }
}

fn snap_boundary_frame(
    buffer: &StemAudioBuffer,
    target_frame: u64,
    guard: &TrimGuardSpec,
    is_start: bool,
    min_bound: u64,
    max_bound: u64,
) -> (u64, bool) {
    let clamped = target_frame.clamp(min_bound, max_bound);
    match guard.snap_mode {
        BoundarySnapMode::ExactSample => (clamped, false),
        BoundarySnapMode::FrameBlockAlign => {
            let block = guard.snap_block_frames.max(1) as u64;
            let aligned = if is_start {
                (clamped / block) * block
            } else {
                clamped.div_ceil(block).saturating_mul(block)
            };
            (aligned.clamp(min_bound, max_bound), false)
        }
        BoundarySnapMode::BeatGridQuantize => {
            let beat_frames = ((buffer.sample_rate_hz as f64) * 60.0 / guard.tempo_bpm)
                .round()
                .max(1.0) as u64;
            let aligned = if is_start {
                (clamped / beat_frames) * beat_frames
            } else {
                clamped.div_ceil(beat_frames).saturating_mul(beat_frames)
            };
            (aligned.clamp(min_bound, max_bound), false)
        }
        BoundarySnapMode::BarGridQuantize => {
            let bar_frames =
                ((buffer.sample_rate_hz as f64) * 60.0 * (guard.beats_per_bar.max(1) as f64)
                    / guard.tempo_bpm)
                    .round()
                    .max(1.0) as u64;
            let aligned = if is_start {
                (clamped / bar_frames) * bar_frames
            } else {
                clamped.div_ceil(bar_frames).saturating_mul(bar_frames)
            };
            (aligned.clamp(min_bound, max_bound), false)
        }
        BoundarySnapMode::ZeroCrossingForward => {
            let radius = ms_to_frames(guard.zero_crossing_search_ms, buffer.sample_rate_hz);
            let search_end = clamped.saturating_add(radius).min(max_bound);
            match find_zero_crossing_range(buffer, clamped, search_end, false) {
                Some(z) => (z, false),
                None => (clamped, radius > 0),
            }
        }
        BoundarySnapMode::ZeroCrossingNearest => {
            let radius = ms_to_frames(guard.zero_crossing_search_ms, buffer.sample_rate_hz);
            let search_start = clamped.saturating_sub(radius).max(min_bound);
            let search_end = clamped.saturating_add(radius).min(max_bound);
            match find_zero_crossing_nearest(buffer, clamped, search_start, search_end) {
                Some(z) => (z, false),
                None => (clamped, radius > 0),
            }
        }
    }
}

fn is_zero_crossing_at(buffer: &StemAudioBuffer, frame: u64) -> bool {
    let total = buffer.total_frames();
    if frame == 0 || frame >= total {
        return false;
    }
    let ch = buffer.channels;
    let mut prev_sum = 0.0_f64;
    let mut curr_sum = 0.0_f64;
    for c in 0..ch {
        prev_sum += buffer.sample_at(frame - 1, c);
        curr_sum += buffer.sample_at(frame, c);
    }
    (prev_sum <= 0.0 && curr_sum >= 0.0) || (prev_sum >= 0.0 && curr_sum <= 0.0)
}

fn find_zero_crossing_range(
    buffer: &StemAudioBuffer,
    start: u64,
    end: u64,
    reverse: bool,
) -> Option<u64> {
    if start >= end {
        return None;
    }
    if reverse {
        let mut f = end;
        while f > start {
            if is_zero_crossing_at(buffer, f) {
                return Some(f);
            }
            f -= 1;
        }
    } else {
        for f in start..=end {
            if is_zero_crossing_at(buffer, f) {
                return Some(f);
            }
        }
    }
    None
}

fn find_zero_crossing_nearest(
    buffer: &StemAudioBuffer,
    center: u64,
    min_f: u64,
    max_f: u64,
) -> Option<u64> {
    let max_dist = center
        .saturating_sub(min_f)
        .max(max_f.saturating_sub(center));
    for d in 0..=max_dist {
        if d == 0 {
            if is_zero_crossing_at(buffer, center) {
                return Some(center);
            }
        } else {
            let right = center.saturating_add(d);
            if right <= max_f && is_zero_crossing_at(buffer, right) {
                return Some(right);
            }
            if center >= d {
                let left = center - d;
                if left >= min_f && is_zero_crossing_at(buffer, left) {
                    return Some(left);
                }
            }
        }
    }
    None
}

fn clamp_fades_to_length(req_in: u64, req_out: u64, total_len: u64) -> (u64, u64) {
    if total_len == 0 {
        return (0, 0);
    }
    let sum = req_in.saturating_add(req_out);
    if sum <= total_len {
        return (req_in, req_out);
    }
    if sum == 0 {
        return (0, 0);
    }
    let actual_in = ((req_in as u128) * (total_len as u128) / (sum as u128)) as u64;
    let actual_out = total_len.saturating_sub(actual_in);
    (actual_in, actual_out)
}

fn build_tail_decay_profile(
    windows: &[WindowEnergyFrame],
    nominal_end_frame: u64,
    trim_end_frame: u64,
    sample_rate_hz: u32,
    capped_by_max_tail: bool,
    dc_offset_warning: bool,
) -> TailDecayProfile {
    let nominal_end_dbfs = nearest_window_rms(windows, nominal_end_frame);
    let tail_end_dbfs = nearest_window_rms(windows, trim_end_frame.saturating_sub(1));
    let tail_extension_frames = trim_end_frame.saturating_sub(nominal_end_frame);
    let tail_extension_ms = frames_to_ms(tail_extension_frames, sample_rate_hz);

    let estimated_rt60_ms =
        estimate_rt60_ms(windows, nominal_end_frame, trim_end_frame, sample_rate_hz);

    TailDecayProfile {
        nominal_end_dbfs,
        tail_end_dbfs,
        estimated_rt60_ms,
        tail_extension_frames,
        tail_extension_ms,
        capped_by_max_tail,
        dc_offset_warning,
    }
}

fn nearest_window_rms(windows: &[WindowEnergyFrame], frame: u64) -> f64 {
    let mut best_db = SILENCE_FLOOR_DBFS;
    let mut best_dist = u64::MAX;
    for w in windows {
        let mid = w.start_frame + (w.end_frame.saturating_sub(w.start_frame) / 2);
        let dist = mid.abs_diff(frame);
        if dist < best_dist {
            best_dist = dist;
            best_db = w.rms_dbfs;
        }
    }
    best_db
}

fn estimate_rt60_ms(
    windows: &[WindowEnergyFrame],
    nominal_end_frame: u64,
    trim_end_frame: u64,
    sample_rate_hz: u32,
) -> Option<f64> {
    if trim_end_frame <= nominal_end_frame || sample_rate_hz == 0 {
        return None;
    }
    let mut points = Vec::new();
    for w in windows {
        if w.start_frame >= nominal_end_frame
            && w.end_frame <= trim_end_frame
            && w.rms_dbfs > SILENCE_FLOOR_DBFS + 5.0
        {
            let t_ms = frames_to_ms(w.start_frame - nominal_end_frame, sample_rate_hz);
            points.push((t_ms, w.rms_dbfs));
        }
    }
    if points.len() < 3 {
        return None;
    }

    let n = points.len() as f64;
    let mut sum_x = 0.0_f64;
    let mut sum_y = 0.0_f64;
    for (x, y) in &points {
        sum_x += *x;
        sum_y += *y;
    }
    let mean_x = sum_x / n;
    let mean_y = sum_y / n;

    let mut cov = 0.0_f64;
    let mut var = 0.0_f64;
    for (x, y) in &points {
        let dx = *x - mean_x;
        cov += dx * (*y - mean_y);
        var += dx * dx;
    }
    if var <= 1e-9 {
        return None;
    }
    let slope_db_per_ms = cov / var;
    if slope_db_per_ms >= -1e-6 {
        return None;
    }
    let rt60 = -60.0 / slope_db_per_ms;
    if rt60.is_finite() && rt60 > 0.0 && rt60 <= 600_000.0 {
        Some(rt60)
    } else {
        None
    }
}

fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn fnv_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= *b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_plan_fingerprint(plan: &StemTrimPlan) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    fnv_mix_bytes(&mut hash, plan.stem_id.as_str().as_bytes());
    fnv_mix_bytes(&mut hash, &[plan.role.code_u8()]);
    fnv_mix_bytes(&mut hash, &plan.source_total_frames.to_le_bytes());
    fnv_mix_bytes(&mut hash, &plan.nominal_start_frame.to_le_bytes());
    fnv_mix_bytes(&mut hash, &plan.nominal_end_frame.to_le_bytes());
    fnv_mix_bytes(&mut hash, &plan.trim_start_frame.to_le_bytes());
    fnv_mix_bytes(&mut hash, &plan.trim_end_frame.to_le_bytes());
    fnv_mix_bytes(&mut hash, &plan.fade_in_frames.to_le_bytes());
    fnv_mix_bytes(&mut hash, &plan.fade_out_frames.to_le_bytes());
    fnv_mix_bytes(&mut hash, &[plan.fade_curve.code_u8()]);
    fnv_mix_bytes(&mut hash, &[u8::from(plan.is_all_silent)]);
    format!("tail-v1:{:016x}", hash)
}

#[cfg(test)]
mod tests;
