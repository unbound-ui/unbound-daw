use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MAX_DRIFT_HISTORY_SAMPLES: usize = 128;
const MAX_AUDIT_LOG_ENTRIES: usize = 256;
const MAX_CHANNEL_COUNT: usize = 32;
const MAX_CUE_SCHEDULE_SIZE: usize = 4096;
const MICROS_PER_SECOND: i128 = 1_000_000;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const PPM_SCALE: f64 = 1_000_000.0;
const DEFAULT_ACQUIRE_FRAMES: u32 = 8;
const DEFAULT_HOLDOVER_LIMIT_FRAMES: u32 = 30;
const DEFAULT_LOCK_THRESHOLD_US: f64 = 1_500.0;
const DEFAULT_RESYNC_THRESHOLD_US: f64 = 25_000.0;
const DEFAULT_DROP_BUDGET_MS: f64 = 16.67;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoSyncError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidFrameRate {
        numerator: u32,
        denominator: u32,
    },
    InvalidBufferSize {
        frames: u32,
    },
    InvalidResolution {
        width: u32,
        height: u32,
    },
    InvalidTimecode {
        text: String,
        reason: String,
    },
    InvalidChannelId {
        channel_id: String,
    },
    DuplicateChannelId {
        channel_id: String,
    },
    ChannelNotFound {
        channel_id: String,
    },
    ChannelLimitExceeded {
        max_channels: usize,
    },
    InvalidChannelTransition {
        channel_id: String,
        from: ChannelLifecycleState,
        to: ChannelLifecycleState,
    },
    BackupChannelInvalid {
        primary_id: String,
        backup_id: String,
        reason: String,
    },
    InvalidCueId {
        cue_id: String,
    },
    DuplicateCueId {
        cue_id: String,
    },
    CueNotFound {
        cue_id: String,
    },
    CueLimitExceeded {
        max_cues: usize,
    },
    InvalidCueTiming {
        cue_id: String,
        reason: String,
    },
    NonFiniteParameter {
        field: String,
    },
    InvalidConfig {
        field: String,
        reason: String,
    },
    ClockRegression {
        previous_sample: u64,
        current_sample: u64,
    },
}

impl fmt::Display for VideoSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "不支持的音频采样率：{} Hz", rate_hz)
            }
            Self::InvalidFrameRate {
                numerator,
                denominator,
            } => {
                write!(f, "无效的视频帧率分数：{}/{}", numerator, denominator)
            }
            Self::InvalidBufferSize { frames } => {
                write!(f, "无效的音频缓冲区帧数：{}", frames)
            }
            Self::InvalidResolution { width, height } => {
                write!(f, "无效的视频分辨率：{}x{}", width, height)
            }
            Self::InvalidTimecode { text, reason } => {
                write!(f, "无效的时间码「{}」：{}", text, reason)
            }
            Self::InvalidChannelId { channel_id } => {
                write!(f, "无效的输出通道标识：「{}」", channel_id)
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "输出通道标识重复：「{}」", channel_id)
            }
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到输出通道：「{}」", channel_id)
            }
            Self::ChannelLimitExceeded { max_channels } => {
                write!(f, "输出通道数量超出上限：最多 {} 路", max_channels)
            }
            Self::InvalidChannelTransition {
                channel_id,
                from,
                to,
            } => {
                write!(
                    f,
                    "输出通道「{}」状态迁移非法：无法从 {} 切换至 {}",
                    channel_id,
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::BackupChannelInvalid {
                primary_id,
                backup_id,
                reason,
            } => {
                write!(
                    f,
                    "主通道「{}」绑定备用通道「{}」失败：{}",
                    primary_id, backup_id, reason
                )
            }
            Self::InvalidCueId { cue_id } => {
                write!(f, "无效的字幕或视觉 Cue 标识：「{}」", cue_id)
            }
            Self::DuplicateCueId { cue_id } => {
                write!(f, "字幕或视觉 Cue 标识重复：「{}」", cue_id)
            }
            Self::CueNotFound { cue_id } => {
                write!(f, "未找到字幕或视觉 Cue：「{}」", cue_id)
            }
            Self::CueLimitExceeded { max_cues } => {
                write!(f, "Cue 调度队列数量超出上限：最多 {} 条", max_cues)
            }
            Self::InvalidCueTiming { cue_id, reason } => {
                write!(f, "Cue「{}」触发时序非法：{}", cue_id, reason)
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数「{}」包含非有限数值（NaN 或无穷大）", field)
            }
            Self::InvalidConfig { field, reason } => {
                write!(f, "配置项「{}」无效：{}", field, reason)
            }
            Self::ClockRegression {
                previous_sample,
                current_sample,
            } => {
                write!(
                    f,
                    "检测到音频采样时钟回退：当前 {} 小于上一帧 {}",
                    current_sample, previous_sample
                )
            }
        }
    }
}

impl std::error::Error for VideoSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VideoFrameRatePreset {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97Ndf,
    Fps29_97Df,
    Fps30,
    Fps50,
    Fps59_94,
    Fps60,
    Fps120,
}

impl VideoFrameRatePreset {
    pub fn to_spec(self) -> FrameRateSpec {
        match self {
            Self::Fps23_976 => FrameRateSpec {
                numerator: 24_000,
                denominator: 1_001,
                drop_frame: false,
            },
            Self::Fps24 => FrameRateSpec {
                numerator: 24,
                denominator: 1,
                drop_frame: false,
            },
            Self::Fps25 => FrameRateSpec {
                numerator: 25,
                denominator: 1,
                drop_frame: false,
            },
            Self::Fps29_97Ndf => FrameRateSpec {
                numerator: 30_000,
                denominator: 1_001,
                drop_frame: false,
            },
            Self::Fps29_97Df => FrameRateSpec {
                numerator: 30_000,
                denominator: 1_001,
                drop_frame: true,
            },
            Self::Fps30 => FrameRateSpec {
                numerator: 30,
                denominator: 1,
                drop_frame: false,
            },
            Self::Fps50 => FrameRateSpec {
                numerator: 50,
                denominator: 1,
                drop_frame: false,
            },
            Self::Fps59_94 => FrameRateSpec {
                numerator: 60_000,
                denominator: 1_001,
                drop_frame: false,
            },
            Self::Fps60 => FrameRateSpec {
                numerator: 60,
                denominator: 1,
                drop_frame: false,
            },
            Self::Fps120 => FrameRateSpec {
                numerator: 120,
                denominator: 1,
                drop_frame: false,
            },
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976 fps（电影 NTSC）",
            Self::Fps24 => "24 fps（电影标准）",
            Self::Fps25 => "25 fps（PAL 广电）",
            Self::Fps29_97Ndf => "29.97 fps 非丢帧",
            Self::Fps29_97Df => "29.97 fps 丢帧",
            Self::Fps30 => "30 fps（整数帧率）",
            Self::Fps50 => "50 fps（PAL 高帧率）",
            Self::Fps59_94 => "59.94 fps（NTSC 高帧率）",
            Self::Fps60 => "60 fps（演出高帧率）",
            Self::Fps120 => "120 fps（超低延迟舞台）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRateSpec {
    pub numerator: u32,
    pub denominator: u32,
    pub drop_frame: bool,
}

impl FrameRateSpec {
    pub fn new(numerator: u32, denominator: u32, drop_frame: bool) -> Result<Self, VideoSyncError> {
        if numerator == 0 || denominator == 0 {
            return Err(VideoSyncError::InvalidFrameRate {
                numerator,
                denominator,
            });
        }
        let fps = f64::from(numerator) / f64::from(denominator);
        if !(1.0..=240.0).contains(&fps) {
            return Err(VideoSyncError::InvalidFrameRate {
                numerator,
                denominator,
            });
        }
        if drop_frame && !(numerator == 30_000 && denominator == 1_001) {
            return Err(VideoSyncError::InvalidFrameRate {
                numerator,
                denominator,
            });
        }
        let divisor = gcd_u32(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
            drop_frame,
        })
    }

    pub fn fps_f64(&self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }

    pub fn nominal_fps(&self) -> u32 {
        (self.numerator + self.denominator / 2) / self.denominator
    }

    pub fn frame_duration_us(&self) -> f64 {
        1_000_000.0 * f64::from(self.denominator) / f64::from(self.numerator)
    }

    pub fn frame_duration_ns(&self) -> u128 {
        (NANOS_PER_SECOND * u128::from(self.denominator)) / u128::from(self.numerator)
    }

    pub fn sample_to_frame_floor(
        &self,
        sample_pos: u64,
        sample_rate_hz: u32,
    ) -> Result<u64, VideoSyncError> {
        validate_sample_rate(sample_rate_hz)?;
        let num = u128::from(sample_pos) * u128::from(self.numerator);
        let den = u128::from(sample_rate_hz) * u128::from(self.denominator);
        Ok((num / den) as u64)
    }

    pub fn sample_to_frame_nearest(
        &self,
        sample_pos: u64,
        sample_rate_hz: u32,
    ) -> Result<u64, VideoSyncError> {
        validate_sample_rate(sample_rate_hz)?;
        let num = u128::from(sample_pos) * u128::from(self.numerator);
        let den = u128::from(sample_rate_hz) * u128::from(self.denominator);
        Ok(((num + den / 2) / den) as u64)
    }

    pub fn frame_to_sample_exact(
        &self,
        frame_index: u64,
        sample_rate_hz: u32,
    ) -> Result<u64, VideoSyncError> {
        validate_sample_rate(sample_rate_hz)?;
        let num =
            u128::from(frame_index) * u128::from(sample_rate_hz) * u128::from(self.denominator);
        let den = u128::from(self.numerator);
        Ok(((num + den / 2) / den) as u64)
    }

    pub fn samples_per_frame_f64(&self, sample_rate_hz: u32) -> Result<f64, VideoSyncError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(f64::from(sample_rate_hz) * f64::from(self.denominator) / f64::from(self.numerator))
    }

    pub fn sample_phase_error_us(
        &self,
        sample_pos: u64,
        sample_rate_hz: u32,
    ) -> Result<f64, VideoSyncError> {
        let nearest = self.sample_to_frame_nearest(sample_pos, sample_rate_hz)?;
        let ideal_sample = self.frame_to_sample_exact(nearest, sample_rate_hz)?;
        let delta_samples = i128::from(sample_pos) - i128::from(ideal_sample);
        Ok((delta_samples as f64) * (MICROS_PER_SECOND as f64) / f64::from(sample_rate_hz))
    }
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

pub fn validate_sample_rate(rate_hz: u32) -> Result<(), VideoSyncError> {
    match rate_hz {
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 => Ok(()),
        _ => Err(VideoSyncError::InvalidSampleRate { rate_hz }),
    }
}

fn validate_non_finite(value: f64, field: &str) -> Result<f64, VideoSyncError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(VideoSyncError::NonFiniteParameter {
            field: field.to_string(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeValue {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl TimecodeValue {
    pub fn from_frame_index(frame_index: u64, rate: FrameRateSpec) -> Self {
        if rate.drop_frame {
            let frames_per_hour: u64 = 107_892;
            let frames_per_10_min: u64 = 17_982;
            let frames_per_min: u64 = 1_798;
            let wrapped = frame_index % (frames_per_hour * 24);
            let hours = wrapped / frames_per_hour;
            let rem_hour = wrapped % frames_per_hour;
            let d = rem_hour / frames_per_10_min;
            let m = rem_hour % frames_per_10_min;
            let adjusted = if m < 2 {
                rem_hour + 18 * d
            } else {
                rem_hour + 18 * d + 2 * ((m - 2) / frames_per_min)
            };
            let frames = (adjusted % 30) as u8;
            let seconds = ((adjusted / 30) % 60) as u8;
            let minutes = ((adjusted / 1_800) % 60) as u8;
            Self {
                hours: hours as u8,
                minutes,
                seconds,
                frames,
                drop_frame: true,
            }
        } else {
            let nominal = u64::from(rate.nominal_fps().max(1));
            let frames_per_day = nominal * 86_400;
            let wrapped = frame_index % frames_per_day;
            let frames = (wrapped % nominal) as u8;
            let total_seconds = wrapped / nominal;
            let seconds = (total_seconds % 60) as u8;
            let minutes = ((total_seconds / 60) % 60) as u8;
            let hours = ((total_seconds / 3_600) % 24) as u8;
            Self {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame: false,
            }
        }
    }

    pub fn to_frame_index(self, rate: FrameRateSpec) -> Result<u64, VideoSyncError> {
        let nominal = rate.nominal_fps().max(1);
        if self.hours >= 24
            || self.minutes >= 60
            || self.seconds >= 60
            || u32::from(self.frames) >= nominal
        {
            return Err(VideoSyncError::InvalidTimecode {
                text: self.format_standard(),
                reason: "时、分、秒或帧字段超出允许范围".to_string(),
            });
        }
        if rate.drop_frame && self.drop_frame {
            if self.seconds == 0 && self.frames < 2 && self.minutes % 10 != 0 {
                return Err(VideoSyncError::InvalidTimecode {
                    text: self.format_standard(),
                    reason: "丢帧时间码在非整十分钟边界不允许出现 00 或 01 帧".to_string(),
                });
            }
            let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
            let dropped = 2 * (total_minutes - total_minutes / 10);
            let raw = total_minutes * 1_800 + u64::from(self.seconds) * 30 + u64::from(self.frames);
            Ok(raw - dropped)
        } else {
            let total_seconds = u64::from(self.hours) * 3_600
                + u64::from(self.minutes) * 60
                + u64::from(self.seconds);
            Ok(total_seconds * u64::from(nominal) + u64::from(self.frames))
        }
    }

    pub fn format_standard(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn parse(text: &str, rate: FrameRateSpec) -> Result<Self, VideoSyncError> {
        let trimmed = text.trim();
        let drop_frame = trimmed.contains(';');
        let normalized = trimmed.replace(';', ":");
        let parts: Vec<&str> = normalized.split(':').collect();
        if parts.len() != 4 {
            return Err(VideoSyncError::InvalidTimecode {
                text: trimmed.to_string(),
                reason: "必须符合 HH:MM:SS:FF 或 HH:MM:SS;FF 格式".to_string(),
            });
        }
        let hours = parts[0]
            .parse::<u8>()
            .map_err(|_| VideoSyncError::InvalidTimecode {
                text: trimmed.to_string(),
                reason: "小时字段无法解析".to_string(),
            })?;
        let minutes = parts[1]
            .parse::<u8>()
            .map_err(|_| VideoSyncError::InvalidTimecode {
                text: trimmed.to_string(),
                reason: "分钟字段无法解析".to_string(),
            })?;
        let seconds = parts[2]
            .parse::<u8>()
            .map_err(|_| VideoSyncError::InvalidTimecode {
                text: trimmed.to_string(),
                reason: "秒字段无法解析".to_string(),
            })?;
        let frames = parts[3]
            .parse::<u8>()
            .map_err(|_| VideoSyncError::InvalidTimecode {
                text: trimmed.to_string(),
                reason: "帧字段无法解析".to_string(),
            })?;
        let value = Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: drop_frame && rate.drop_frame,
        };
        if drop_frame && !rate.drop_frame {
            return Err(VideoSyncError::InvalidTimecode {
                text: trimmed.to_string(),
                reason: "当前视频帧率未启用丢帧模式，不应使用分号分隔符".to_string(),
            });
        }
        let _ = value.to_frame_index(rate)?;
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenlockStatus {
    FreeRun,
    Acquiring,
    Locked,
    Holdover,
    UnlockedAlert,
}

impl GenlockStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRun => "自由运行",
            Self::Acquiring => "正在锁相",
            Self::Locked => "已锁定",
            Self::Holdover => "保持过渡",
            Self::UnlockedAlert => "失锁告警",
        }
    }

    pub fn is_stable(self) -> bool {
        matches!(self, Self::Locked | Self::Holdover)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PllCorrectionAction {
    Hold,
    MicroSlew { ppm_adjustment: f64 },
    VarispeedAdjust { ratio: f64 },
    HardResync { target_frame: u64, delta_us: f64 },
}

impl PllCorrectionAction {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Hold => "保持当前相位",
            Self::MicroSlew { .. } => "微幅速率牵引",
            Self::VarispeedAdjust { .. } => "变速对齐补偿",
            Self::HardResync { .. } => "硬性帧重同步",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftFilterConfig {
    pub ema_alpha: f64,
    pub lock_threshold_us: f64,
    pub resync_threshold_us: f64,
    pub acquire_required_frames: u32,
    pub holdover_limit_frames: u32,
    pub max_ppm_slew: f64,
    pub varispeed_trigger_ppm: f64,
    pub ltc_offset_frames: i64,
}

impl Default for DriftFilterConfig {
    fn default() -> Self {
        Self {
            ema_alpha: 0.2,
            lock_threshold_us: DEFAULT_LOCK_THRESHOLD_US,
            resync_threshold_us: DEFAULT_RESYNC_THRESHOLD_US,
            acquire_required_frames: DEFAULT_ACQUIRE_FRAMES,
            holdover_limit_frames: DEFAULT_HOLDOVER_LIMIT_FRAMES,
            max_ppm_slew: 150.0,
            varispeed_trigger_ppm: 80.0,
            ltc_offset_frames: 0,
        }
    }
}

impl DriftFilterConfig {
    pub fn validate(&self) -> Result<(), VideoSyncError> {
        let alpha = validate_non_finite(self.ema_alpha, "ema_alpha")?;
        if !(0.01..=1.0).contains(&alpha) {
            return Err(VideoSyncError::InvalidConfig {
                field: "ema_alpha".to_string(),
                reason: "平滑系数必须位于 0.01 到 1.0 之间".to_string(),
            });
        }
        let lock_th = validate_non_finite(self.lock_threshold_us, "lock_threshold_us")?;
        let resync_th = validate_non_finite(self.resync_threshold_us, "resync_threshold_us")?;
        if lock_th <= 0.0 || resync_th <= lock_th {
            return Err(VideoSyncError::InvalidConfig {
                field: "lock_threshold_us/resync_threshold_us".to_string(),
                reason: "锁相阈值必须为正数且严格小于重同步阈值".to_string(),
            });
        }
        let slew = validate_non_finite(self.max_ppm_slew, "max_ppm_slew")?;
        if slew <= 0.0 || slew > 5_000.0 {
            return Err(VideoSyncError::InvalidConfig {
                field: "max_ppm_slew".to_string(),
                reason: "最大 PPM 牵引幅度必须位于 (0, 5000] 区间".to_string(),
            });
        }
        let vari = validate_non_finite(self.varispeed_trigger_ppm, "varispeed_trigger_ppm")?;
        if vari <= 0.0 {
            return Err(VideoSyncError::InvalidConfig {
                field: "varispeed_trigger_ppm".to_string(),
                reason: "变速补偿触发阈值必须大于 0".to_string(),
            });
        }
        if self.acquire_required_frames == 0 || self.holdover_limit_frames == 0 {
            return Err(VideoSyncError::InvalidConfig {
                field: "acquire_required_frames/holdover_limit_frames".to_string(),
                reason: "锁相确认帧数与保持过渡上限均须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockSampleAnchor {
    pub audio_sample_pos: u64,
    pub external_video_frame: u64,
    pub measured_phase_us: f64,
    pub has_genlock_reference: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameClockState {
    pub audio_sample_pos: u64,
    pub video_frame_index: u64,
    pub timecode: TimecodeValue,
    pub phase_error_us: f64,
    pub filtered_phase_us: f64,
    pub estimated_ppm: f64,
    pub status: GenlockStatus,
    pub correction: PllCorrectionAction,
    pub sample_rate_hz: u32,
    pub frame_rate: FrameRateSpec,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterStatistics {
    pub sample_count: usize,
    pub min_us: f64,
    pub max_us: f64,
    pub mean_us: f64,
    pub stddev_us: f64,
    pub p95_abs_us: f64,
}

impl Default for JitterStatistics {
    fn default() -> Self {
        Self {
            sample_count: 0,
            min_us: 0.0,
            max_us: 0.0,
            mean_us: 0.0,
            stddev_us: 0.0,
            p95_abs_us: 0.0,
        }
    }
}

pub struct DriftAlignmentEngine {
    sample_rate_hz: u32,
    frame_rate: FrameRateSpec,
    config: DriftFilterConfig,
    status: GenlockStatus,
    last_audio_sample: Option<u64>,
    last_phase_us: Option<f64>,
    filtered_phase_us: f64,
    estimated_ppm: f64,
    consecutive_in_lock: u32,
    consecutive_holdover: u32,
    resync_count: u64,
    phase_history_us: VecDeque<f64>,
}

impl DriftAlignmentEngine {
    pub fn new(
        sample_rate_hz: u32,
        frame_rate: FrameRateSpec,
        config: DriftFilterConfig,
    ) -> Result<Self, VideoSyncError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        Ok(Self {
            sample_rate_hz,
            frame_rate,
            config,
            status: GenlockStatus::FreeRun,
            last_audio_sample: None,
            last_phase_us: None,
            filtered_phase_us: 0.0,
            estimated_ppm: 0.0,
            consecutive_in_lock: 0,
            consecutive_holdover: 0,
            resync_count: 0,
            phase_history_us: VecDeque::with_capacity(MAX_DRIFT_HISTORY_SAMPLES),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn frame_rate(&self) -> FrameRateSpec {
        self.frame_rate
    }

    pub fn status(&self) -> GenlockStatus {
        self.status
    }

    pub fn resync_count(&self) -> u64 {
        self.resync_count
    }

    pub fn estimated_ppm(&self) -> f64 {
        self.estimated_ppm
    }

    pub fn reset(&mut self) {
        self.status = GenlockStatus::FreeRun;
        self.last_audio_sample = None;
        self.last_phase_us = None;
        self.filtered_phase_us = 0.0;
        self.estimated_ppm = 0.0;
        self.consecutive_in_lock = 0;
        self.consecutive_holdover = 0;
        self.phase_history_us.clear();
    }

    pub fn update_anchor(
        &mut self,
        anchor: ClockSampleAnchor,
    ) -> Result<FrameClockState, VideoSyncError> {
        validate_non_finite(anchor.measured_phase_us, "measured_phase_us")?;
        if let Some(prev) = self.last_audio_sample
            && anchor.audio_sample_pos < prev
        {
            return Err(VideoSyncError::ClockRegression {
                previous_sample: prev,
                current_sample: anchor.audio_sample_pos,
            });
        }

        let mapped_frame = self
            .frame_rate
            .sample_to_frame_floor(anchor.audio_sample_pos, self.sample_rate_hz)?;
        let offset_frame = if self.config.ltc_offset_frames >= 0 {
            mapped_frame.saturating_add(self.config.ltc_offset_frames as u64)
        } else {
            mapped_frame.saturating_sub(self.config.ltc_offset_frames.unsigned_abs())
        };

        if let (Some(prev_sample), Some(prev_phase)) = (self.last_audio_sample, self.last_phase_us)
        {
            let delta_samples = anchor.audio_sample_pos.saturating_sub(prev_sample);
            if delta_samples > 0 {
                let elapsed_us = (delta_samples as f64) * (MICROS_PER_SECOND as f64)
                    / f64::from(self.sample_rate_hz);
                if elapsed_us >= 1_000.0 {
                    let instant_ppm =
                        ((anchor.measured_phase_us - prev_phase) / elapsed_us) * PPM_SCALE;
                    if instant_ppm.is_finite() {
                        let clamped_ppm = instant_ppm.clamp(-5_000.0, 5_000.0);
                        self.estimated_ppm = self.estimated_ppm * (1.0 - self.config.ema_alpha)
                            + clamped_ppm * self.config.ema_alpha;
                    }
                }
            }
        }

        self.filtered_phase_us = self.filtered_phase_us * (1.0 - self.config.ema_alpha)
            + anchor.measured_phase_us * self.config.ema_alpha;

        if self.phase_history_us.len() >= MAX_DRIFT_HISTORY_SAMPLES {
            self.phase_history_us.pop_front();
        }
        self.phase_history_us.push_back(anchor.measured_phase_us);

        let abs_phase = anchor.measured_phase_us.abs();
        let correction = if !anchor.has_genlock_reference {
            self.consecutive_in_lock = 0;
            self.consecutive_holdover = self.consecutive_holdover.saturating_add(1);
            if matches!(self.status, GenlockStatus::Locked | GenlockStatus::Holdover)
                && self.consecutive_holdover <= self.config.holdover_limit_frames
            {
                self.status = GenlockStatus::Holdover;
            } else if self.status != GenlockStatus::FreeRun {
                self.status = GenlockStatus::UnlockedAlert;
            }
            PllCorrectionAction::Hold
        } else if abs_phase >= self.config.resync_threshold_us {
            self.consecutive_in_lock = 0;
            self.consecutive_holdover = 0;
            self.status = GenlockStatus::UnlockedAlert;
            self.resync_count = self.resync_count.saturating_add(1);
            self.filtered_phase_us = 0.0;
            PllCorrectionAction::HardResync {
                target_frame: anchor.external_video_frame,
                delta_us: anchor.measured_phase_us,
            }
        } else if abs_phase <= self.config.lock_threshold_us {
            self.consecutive_holdover = 0;
            self.consecutive_in_lock = self.consecutive_in_lock.saturating_add(1);
            if self.consecutive_in_lock >= self.config.acquire_required_frames {
                self.status = GenlockStatus::Locked;
            } else {
                self.status = GenlockStatus::Acquiring;
            }
            if self.estimated_ppm.abs() >= self.config.varispeed_trigger_ppm {
                let ratio = (1.0 - self.estimated_ppm / PPM_SCALE).clamp(0.995, 1.005);
                PllCorrectionAction::VarispeedAdjust { ratio }
            } else {
                PllCorrectionAction::Hold
            }
        } else {
            self.consecutive_in_lock = 0;
            self.consecutive_holdover = 0;
            self.status = GenlockStatus::Acquiring;
            let raw_slew = -(self.filtered_phase_us / 100.0);
            let ppm_adjustment =
                raw_slew.clamp(-self.config.max_ppm_slew, self.config.max_ppm_slew);
            PllCorrectionAction::MicroSlew { ppm_adjustment }
        };

        self.last_audio_sample = Some(anchor.audio_sample_pos);
        self.last_phase_us = Some(anchor.measured_phase_us);

        let effective_frame = match correction {
            PllCorrectionAction::HardResync { target_frame, .. } => target_frame,
            _ => offset_frame,
        };
        let timecode = TimecodeValue::from_frame_index(effective_frame, self.frame_rate);

        Ok(FrameClockState {
            audio_sample_pos: anchor.audio_sample_pos,
            video_frame_index: effective_frame,
            timecode,
            phase_error_us: anchor.measured_phase_us,
            filtered_phase_us: self.filtered_phase_us,
            estimated_ppm: self.estimated_ppm,
            status: self.status,
            correction,
            sample_rate_hz: self.sample_rate_hz,
            frame_rate: self.frame_rate,
        })
    }

    pub fn jitter_statistics(&self) -> JitterStatistics {
        let count = self.phase_history_us.len();
        if count == 0 {
            return JitterStatistics::default();
        }
        let mut min_us = f64::INFINITY;
        let mut max_us = f64::NEG_INFINITY;
        let mut sum = 0.0;
        let mut abs_values = Vec::with_capacity(count);
        for &val in &self.phase_history_us {
            if val < min_us {
                min_us = val;
            }
            if val > max_us {
                max_us = val;
            }
            sum += val;
            abs_values.push(val.abs());
        }
        let mean_us = sum / count as f64;
        let mut variance_sum = 0.0;
        for &val in &self.phase_history_us {
            let diff = val - mean_us;
            variance_sum += diff * diff;
        }
        let stddev_us = (variance_sum / count as f64).sqrt();
        abs_values.sort_by(|a, b| a.total_cmp(b));
        let p95_idx = ((count - 1) * 95) / 100;
        let p95_abs_us = abs_values[p95_idx];
        JitterStatistics {
            sample_count: count,
            min_us,
            max_us,
            mean_us,
            stddev_us,
            p95_abs_us,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VideoTransportProtocol {
    Ndi,
    Syphon,
    Spout,
}

impl VideoTransportProtocol {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ndi => "NDI 网络视频",
            Self::Syphon => "Syphon（macOS 共享纹理）",
            Self::Spout => "Spout（Windows 共享纹理）",
        }
    }

    pub fn base_transport_latency_ms(self) -> f64 {
        match self {
            Self::Ndi => 28.0,
            Self::Syphon => 4.5,
            Self::Spout => 4.0,
        }
    }

    pub fn is_zero_copy_gpu(self) -> bool {
        matches!(self, Self::Syphon | Self::Spout)
    }

    pub fn compression_ratio_hint(self) -> f64 {
        match self {
            Self::Ndi => 0.14,
            Self::Syphon => 1.0,
            Self::Spout => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoColorFormat {
    Uyvy,
    Bgra,
    Rgba,
    Nv12,
    P216,
}

impl VideoColorFormat {
    pub fn bytes_per_pixel_f64(self) -> f64 {
        match self {
            Self::Uyvy => 2.0,
            Self::Bgra | Self::Rgba => 4.0,
            Self::Nv12 => 1.5,
            Self::P216 => 3.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Uyvy => "UYVY 4:2:2（8位）",
            Self::Bgra => "BGRA（8位含透明）",
            Self::Rgba => "RGBA（8位含透明）",
            Self::Nv12 => "NV12 4:2:0（8位）",
            Self::P216 => "P216 4:2:2（16位 HDR）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlphaChannelMode {
    Opaque,
    Straight,
    Premultiplied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpaceTag {
    Rec709,
    Rec2020,
    Srgb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrTransferTag {
    Sdr,
    Hlg,
    Pq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoResolution {
    pub width: u32,
    pub height: u32,
}

impl VideoResolution {
    pub fn new(width: u32, height: u32) -> Result<Self, VideoSyncError> {
        if width < 64 || height < 64 || width > 7_680 || height > 4_320 {
            return Err(VideoSyncError::InvalidResolution { width, height });
        }
        if width % 2 != 0 || height % 2 != 0 {
            return Err(VideoSyncError::InvalidResolution { width, height });
        }
        Ok(Self { width, height })
    }

    pub fn hd_720p() -> Self {
        Self {
            width: 1_280,
            height: 720,
        }
    }

    pub fn fhd_1080p() -> Self {
        Self {
            width: 1_920,
            height: 1_080,
        }
    }

    pub fn uhd_4k() -> Self {
        Self {
            width: 3_840,
            height: 2_160,
        }
    }

    pub fn pixel_count(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLifecycleState {
    Unconfigured,
    Initializing,
    Ready,
    Streaming,
    Degraded,
    Reconnecting,
    Stopping,
    Stopped,
    Faulted,
}

impl ChannelLifecycleState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unconfigured => "未配置",
            Self::Initializing => "初始化中",
            Self::Ready => "就绪",
            Self::Streaming => "推流中",
            Self::Degraded => "降级运行",
            Self::Reconnecting => "重连中",
            Self::Stopping => "停止中",
            Self::Stopped => "已停止",
            Self::Faulted => "故障",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        match self {
            Self::Unconfigured => matches!(next, Self::Initializing | Self::Faulted),
            Self::Initializing => matches!(next, Self::Ready | Self::Faulted | Self::Stopped),
            Self::Ready => matches!(
                next,
                Self::Streaming | Self::Stopping | Self::Stopped | Self::Faulted
            ),
            Self::Streaming => matches!(
                next,
                Self::Degraded | Self::Reconnecting | Self::Stopping | Self::Faulted
            ),
            Self::Degraded => matches!(
                next,
                Self::Streaming | Self::Reconnecting | Self::Stopping | Self::Faulted
            ),
            Self::Reconnecting => matches!(
                next,
                Self::Ready | Self::Streaming | Self::Faulted | Self::Stopping
            ),
            Self::Stopping => matches!(next, Self::Stopped | Self::Faulted),
            Self::Stopped => matches!(next, Self::Initializing | Self::Unconfigured),
            Self::Faulted => matches!(
                next,
                Self::Initializing | Self::Reconnecting | Self::Stopped
            ),
        }
    }

    pub fn is_delivering(self) -> bool {
        matches!(self, Self::Streaming | Self::Degraded)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputChannelConfig {
    pub channel_id: String,
    pub display_name: String,
    pub protocol: VideoTransportProtocol,
    pub resolution: VideoResolution,
    pub color_format: VideoColorFormat,
    pub alpha_mode: AlphaChannelMode,
    pub color_space: ColorSpaceTag,
    pub hdr_transfer: HdrTransferTag,
    pub frame_rate: FrameRateSpec,
    pub encode_latency_ms: f64,
    pub display_latency_ms: f64,
    pub queue_capacity: usize,
    pub max_consecutive_faults: u32,
    pub network_endpoint: Option<String>,
}

impl OutputChannelConfig {
    pub fn validate(&self) -> Result<(), VideoSyncError> {
        if self.channel_id.trim().is_empty() {
            return Err(VideoSyncError::InvalidChannelId {
                channel_id: self.channel_id.clone(),
            });
        }
        let _ = VideoResolution::new(self.resolution.width, self.resolution.height)?;
        let enc = validate_non_finite(self.encode_latency_ms, "encode_latency_ms")?;
        let disp = validate_non_finite(self.display_latency_ms, "display_latency_ms")?;
        if enc < 0.0 || disp < 0.0 {
            return Err(VideoSyncError::InvalidConfig {
                field: "encode_latency_ms/display_latency_ms".to_string(),
                reason: "编码与显示延迟不能为负数".to_string(),
            });
        }
        if self.queue_capacity == 0 || self.queue_capacity > 64 {
            return Err(VideoSyncError::InvalidConfig {
                field: "queue_capacity".to_string(),
                reason: "帧缓冲队列深度必须位于 1 到 64 之间".to_string(),
            });
        }
        if self.max_consecutive_faults == 0 {
            return Err(VideoSyncError::InvalidConfig {
                field: "max_consecutive_faults".to_string(),
                reason: "最大连续故障阈值必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn total_latency_ms(&self) -> f64 {
        self.protocol.base_transport_latency_ms() + self.encode_latency_ms + self.display_latency_ms
    }

    pub fn bytes_per_frame(&self) -> u64 {
        let raw = self.resolution.pixel_count() as f64 * self.color_format.bytes_per_pixel_f64();
        raw.round() as u64
    }

    pub fn estimated_bandwidth_mbps(&self) -> f64 {
        let bits_per_sec = self.bytes_per_frame() as f64
            * 8.0
            * self.frame_rate.fps_f64()
            * self.protocol.compression_ratio_hint();
        bits_per_sec / 1_000_000.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAuditEntry {
    pub sequence: u64,
    pub frame_index: u64,
    pub channel_id: String,
    pub from_state: ChannelLifecycleState,
    pub to_state: ChannelLifecycleState,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputChannelRuntime {
    pub config: OutputChannelConfig,
    pub state: ChannelLifecycleState,
    pub backup_channel_id: Option<String>,
    pub queue_depth: usize,
    pub frames_sent: u64,
    pub frames_dropped: u64,
    pub consecutive_faults: u32,
    pub last_submitted_frame: Option<u64>,
    pub failover_triggered_count: u64,
}

impl OutputChannelRuntime {
    pub fn queue_utilization(&self) -> f64 {
        self.queue_depth as f64 / self.config.queue_capacity as f64
    }

    pub fn is_backpressured(&self) -> bool {
        self.queue_utilization() >= 0.8
    }

    pub fn drop_ratio(&self) -> f64 {
        let total = self.frames_sent.saturating_add(self.frames_dropped);
        if total == 0 {
            0.0
        } else {
            self.frames_dropped as f64 / total as f64
        }
    }
}

pub struct OutputChannelRegistry {
    channels: BTreeMap<String, OutputChannelRuntime>,
    audit_log: VecDeque<ChannelAuditEntry>,
    next_audit_seq: u64,
}

impl Default for OutputChannelRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputChannelRegistry {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
            audit_log: VecDeque::with_capacity(MAX_AUDIT_LOG_ENTRIES),
            next_audit_seq: 1,
        }
    }

    pub fn register(&mut self, config: OutputChannelConfig) -> Result<(), VideoSyncError> {
        config.validate()?;
        if self.channels.len() >= MAX_CHANNEL_COUNT {
            return Err(VideoSyncError::ChannelLimitExceeded {
                max_channels: MAX_CHANNEL_COUNT,
            });
        }
        if self.channels.contains_key(&config.channel_id) {
            return Err(VideoSyncError::DuplicateChannelId {
                channel_id: config.channel_id,
            });
        }
        let id = config.channel_id.clone();
        self.channels.insert(
            id,
            OutputChannelRuntime {
                config,
                state: ChannelLifecycleState::Unconfigured,
                backup_channel_id: None,
                queue_depth: 0,
                frames_sent: 0,
                frames_dropped: 0,
                consecutive_faults: 0,
                last_submitted_frame: None,
                failover_triggered_count: 0,
            },
        );
        Ok(())
    }

    pub fn get(&self, channel_id: &str) -> Option<&OutputChannelRuntime> {
        self.channels.get(channel_id)
    }

    pub fn channel_ids(&self) -> Vec<String> {
        self.channels.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    pub fn audit_log(&self) -> &VecDeque<ChannelAuditEntry> {
        &self.audit_log
    }

    pub fn bind_backup(&mut self, primary_id: &str, backup_id: &str) -> Result<(), VideoSyncError> {
        if primary_id == backup_id {
            return Err(VideoSyncError::BackupChannelInvalid {
                primary_id: primary_id.to_string(),
                backup_id: backup_id.to_string(),
                reason: "主通道与备用通道不能相同".to_string(),
            });
        }
        if !self.channels.contains_key(primary_id) {
            return Err(VideoSyncError::ChannelNotFound {
                channel_id: primary_id.to_string(),
            });
        }
        if !self.channels.contains_key(backup_id) {
            return Err(VideoSyncError::ChannelNotFound {
                channel_id: backup_id.to_string(),
            });
        }
        if let Some(ch) = self.channels.get_mut(primary_id) {
            ch.backup_channel_id = Some(backup_id.to_string());
        }
        Ok(())
    }

    pub fn transition(
        &mut self,
        channel_id: &str,
        to_state: ChannelLifecycleState,
        frame_index: u64,
        reason_zh: &str,
    ) -> Result<(), VideoSyncError> {
        let ch =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| VideoSyncError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                })?;
        let from_state = ch.state;
        if !from_state.can_transition_to(to_state) {
            return Err(VideoSyncError::InvalidChannelTransition {
                channel_id: channel_id.to_string(),
                from: from_state,
                to: to_state,
            });
        }
        ch.state = to_state;
        if to_state == ChannelLifecycleState::Streaming {
            ch.consecutive_faults = 0;
        }
        if to_state == ChannelLifecycleState::Stopped {
            ch.queue_depth = 0;
        }
        self.push_audit(frame_index, channel_id, from_state, to_state, reason_zh);
        Ok(())
    }

    pub fn record_frame_submitted(
        &mut self,
        channel_id: &str,
        frame_index: u64,
        queue_depth: usize,
    ) -> Result<(), VideoSyncError> {
        let ch =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| VideoSyncError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                })?;
        ch.frames_sent = ch.frames_sent.saturating_add(1);
        ch.queue_depth = queue_depth.min(ch.config.queue_capacity);
        ch.last_submitted_frame = Some(frame_index);
        ch.consecutive_faults = 0;
        let was_state = ch.state;
        if was_state == ChannelLifecycleState::Streaming && ch.is_backpressured() {
            ch.state = ChannelLifecycleState::Degraded;
            self.push_audit(
                frame_index,
                channel_id,
                was_state,
                ChannelLifecycleState::Degraded,
                "输出队列背压升高，自动进入降级运行",
            );
        } else if was_state == ChannelLifecycleState::Degraded && ch.queue_utilization() < 0.5 {
            ch.state = ChannelLifecycleState::Streaming;
            self.push_audit(
                frame_index,
                channel_id,
                was_state,
                ChannelLifecycleState::Streaming,
                "输出队列背压恢复，切回正常推流",
            );
        }
        Ok(())
    }

    pub fn record_frame_dropped(
        &mut self,
        channel_id: &str,
        frame_index: u64,
    ) -> Result<Option<String>, VideoSyncError> {
        let (backup_to_activate, should_fault, from_state) = {
            let ch = self.channels.get_mut(channel_id).ok_or_else(|| {
                VideoSyncError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                }
            })?;
            ch.frames_dropped = ch.frames_dropped.saturating_add(1);
            ch.consecutive_faults = ch.consecutive_faults.saturating_add(1);
            let should_fault = ch.consecutive_faults >= ch.config.max_consecutive_faults;
            let from_state = ch.state;
            let backup = if should_fault {
                ch.backup_channel_id.clone()
            } else {
                None
            };
            if should_fault && from_state.can_transition_to(ChannelLifecycleState::Faulted) {
                ch.state = ChannelLifecycleState::Faulted;
                ch.failover_triggered_count = ch.failover_triggered_count.saturating_add(1);
            }
            (backup, should_fault, from_state)
        };

        if should_fault {
            self.push_audit(
                frame_index,
                channel_id,
                from_state,
                ChannelLifecycleState::Faulted,
                "连续掉帧达到上限，触发故障隔离",
            );
            if let Some(ref backup_id) = backup_to_activate
                && let Some(backup) = self.channels.get(backup_id)
                && backup.state == ChannelLifecycleState::Ready
            {
                self.transition(
                    backup_id,
                    ChannelLifecycleState::Streaming,
                    frame_index,
                    "主通道故障，自动倒换至备用通道",
                )?;
                return Ok(Some(backup_id.clone()));
            }
        }
        Ok(None)
    }

    pub fn total_estimated_bandwidth_mbps(&self) -> f64 {
        let mut total = 0.0;
        for ch in self.channels.values() {
            if ch.state.is_delivering() {
                total += ch.config.estimated_bandwidth_mbps();
            }
        }
        total
    }

    pub fn max_delivering_latency_ms(&self) -> f64 {
        let mut max_ms = 0.0;
        for ch in self.channels.values() {
            if ch.state.is_delivering() {
                let lat = ch.config.total_latency_ms();
                if lat > max_ms {
                    max_ms = lat;
                }
            }
        }
        max_ms
    }

    pub fn count_by_state(&self) -> BTreeMap<String, usize> {
        let mut map = BTreeMap::new();
        for ch in self.channels.values() {
            *map.entry(ch.state.label_zh().to_string()).or_insert(0) += 1;
        }
        map
    }

    fn push_audit(
        &mut self,
        frame_index: u64,
        channel_id: &str,
        from_state: ChannelLifecycleState,
        to_state: ChannelLifecycleState,
        reason_zh: &str,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_LOG_ENTRIES {
            self.audit_log.pop_front();
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push_back(ChannelAuditEntry {
            sequence: seq,
            frame_index,
            channel_id: channel_id.to_string(),
            from_state,
            to_state,
            reason_zh: reason_zh.to_string(),
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueCategory {
    LyricLine,
    LyricSyllable,
    TeleprompterScroll,
    VisualStrobe,
    VisualBackground,
    LowerThird,
    CountdownBanner,
    StageNote,
}

impl CueCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LyricLine => "歌词行字幕",
            Self::LyricSyllable => "逐字卡拉OK",
            Self::TeleprompterScroll => "提词器滚动",
            Self::VisualStrobe => "视觉频闪",
            Self::VisualBackground => "背景画面",
            Self::LowerThird => "下方信息条",
            Self::CountdownBanner => "倒计时横幅",
            Self::StageNote => "舞台提示备注",
        }
    }

    pub fn default_pre_roll_ms(self) -> f64 {
        match self {
            Self::LyricLine => 180.0,
            Self::LyricSyllable => 60.0,
            Self::TeleprompterScroll => 450.0,
            Self::VisualStrobe => 20.0,
            Self::VisualBackground => 320.0,
            Self::LowerThird => 220.0,
            Self::CountdownBanner => 150.0,
            Self::StageNote => 250.0,
        }
    }

    pub fn is_coalescible(self) -> bool {
        matches!(
            self,
            Self::TeleprompterScroll | Self::VisualBackground | Self::StageNote
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CuePriority {
    Low = 1,
    Normal = 2,
    High = 3,
    Critical = 4,
}

impl CuePriority {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低优先级",
            Self::Normal => "普通",
            Self::High => "高优先级",
            Self::Critical => "关键必达",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueDeliveryMode {
    FrameExact,
    PreRollBuffered,
    BestEffort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueTriggerState {
    Pending,
    PreRolling,
    Armed,
    Fired,
    Held,
    Expired,
    Suppressed,
    Missed,
}

impl CueTriggerState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "待触发",
            Self::PreRolling => "预加载中",
            Self::Armed => "已武装就绪",
            Self::Fired => "已触发",
            Self::Held => "保持尾帧",
            Self::Expired => "已过期",
            Self::Suppressed => "已抑制跳过",
            Self::Missed => "已错失",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Expired | Self::Suppressed | Self::Missed)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueEvent {
    pub cue_id: String,
    pub category: CueCategory,
    pub priority: CuePriority,
    pub delivery_mode: CueDeliveryMode,
    pub target_frame: u64,
    pub duration_frames: u64,
    pub extra_lead_frames: u32,
    pub target_channels: BTreeSet<String>,
    pub payload_text: String,
    pub state: CueTriggerState,
}

impl CueEvent {
    pub fn validate(&self) -> Result<(), VideoSyncError> {
        if self.cue_id.trim().is_empty() {
            return Err(VideoSyncError::InvalidCueId {
                cue_id: self.cue_id.clone(),
            });
        }
        if self.duration_frames == 0 {
            return Err(VideoSyncError::InvalidCueTiming {
                cue_id: self.cue_id.clone(),
                reason: "Cue 持续帧数必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn effective_lead_frames(
        &self,
        frame_rate: FrameRateSpec,
        max_transport_latency_ms: f64,
    ) -> u64 {
        let frame_ms = frame_rate.frame_duration_us() / 1_000.0;
        if frame_ms <= 0.0 {
            return u64::from(self.extra_lead_frames);
        }
        let base_ms = self.category.default_pre_roll_ms() + max_transport_latency_ms.max(0.0);
        let computed = (base_ms / frame_ms).ceil() as u64;
        computed.saturating_add(u64::from(self.extra_lead_frames))
    }

    pub fn end_frame(&self) -> u64 {
        self.target_frame.saturating_add(self.duration_frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropCompensationStrategy {
    DropNone,
    SkipLowPriority,
    CoalesceRedundant,
    HoldLastFrame,
    InterpolateDeadline,
    HardCatchUp,
    DegradeResolutionHint,
}

impl DropCompensationStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DropNone => "零丢弃",
            Self::SkipLowPriority => "跳过低优先级",
            Self::CoalesceRedundant => "合并冗余状态",
            Self::HoldLastFrame => "保持上一帧",
            Self::InterpolateDeadline => "插值追赶截止点",
            Self::HardCatchUp => "硬跳帧追赶",
            Self::DegradeResolutionHint => "建议降分辨率",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompensationConfig {
    pub budget_ms: f64,
    pub warn_late_frames: u64,
    pub hard_catch_up_late_frames: u64,
    pub degrade_drop_ratio: f64,
    pub allow_skip_normal_on_severe: bool,
}

impl Default for CompensationConfig {
    fn default() -> Self {
        Self {
            budget_ms: DEFAULT_DROP_BUDGET_MS,
            warn_late_frames: 2,
            hard_catch_up_late_frames: 6,
            degrade_drop_ratio: 0.08,
            allow_skip_normal_on_severe: false,
        }
    }
}

impl CompensationConfig {
    pub fn validate(&self) -> Result<(), VideoSyncError> {
        let budget = validate_non_finite(self.budget_ms, "budget_ms")?;
        if budget <= 0.0 {
            return Err(VideoSyncError::InvalidConfig {
                field: "budget_ms".to_string(),
                reason: "帧时间预算必须大于 0 毫秒".to_string(),
            });
        }
        let ratio = validate_non_finite(self.degrade_drop_ratio, "degrade_drop_ratio")?;
        if !(0.001..=1.0).contains(&ratio) {
            return Err(VideoSyncError::InvalidConfig {
                field: "degrade_drop_ratio".to_string(),
                reason: "降级丢帧率阈值必须位于 0.001 到 1.0 之间".to_string(),
            });
        }
        if self.warn_late_frames == 0 || self.hard_catch_up_late_frames < self.warn_late_frames {
            return Err(VideoSyncError::InvalidConfig {
                field: "warn_late_frames/hard_catch_up_late_frames".to_string(),
                reason: "硬追赶阈值不得小于告警阈值".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompensationDecision {
    pub strategy: DropCompensationStrategy,
    pub late_frames: u64,
    pub should_degrade_resolution: bool,
    pub suppress_low_priority: bool,
    pub suppress_normal_priority: bool,
    pub coalesce_redundant_cues: bool,
    pub hold_last_frame: bool,
    pub note_zh: &'static str,
}

pub struct FrameDropCompensator {
    config: CompensationConfig,
    total_late_events: u64,
    total_catch_up_events: u64,
    total_hold_events: u64,
}

impl FrameDropCompensator {
    pub fn new(config: CompensationConfig) -> Result<Self, VideoSyncError> {
        config.validate()?;
        Ok(Self {
            config,
            total_late_events: 0,
            total_catch_up_events: 0,
            total_hold_events: 0,
        })
    }

    pub fn evaluate(
        &mut self,
        late_frames: u64,
        channel_drop_ratio: f64,
        genlock_status: GenlockStatus,
    ) -> CompensationDecision {
        let should_degrade = channel_drop_ratio >= self.config.degrade_drop_ratio;
        if late_frames == 0 && !should_degrade && genlock_status.is_stable() {
            return CompensationDecision {
                strategy: DropCompensationStrategy::DropNone,
                late_frames: 0,
                should_degrade_resolution: false,
                suppress_low_priority: false,
                suppress_normal_priority: false,
                coalesce_redundant_cues: false,
                hold_last_frame: false,
                note_zh: "时钟稳定且无掉帧，保持正常输出",
            };
        }

        if late_frames > 0 {
            self.total_late_events = self.total_late_events.saturating_add(1);
        }

        if late_frames >= self.config.hard_catch_up_late_frames {
            self.total_catch_up_events = self.total_catch_up_events.saturating_add(1);
            return CompensationDecision {
                strategy: DropCompensationStrategy::HardCatchUp,
                late_frames,
                should_degrade_resolution: should_degrade,
                suppress_low_priority: true,
                suppress_normal_priority: self.config.allow_skip_normal_on_severe,
                coalesce_redundant_cues: true,
                hold_last_frame: false,
                note_zh: "严重落后目标帧，执行硬跳帧追赶并抑制非关键 Cue",
            };
        }

        if should_degrade {
            return CompensationDecision {
                strategy: DropCompensationStrategy::DegradeResolutionHint,
                late_frames,
                should_degrade_resolution: true,
                suppress_low_priority: true,
                suppress_normal_priority: false,
                coalesce_redundant_cues: true,
                hold_last_frame: false,
                note_zh: "输出通道掉帧率超阈值，建议临时降低输出分辨率",
            };
        }

        if !genlock_status.is_stable() && late_frames == 0 {
            self.total_hold_events = self.total_hold_events.saturating_add(1);
            return CompensationDecision {
                strategy: DropCompensationStrategy::HoldLastFrame,
                late_frames: 0,
                should_degrade_resolution: false,
                suppress_low_priority: false,
                suppress_normal_priority: false,
                coalesce_redundant_cues: false,
                hold_last_frame: true,
                note_zh: "外部参考失锁，临时保持上一帧避免画面撕裂",
            };
        }

        if late_frames >= self.config.warn_late_frames {
            return CompensationDecision {
                strategy: DropCompensationStrategy::CoalesceRedundant,
                late_frames,
                should_degrade_resolution: false,
                suppress_low_priority: true,
                suppress_normal_priority: false,
                coalesce_redundant_cues: true,
                hold_last_frame: false,
                note_zh: "轻度帧延迟，合并冗余状态并跳过低优先级 Cue",
            };
        }

        if late_frames == 1 {
            return CompensationDecision {
                strategy: DropCompensationStrategy::SkipLowPriority,
                late_frames,
                should_degrade_resolution: false,
                suppress_low_priority: true,
                suppress_normal_priority: false,
                coalesce_redundant_cues: false,
                hold_last_frame: false,
                note_zh: "单帧轻微抖动，优先保障高优先级字幕与视觉 Cue",
            };
        }

        CompensationDecision {
            strategy: DropCompensationStrategy::InterpolateDeadline,
            late_frames,
            should_degrade_resolution: false,
            suppress_low_priority: false,
            suppress_normal_priority: false,
            coalesce_redundant_cues: false,
            hold_last_frame: false,
            note_zh: "在容忍预算内插值追赶截止时间",
        }
    }

    pub fn total_late_events(&self) -> u64 {
        self.total_late_events
    }

    pub fn total_catch_up_events(&self) -> u64 {
        self.total_catch_up_events
    }

    pub fn total_hold_events(&self) -> u64 {
        self.total_hold_events
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CueDispatchAction {
    PreRoll {
        cue_id: String,
        category: CueCategory,
        lead_frames: u64,
    },
    Arm {
        cue_id: String,
        target_frame: u64,
    },
    Fire {
        cue_id: String,
        category: CueCategory,
        priority: CuePriority,
        frame_index: u64,
        late_frames: u64,
        payload_text: String,
        target_channels: BTreeSet<String>,
    },
    Hold {
        cue_id: String,
        frame_index: u64,
    },
    Suppress {
        cue_id: String,
        reason_zh: &'static str,
    },
    Expire {
        cue_id: String,
        frame_index: u64,
    },
    Miss {
        cue_id: String,
        late_frames: u64,
    },
}

pub struct CueDispatchEngine {
    cues: BTreeMap<String, CueEvent>,
    fired_counts: BTreeMap<CueCategory, u64>,
    suppressed_counts: BTreeMap<CueCategory, u64>,
    missed_counts: BTreeMap<CueCategory, u64>,
    coalesced_total: u64,
}

impl Default for CueDispatchEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CueDispatchEngine {
    pub fn new() -> Self {
        Self {
            cues: BTreeMap::new(),
            fired_counts: BTreeMap::new(),
            suppressed_counts: BTreeMap::new(),
            missed_counts: BTreeMap::new(),
            coalesced_total: 0,
        }
    }

    pub fn schedule(&mut self, mut cue: CueEvent) -> Result<(), VideoSyncError> {
        cue.validate()?;
        if self.cues.len() >= MAX_CUE_SCHEDULE_SIZE {
            return Err(VideoSyncError::CueLimitExceeded {
                max_cues: MAX_CUE_SCHEDULE_SIZE,
            });
        }
        if self.cues.contains_key(&cue.cue_id) {
            return Err(VideoSyncError::DuplicateCueId { cue_id: cue.cue_id });
        }
        cue.state = CueTriggerState::Pending;
        self.cues.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn cancel(&mut self, cue_id: &str) -> Result<CueEvent, VideoSyncError> {
        self.cues
            .remove(cue_id)
            .ok_or_else(|| VideoSyncError::CueNotFound {
                cue_id: cue_id.to_string(),
            })
    }

    pub fn get(&self, cue_id: &str) -> Option<&CueEvent> {
        self.cues.get(cue_id)
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    pub fn coalesced_total(&self) -> u64 {
        self.coalesced_total
    }

    pub fn fired_total(&self) -> u64 {
        self.fired_counts.values().copied().sum()
    }

    pub fn suppressed_total(&self) -> u64 {
        self.suppressed_counts.values().copied().sum()
    }

    pub fn missed_total(&self) -> u64 {
        self.missed_counts.values().copied().sum()
    }

    pub fn tick(
        &mut self,
        clock: &FrameClockState,
        max_transport_latency_ms: f64,
        compensation: &CompensationDecision,
    ) -> Vec<CueDispatchAction> {
        let current_frame = clock.video_frame_index;
        let mut actions = Vec::new();
        let mut latest_coalescible: BTreeMap<CueCategory, String> = BTreeMap::new();

        if compensation.coalesce_redundant_cues {
            let mut candidates: Vec<(CueCategory, u64, String)> = Vec::new();
            for cue in self.cues.values() {
                if !cue.state.is_terminal()
                    && cue.state != CueTriggerState::Fired
                    && cue.category.is_coalescible()
                    && cue.target_frame <= current_frame
                {
                    candidates.push((cue.category, cue.target_frame, cue.cue_id.clone()));
                }
            }
            candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
            for (cat, _, id) in candidates {
                latest_coalescible.insert(cat, id);
            }
        }

        let ids: Vec<String> = self.cues.keys().cloned().collect();
        for cue_id in ids {
            let Some(cue) = self.cues.get_mut(&cue_id) else {
                continue;
            };
            if cue.state.is_terminal() {
                continue;
            }

            if current_frame >= cue.end_frame() {
                if cue.state == CueTriggerState::Fired || cue.state == CueTriggerState::Held {
                    cue.state = CueTriggerState::Expired;
                    actions.push(CueDispatchAction::Expire {
                        cue_id: cue.cue_id.clone(),
                        frame_index: current_frame,
                    });
                } else {
                    cue.state = CueTriggerState::Missed;
                    *self.missed_counts.entry(cue.category).or_insert(0) += 1;
                    actions.push(CueDispatchAction::Miss {
                        cue_id: cue.cue_id.clone(),
                        late_frames: current_frame.saturating_sub(cue.target_frame),
                    });
                }
                continue;
            }

            if compensation.hold_last_frame && cue.state == CueTriggerState::Fired {
                cue.state = CueTriggerState::Held;
                actions.push(CueDispatchAction::Hold {
                    cue_id: cue.cue_id.clone(),
                    frame_index: current_frame,
                });
                continue;
            }

            if cue.state == CueTriggerState::Fired || cue.state == CueTriggerState::Held {
                continue;
            }

            let lead = cue.effective_lead_frames(clock.frame_rate, max_transport_latency_ms);
            let pre_roll_start = cue.target_frame.saturating_sub(lead);
            let arm_start = cue.target_frame.saturating_sub(2);

            if current_frame >= cue.target_frame {
                let late_frames = current_frame.saturating_sub(cue.target_frame);
                if cue.priority != CuePriority::Critical {
                    if compensation.suppress_low_priority && cue.priority == CuePriority::Low {
                        cue.state = CueTriggerState::Suppressed;
                        *self.suppressed_counts.entry(cue.category).or_insert(0) += 1;
                        actions.push(CueDispatchAction::Suppress {
                            cue_id: cue.cue_id.clone(),
                            reason_zh: "掉帧补偿跳过低优先级 Cue",
                        });
                        continue;
                    }
                    if compensation.suppress_normal_priority && cue.priority == CuePriority::Normal
                    {
                        cue.state = CueTriggerState::Suppressed;
                        *self.suppressed_counts.entry(cue.category).or_insert(0) += 1;
                        actions.push(CueDispatchAction::Suppress {
                            cue_id: cue.cue_id.clone(),
                            reason_zh: "严重掉帧抑制普通优先级 Cue",
                        });
                        continue;
                    }
                    if compensation.coalesce_redundant_cues
                        && cue.category.is_coalescible()
                        && let Some(keep_id) = latest_coalescible.get(&cue.category)
                        && keep_id != &cue.cue_id
                    {
                        cue.state = CueTriggerState::Suppressed;
                        self.coalesced_total = self.coalesced_total.saturating_add(1);
                        *self.suppressed_counts.entry(cue.category).or_insert(0) += 1;
                        actions.push(CueDispatchAction::Suppress {
                            cue_id: cue.cue_id.clone(),
                            reason_zh: "已合并至同类别更新的 Cue",
                        });
                        continue;
                    }
                }

                cue.state = CueTriggerState::Fired;
                *self.fired_counts.entry(cue.category).or_insert(0) += 1;
                actions.push(CueDispatchAction::Fire {
                    cue_id: cue.cue_id.clone(),
                    category: cue.category,
                    priority: cue.priority,
                    frame_index: current_frame,
                    late_frames,
                    payload_text: cue.payload_text.clone(),
                    target_channels: cue.target_channels.clone(),
                });
            } else if current_frame >= arm_start && cue.state != CueTriggerState::Armed {
                cue.state = CueTriggerState::Armed;
                actions.push(CueDispatchAction::Arm {
                    cue_id: cue.cue_id.clone(),
                    target_frame: cue.target_frame,
                });
            } else if current_frame >= pre_roll_start && cue.state == CueTriggerState::Pending {
                cue.state = CueTriggerState::PreRolling;
                actions.push(CueDispatchAction::PreRoll {
                    cue_id: cue.cue_id.clone(),
                    category: cue.category,
                    lead_frames: lead,
                });
            }
        }

        actions
    }

    pub fn count_by_state(&self) -> BTreeMap<String, usize> {
        let mut map = BTreeMap::new();
        for cue in self.cues.values() {
            *map.entry(cue.state.label_zh().to_string()).or_insert(0) += 1;
        }
        map
    }

    pub fn prune_terminal(&mut self) -> usize {
        let to_remove: Vec<String> = self
            .cues
            .iter()
            .filter(|(_, cue)| cue.state.is_terminal())
            .map(|(id, _)| id.clone())
            .collect();
        let removed = to_remove.len();
        for id in to_remove {
            self.cues.remove(&id);
        }
        removed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncHealthVerdict {
    Healthy,
    Warning,
    Critical,
}

impl SyncHealthVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Warning => "告警",
            Self::Critical => "严重异常",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncStepReport {
    pub clock: FrameClockState,
    pub compensation: CompensationDecision,
    pub cue_actions: Vec<CueDispatchAction>,
    pub active_bandwidth_mbps: f64,
    pub max_transport_latency_ms: f64,
    pub health: SyncHealthVerdict,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticsSnapshot {
    pub verdict: SyncHealthVerdict,
    pub genlock_status: GenlockStatus,
    pub estimated_ppm: f64,
    pub resync_count: u64,
    pub jitter: JitterStatistics,
    pub channel_count: usize,
    pub channel_states: BTreeMap<String, usize>,
    pub active_bandwidth_mbps: f64,
    pub cue_states: BTreeMap<String, usize>,
    pub fired_cues: u64,
    pub suppressed_cues: u64,
    pub missed_cues: u64,
    pub coalesced_cues: u64,
    pub late_events: u64,
    pub catch_up_events: u64,
    pub messages_zh: Vec<String>,
}

impl DiagnosticsSnapshot {
    pub fn encode_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("verdict={}", self.verdict.label_zh()));
        lines.push(format!("genlock={}", self.genlock_status.label_zh()));
        lines.push(format!("estimated_ppm={:.2}", self.estimated_ppm));
        lines.push(format!("resync_count={}", self.resync_count));
        lines.push(format!("jitter_mean_us={:.2}", self.jitter.mean_us));
        lines.push(format!("jitter_p95_abs_us={:.2}", self.jitter.p95_abs_us));
        lines.push(format!("channel_count={}", self.channel_count));
        lines.push(format!(
            "active_bandwidth_mbps={:.2}",
            self.active_bandwidth_mbps
        ));
        lines.push(format!("fired_cues={}", self.fired_cues));
        lines.push(format!("suppressed_cues={}", self.suppressed_cues));
        lines.push(format!("missed_cues={}", self.missed_cues));
        lines.push(format!("coalesced_cues={}", self.coalesced_cues));
        lines.push(format!("late_events={}", self.late_events));
        lines.push(format!("catch_up_events={}", self.catch_up_events));
        for (state, count) in &self.channel_states {
            lines.push(format!("channel_state[{}]={}", state, count));
        }
        for (state, count) in &self.cue_states {
            lines.push(format!("cue_state[{}]={}", state, count));
        }
        for (idx, msg) in self.messages_zh.iter().enumerate() {
            lines.push(format!("message[{}]={}", idx, msg));
        }
        lines.join("\n")
    }
}

pub struct LiveVideoSyncCoordinator {
    pub drift: DriftAlignmentEngine,
    pub channels: OutputChannelRegistry,
    pub cues: CueDispatchEngine,
    pub compensator: FrameDropCompensator,
    last_video_frame: Option<u64>,
}

impl LiveVideoSyncCoordinator {
    pub fn new(
        sample_rate_hz: u32,
        frame_rate: FrameRateSpec,
        drift_config: DriftFilterConfig,
        comp_config: CompensationConfig,
    ) -> Result<Self, VideoSyncError> {
        let drift = DriftAlignmentEngine::new(sample_rate_hz, frame_rate, drift_config)?;
        let compensator = FrameDropCompensator::new(comp_config)?;
        Ok(Self {
            drift,
            channels: OutputChannelRegistry::new(),
            cues: CueDispatchEngine::new(),
            compensator,
            last_video_frame: None,
        })
    }

    pub fn step_audio_block(
        &mut self,
        anchor: ClockSampleAnchor,
        expected_frame: u64,
    ) -> Result<SyncStepReport, VideoSyncError> {
        let clock = self.drift.update_anchor(anchor)?;
        let max_drop_ratio = self.max_channel_drop_ratio();
        let late_frames = expected_frame.saturating_sub(clock.video_frame_index);
        let compensation = self
            .compensator
            .evaluate(late_frames, max_drop_ratio, clock.status);
        let max_latency_ms = self.channels.max_delivering_latency_ms();
        let cue_actions = self.cues.tick(&clock, max_latency_ms, &compensation);
        let active_bandwidth_mbps = self.channels.total_estimated_bandwidth_mbps();
        let health = self.compute_health(clock.status, &compensation, max_drop_ratio);
        self.last_video_frame = Some(clock.video_frame_index);

        Ok(SyncStepReport {
            clock,
            compensation,
            cue_actions,
            active_bandwidth_mbps,
            max_transport_latency_ms: max_latency_ms,
            health,
        })
    }

    pub fn export_diagnostics_snapshot(&self) -> DiagnosticsSnapshot {
        let max_drop_ratio = self.max_channel_drop_ratio();
        let status = self.drift.status();
        let mut messages_zh = Vec::new();
        let verdict = if status == GenlockStatus::UnlockedAlert || self.has_faulted_channel() {
            if status == GenlockStatus::UnlockedAlert {
                messages_zh
                    .push("参考时钟处于失锁告警状态，请检查 Genlock 或 LTC 线缆".to_string());
            }
            if self.has_faulted_channel() {
                messages_zh.push("存在故障输出通道，请核查备用倒换与网络连接".to_string());
            }
            SyncHealthVerdict::Critical
        } else if status == GenlockStatus::Holdover
            || max_drop_ratio >= self.compensator.config.degrade_drop_ratio
            || self.cues.missed_total() > 0
        {
            if status == GenlockStatus::Holdover {
                messages_zh.push("参考信号短暂中断，当前处于保持过渡状态".to_string());
            }
            if max_drop_ratio >= self.compensator.config.degrade_drop_ratio {
                messages_zh.push("部分输出通道掉帧率偏高，建议降低分辨率或帧率".to_string());
            }
            if self.cues.missed_total() > 0 {
                messages_zh.push("存在已错失的字幕或视觉 Cue，请复查提前量配置".to_string());
            }
            SyncHealthVerdict::Warning
        } else {
            messages_zh.push("音视频帧时钟同步与输出通道运行正常".to_string());
            SyncHealthVerdict::Healthy
        };

        DiagnosticsSnapshot {
            verdict,
            genlock_status: status,
            estimated_ppm: self.drift.estimated_ppm(),
            resync_count: self.drift.resync_count(),
            jitter: self.drift.jitter_statistics(),
            channel_count: self.channels.len(),
            channel_states: self.channels.count_by_state(),
            active_bandwidth_mbps: self.channels.total_estimated_bandwidth_mbps(),
            cue_states: self.cues.count_by_state(),
            fired_cues: self.cues.fired_total(),
            suppressed_cues: self.cues.suppressed_total(),
            missed_cues: self.cues.missed_total(),
            coalesced_cues: self.cues.coalesced_total(),
            late_events: self.compensator.total_late_events(),
            catch_up_events: self.compensator.total_catch_up_events(),
            messages_zh,
        }
    }

    pub fn last_video_frame(&self) -> Option<u64> {
        self.last_video_frame
    }

    fn max_channel_drop_ratio(&self) -> f64 {
        let mut max_ratio = 0.0;
        for ch in self.channels.channels.values() {
            if ch.state.is_delivering() {
                let ratio = ch.drop_ratio();
                if ratio > max_ratio {
                    max_ratio = ratio;
                }
            }
        }
        max_ratio
    }

    fn has_faulted_channel(&self) -> bool {
        self.channels
            .channels
            .values()
            .any(|ch| ch.state == ChannelLifecycleState::Faulted)
    }

    fn compute_health(
        &self,
        status: GenlockStatus,
        comp: &CompensationDecision,
        max_drop_ratio: f64,
    ) -> SyncHealthVerdict {
        if status == GenlockStatus::UnlockedAlert
            || self.has_faulted_channel()
            || comp.strategy == DropCompensationStrategy::HardCatchUp
        {
            SyncHealthVerdict::Critical
        } else if status == GenlockStatus::Holdover
            || comp.should_degrade_resolution
            || max_drop_ratio >= self.compensator.config.degrade_drop_ratio
            || comp.late_frames > 0
        {
            SyncHealthVerdict::Warning
        } else {
            SyncHealthVerdict::Healthy
        }
    }
}

#[cfg(test)]
mod tests;
