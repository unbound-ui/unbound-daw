use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DB_FLOOR_MIN: f64 = -144.0;
const DBU_TO_DBV_OFFSET: f64 = -2.2184874961635637;
const AES17_SINE_OFFSET_DB: f64 = 3.010299956639812;
const PI: f64 = core::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MeterStandard {
    VuAnsiC165,
    PpmTypeIDin45406,
    PpmTypeINordicN9,
    PpmTypeIIaBbc,
    PpmTypeIIbEbu,
    DigitalSamplePeak,
    ItuBs1770TruePeak,
    KSystem12,
    KSystem14,
    KSystem20,
}

impl MeterStandard {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VuAnsiC165 => "VU 音量表（ANSI C16.5 / IEC 60268-17）",
            Self::PpmTypeIDin45406 => "PPM I 型（DIN 45406 / IEC 60268-10）",
            Self::PpmTypeINordicN9 => "PPM I 型（北欧 N9）",
            Self::PpmTypeIIaBbc => "PPM IIa 型（BBC 1-7 刻度）",
            Self::PpmTypeIIbEbu => "PPM IIb 型（EBU 相对刻度）",
            Self::DigitalSamplePeak => "数字采样峰值表（Sample Peak）",
            Self::ItuBs1770TruePeak => "真峰值表（ITU-R BS.1770 4x 过采样）",
            Self::KSystem12 => "K-12 广播响度校准表",
            Self::KSystem14 => "K-14 流行音乐校准表",
            Self::KSystem20 => "K-20 影视古典校准表",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::VuAnsiC165 => 1,
            Self::PpmTypeIDin45406 => 2,
            Self::PpmTypeINordicN9 => 3,
            Self::PpmTypeIIaBbc => 4,
            Self::PpmTypeIIbEbu => 5,
            Self::DigitalSamplePeak => 6,
            Self::ItuBs1770TruePeak => 7,
            Self::KSystem12 => 8,
            Self::KSystem14 => 9,
            Self::KSystem20 => 10,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DetectorTopology {
    AverageRectified,
    RmsWindow,
    QuasiPeak,
    SamplePeak,
    TruePeak4x,
}

impl DetectorTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AverageRectified => "全波整流平均检波",
            Self::RmsWindow => "均方根能量检波",
            Self::QuasiPeak => "准峰值积分检波",
            Self::SamplePeak => "瞬时采样峰值检波",
            Self::TruePeak4x => "四倍过采样真峰值检波",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::AverageRectified => 1,
            Self::RmsWindow => 2,
            Self::QuasiPeak => 3,
            Self::SamplePeak => 4,
            Self::TruePeak4x => 5,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RmsScaleConvention {
    Aes17Sine,
    SquareWaveRaw,
}

impl RmsScaleConvention {
    pub fn offset_db(self) -> f64 {
        match self {
            Self::Aes17Sine => AES17_SINE_OFFSET_DB,
            Self::SquareWaveRaw => 0.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Aes17Sine => "AES17 正弦波满度校准（+3.01 dB）",
            Self::SquareWaveRaw => "原始方波满度基准（0.00 dB）",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Aes17Sine => 1,
            Self::SquareWaveRaw => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CalibrationPreset {
    EbuR68Plus4Dbu,
    EbuR68ZeroDbu,
    SmpteRp155,
    K20Film,
    K14Music,
    K12Broadcast,
    ConsumerMinus10Dbv,
}

impl CalibrationPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EbuR68Plus4Dbu => "EBU R68 专业校准（-18 dBFS = +4 dBu）",
            Self::EbuR68ZeroDbu => "EBU R68 广播校准（-18 dBFS = 0 dBu）",
            Self::SmpteRp155 => "SMPTE RP 155 校准（-20 dBFS = +4 dBu）",
            Self::K20Film => "K-20 影院与古典校准（-20 dBFS / 83 dB SPL）",
            Self::K14Music => "K-14 流行与摇滚校准（-14 dBFS / 83 dB SPL）",
            Self::K12Broadcast => "K-12 广播制作校准（-12 dBFS / 83 dB SPL）",
            Self::ConsumerMinus10Dbv => "消费级电平校准（-14 dBFS = -10 dBV）",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelLinkMode {
    Independent,
    MaxLinked,
    RmsPowerSummed,
    MidSide,
}

impl ChannelLinkMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Independent => "声道独立测表",
            Self::MaxLinked => "多声道最大值联动",
            Self::RmsPowerSummed => "多声道均方根功率合成",
            Self::MidSide => "中侧声道（M/S）联动",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Independent => 1,
            Self::MaxLinked => 2,
            Self::RmsPowerSummed => 3,
            Self::MidSide => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MeterZone {
    Floor,
    Nominal,
    HeadroomWarning,
    OverloadClip,
}

impl MeterZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Floor => "本底静音区",
            Self::Nominal => "正常工作区",
            Self::HeadroomWarning => "余量预警区",
            Self::OverloadClip => "过载削波区",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Floor => 0,
            Self::Nominal => 1,
            Self::HeadroomWarning => 2,
            Self::OverloadClip => 3,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MeteringSpecError {
    InvalidSampleRate { rate_hz: u32 },
    NonFiniteValue { field_zh: String },
    OutOfRange { field_zh: String, detail_zh: String },
    InvalidBallistics { detail_zh: String },
    InvalidCalibration { detail_zh: String },
    InvalidScaleSpec { detail_zh: String },
    DuplicateChannelId { channel_id: String },
    ChannelNotFound { channel_id: String },
    EmptyAudioBlock,
    ChannelCountMismatch { expected: usize, actual: usize },
    ChecksumMismatch { expected: u64, actual: u64 },
}

impl fmt::Display for MeteringSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率配置无效：{} Hz，合法范围为 8000 Hz 至 768000 Hz",
                    rate_hz
                )
            }
            Self::NonFiniteValue { field_zh } => {
                write!(f, "参数“{}”包含非有限浮点数值（NaN 或无穷大）", field_zh)
            }
            Self::OutOfRange {
                field_zh,
                detail_zh,
            } => {
                write!(f, "参数“{}”超出合法范围：{}", field_zh, detail_zh)
            }
            Self::InvalidBallistics { detail_zh } => {
                write!(f, "表头弹道规范非法：{}", detail_zh)
            }
            Self::InvalidCalibration { detail_zh } => {
                write!(f, "基准电平校准规范非法：{}", detail_zh)
            }
            Self::InvalidScaleSpec { detail_zh } => {
                write!(f, "刻度映射规范非法：{}", detail_zh)
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "调音台通道标识“{}”已存在，禁止重复注册", channel_id)
            }
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到指定的调音台表头通道：“{}”", channel_id)
            }
            Self::EmptyAudioBlock => write!(f, "输入音频采样块为空，无法执行表头弹道推进"),
            Self::ChannelCountMismatch { expected, actual } => {
                write!(
                    f,
                    "多声道音频块声道数不匹配：预期 {} 声道，实际输入 {} 声道",
                    expected, actual
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照完整性校验失败：预期校验和 0x{:016x}，实际计算为 0x{:016x}",
                    expected, actual
                )
            }
        }
    }
}

impl Error for MeteringSpecError {}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BallisticsProfile {
    pub standard: MeterStandard,
    pub detector: DetectorTopology,
    pub integration_time_ms: f64,
    pub return_time_ms: f64,
    pub return_drop_db: f64,
    pub overshoot_percent: f64,
    pub scale_min_db: f64,
    pub scale_max_db: f64,
    pub peak_hold_ms: f64,
    pub peak_hold_decay_db_per_sec: f64,
    pub infinite_peak_hold: bool,
}

impl BallisticsProfile {
    pub fn preset(standard: MeterStandard) -> Self {
        match standard {
            MeterStandard::VuAnsiC165 => Self {
                standard,
                detector: DetectorTopology::AverageRectified,
                integration_time_ms: 300.0,
                return_time_ms: 300.0,
                return_drop_db: 20.0,
                overshoot_percent: 1.25,
                scale_min_db: -20.0,
                scale_max_db: 3.0,
                peak_hold_ms: 0.0,
                peak_hold_decay_db_per_sec: 20.0,
                infinite_peak_hold: false,
            },
            MeterStandard::PpmTypeIDin45406 => Self {
                standard,
                detector: DetectorTopology::QuasiPeak,
                integration_time_ms: 5.0,
                return_time_ms: 1500.0,
                return_drop_db: 20.0,
                overshoot_percent: 0.0,
                scale_min_db: -50.0,
                scale_max_db: 5.0,
                peak_hold_ms: 1500.0,
                peak_hold_decay_db_per_sec: 13.333333333333334,
                infinite_peak_hold: false,
            },
            MeterStandard::PpmTypeINordicN9 => Self {
                standard,
                detector: DetectorTopology::QuasiPeak,
                integration_time_ms: 5.0,
                return_time_ms: 1700.0,
                return_drop_db: 20.0,
                overshoot_percent: 0.0,
                scale_min_db: -42.0,
                scale_max_db: 12.0,
                peak_hold_ms: 1500.0,
                peak_hold_decay_db_per_sec: 11.764705882352942,
                infinite_peak_hold: false,
            },
            MeterStandard::PpmTypeIIaBbc => Self {
                standard,
                detector: DetectorTopology::QuasiPeak,
                integration_time_ms: 10.0,
                return_time_ms: 2800.0,
                return_drop_db: 24.0,
                overshoot_percent: 0.0,
                scale_min_db: -12.0,
                scale_max_db: 12.0,
                peak_hold_ms: 2000.0,
                peak_hold_decay_db_per_sec: 8.571428571428571,
                infinite_peak_hold: false,
            },
            MeterStandard::PpmTypeIIbEbu => Self {
                standard,
                detector: DetectorTopology::QuasiPeak,
                integration_time_ms: 10.0,
                return_time_ms: 2800.0,
                return_drop_db: 24.0,
                overshoot_percent: 0.0,
                scale_min_db: -12.0,
                scale_max_db: 12.0,
                peak_hold_ms: 2000.0,
                peak_hold_decay_db_per_sec: 8.571428571428571,
                infinite_peak_hold: false,
            },
            MeterStandard::DigitalSamplePeak => Self {
                standard,
                detector: DetectorTopology::SamplePeak,
                integration_time_ms: 0.0,
                return_time_ms: 1500.0,
                return_drop_db: 20.0,
                overshoot_percent: 0.0,
                scale_min_db: -96.0,
                scale_max_db: 6.0,
                peak_hold_ms: 1500.0,
                peak_hold_decay_db_per_sec: 20.0,
                infinite_peak_hold: false,
            },
            MeterStandard::ItuBs1770TruePeak => Self {
                standard,
                detector: DetectorTopology::TruePeak4x,
                integration_time_ms: 0.0,
                return_time_ms: 1700.0,
                return_drop_db: 20.0,
                overshoot_percent: 0.0,
                scale_min_db: -96.0,
                scale_max_db: 6.0,
                peak_hold_ms: 2000.0,
                peak_hold_decay_db_per_sec: 15.0,
                infinite_peak_hold: false,
            },
            MeterStandard::KSystem12 => Self {
                standard,
                detector: DetectorTopology::RmsWindow,
                integration_time_ms: 600.0,
                return_time_ms: 2763.0,
                return_drop_db: 20.0,
                overshoot_percent: 0.0,
                scale_min_db: -48.0,
                scale_max_db: 12.0,
                peak_hold_ms: 2000.0,
                peak_hold_decay_db_per_sec: 12.0,
                infinite_peak_hold: false,
            },
            MeterStandard::KSystem14 => Self {
                standard,
                detector: DetectorTopology::RmsWindow,
                integration_time_ms: 600.0,
                return_time_ms: 2763.0,
                return_drop_db: 20.0,
                overshoot_percent: 0.0,
                scale_min_db: -48.0,
                scale_max_db: 14.0,
                peak_hold_ms: 2000.0,
                peak_hold_decay_db_per_sec: 12.0,
                infinite_peak_hold: false,
            },
            MeterStandard::KSystem20 => Self {
                standard,
                detector: DetectorTopology::RmsWindow,
                integration_time_ms: 600.0,
                return_time_ms: 2763.0,
                return_drop_db: 20.0,
                overshoot_percent: 0.0,
                scale_min_db: -48.0,
                scale_max_db: 20.0,
                peak_hold_ms: 2000.0,
                peak_hold_decay_db_per_sec: 12.0,
                infinite_peak_hold: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), MeteringSpecError> {
        ensure_finite(self.integration_time_ms, "积分上升时间")?;
        ensure_finite(self.return_time_ms, "回落时间")?;
        ensure_finite(self.return_drop_db, "回落衰减幅度")?;
        ensure_finite(self.overshoot_percent, "过冲百分比")?;
        ensure_finite(self.scale_min_db, "表盘最小刻度")?;
        ensure_finite(self.scale_max_db, "表盘最大刻度")?;
        ensure_finite(self.peak_hold_ms, "峰值保持时长")?;
        ensure_finite(self.peak_hold_decay_db_per_sec, "峰值回落速率")?;

        if self.integration_time_ms < 0.0 || self.integration_time_ms > 5000.0 {
            return Err(MeteringSpecError::InvalidBallistics {
                detail_zh: format!(
                    "积分上升时间 {:.2} ms 超出 [0.0, 5000.0] ms 范围",
                    self.integration_time_ms
                ),
            });
        }
        if self.return_time_ms <= 0.0 || self.return_time_ms > 20000.0 {
            return Err(MeteringSpecError::InvalidBallistics {
                detail_zh: format!(
                    "回落时间 {:.2} ms 必须位于 (0.0, 20000.0] ms 区间内",
                    self.return_time_ms
                ),
            });
        }
        if self.return_drop_db <= 0.0 || self.return_drop_db > 120.0 {
            return Err(MeteringSpecError::InvalidBallistics {
                detail_zh: format!(
                    "回落衰减幅度 {:.2} dB 必须位于 (0.0, 120.0] dB 区间内",
                    self.return_drop_db
                ),
            });
        }
        if self.overshoot_percent < 0.0 || self.overshoot_percent > 15.0 {
            return Err(MeteringSpecError::InvalidBallistics {
                detail_zh: format!(
                    "过冲百分比 {:.2}% 超出 [0.0%, 15.0%] 允许范围",
                    self.overshoot_percent
                ),
            });
        }
        if self.scale_min_db >= self.scale_max_db {
            return Err(MeteringSpecError::InvalidBallistics {
                detail_zh: format!(
                    "表盘最小刻度 {:.2} dB 必须严格小于最大刻度 {:.2} dB",
                    self.scale_min_db, self.scale_max_db
                ),
            });
        }
        if self.peak_hold_ms < 0.0 || self.peak_hold_ms > 60000.0 {
            return Err(MeteringSpecError::InvalidBallistics {
                detail_zh: format!(
                    "峰值保持时长 {:.2} ms 超出 [0.0, 60000.0] ms 范围",
                    self.peak_hold_ms
                ),
            });
        }
        if self.peak_hold_decay_db_per_sec <= 0.0 || self.peak_hold_decay_db_per_sec > 200.0 {
            return Err(MeteringSpecError::InvalidBallistics {
                detail_zh: format!(
                    "峰值回落速率 {:.2} dB/s 必须位于 (0.0, 200.0] dB/s 区间内",
                    self.peak_hold_decay_db_per_sec
                ),
            });
        }
        Ok(())
    }

    pub fn return_rate_db_per_sec(&self) -> f64 {
        self.return_drop_db / (self.return_time_ms / 1000.0)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ReferenceCalibrationSpec {
    pub zero_ref_dbfs: f64,
    pub analog_ref_dbu: f64,
    pub nominal_spl_dbc: f64,
    pub headroom_warning_dbfs: f64,
    pub overload_threshold_dbfs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub clip_latch_consecutive_samples: u32,
    pub rms_convention: RmsScaleConvention,
}

impl ReferenceCalibrationSpec {
    pub fn preset(preset: CalibrationPreset) -> Self {
        match preset {
            CalibrationPreset::EbuR68Plus4Dbu => Self {
                zero_ref_dbfs: -18.0,
                analog_ref_dbu: 4.0,
                nominal_spl_dbc: 79.0,
                headroom_warning_dbfs: -9.0,
                overload_threshold_dbfs: -0.1,
                true_peak_ceiling_dbtp: -1.0,
                clip_latch_consecutive_samples: 3,
                rms_convention: RmsScaleConvention::Aes17Sine,
            },
            CalibrationPreset::EbuR68ZeroDbu => Self {
                zero_ref_dbfs: -18.0,
                analog_ref_dbu: 0.0,
                nominal_spl_dbc: 79.0,
                headroom_warning_dbfs: -9.0,
                overload_threshold_dbfs: -0.1,
                true_peak_ceiling_dbtp: -1.0,
                clip_latch_consecutive_samples: 3,
                rms_convention: RmsScaleConvention::Aes17Sine,
            },
            CalibrationPreset::SmpteRp155 => Self {
                zero_ref_dbfs: -20.0,
                analog_ref_dbu: 4.0,
                nominal_spl_dbc: 83.0,
                headroom_warning_dbfs: -6.0,
                overload_threshold_dbfs: -0.1,
                true_peak_ceiling_dbtp: -1.0,
                clip_latch_consecutive_samples: 3,
                rms_convention: RmsScaleConvention::Aes17Sine,
            },
            CalibrationPreset::K20Film => Self {
                zero_ref_dbfs: -20.0,
                analog_ref_dbu: 4.0,
                nominal_spl_dbc: 83.0,
                headroom_warning_dbfs: -16.0,
                overload_threshold_dbfs: -0.1,
                true_peak_ceiling_dbtp: -1.0,
                clip_latch_consecutive_samples: 3,
                rms_convention: RmsScaleConvention::Aes17Sine,
            },
            CalibrationPreset::K14Music => Self {
                zero_ref_dbfs: -14.0,
                analog_ref_dbu: 4.0,
                nominal_spl_dbc: 83.0,
                headroom_warning_dbfs: -10.0,
                overload_threshold_dbfs: -0.1,
                true_peak_ceiling_dbtp: -1.0,
                clip_latch_consecutive_samples: 3,
                rms_convention: RmsScaleConvention::Aes17Sine,
            },
            CalibrationPreset::K12Broadcast => Self {
                zero_ref_dbfs: -12.0,
                analog_ref_dbu: 4.0,
                nominal_spl_dbc: 83.0,
                headroom_warning_dbfs: -8.0,
                overload_threshold_dbfs: -0.1,
                true_peak_ceiling_dbtp: -1.0,
                clip_latch_consecutive_samples: 3,
                rms_convention: RmsScaleConvention::Aes17Sine,
            },
            CalibrationPreset::ConsumerMinus10Dbv => Self {
                zero_ref_dbfs: -14.0,
                analog_ref_dbu: -10.0 - DBU_TO_DBV_OFFSET,
                nominal_spl_dbc: 75.0,
                headroom_warning_dbfs: -6.0,
                overload_threshold_dbfs: -0.1,
                true_peak_ceiling_dbtp: -1.0,
                clip_latch_consecutive_samples: 3,
                rms_convention: RmsScaleConvention::Aes17Sine,
            },
        }
    }

    pub fn validate(&self) -> Result<(), MeteringSpecError> {
        ensure_finite(self.zero_ref_dbfs, "0 VU/基准电平 dBFS")?;
        ensure_finite(self.analog_ref_dbu, "模拟基准电平 dBu")?;
        ensure_finite(self.nominal_spl_dbc, "监听标称声压级 dBC")?;
        ensure_finite(self.headroom_warning_dbfs, "余量预警阈值 dBFS")?;
        ensure_finite(self.overload_threshold_dbfs, "过载削波阈值 dBFS")?;
        ensure_finite(self.true_peak_ceiling_dbtp, "真峰值上限 dBTP")?;

        if self.zero_ref_dbfs < -36.0 || self.zero_ref_dbfs > -6.0 {
            return Err(MeteringSpecError::InvalidCalibration {
                detail_zh: format!(
                    "基准电平 {:.2} dBFS 超出 [-36.0, -6.0] dBFS 工程允许范围",
                    self.zero_ref_dbfs
                ),
            });
        }
        if self.analog_ref_dbu < -20.0 || self.analog_ref_dbu > 24.0 {
            return Err(MeteringSpecError::InvalidCalibration {
                detail_zh: format!(
                    "模拟基准电平 {:.2} dBu 超出 [-20.0, 24.0] dBu 允许范围",
                    self.analog_ref_dbu
                ),
            });
        }
        if self.nominal_spl_dbc < 50.0 || self.nominal_spl_dbc > 110.0 {
            return Err(MeteringSpecError::InvalidCalibration {
                detail_zh: format!(
                    "监听标称声压级 {:.2} dBC 超出 [50.0, 110.0] dBC 范围",
                    self.nominal_spl_dbc
                ),
            });
        }
        if self.headroom_warning_dbfs <= self.zero_ref_dbfs
            || self.headroom_warning_dbfs >= self.overload_threshold_dbfs
        {
            return Err(MeteringSpecError::InvalidCalibration {
                detail_zh: format!(
                    "余量预警阈值 {:.2} dBFS 必须严格介于基准电平 {:.2} dBFS 与过载阈值 {:.2} dBFS 之间",
                    self.headroom_warning_dbfs, self.zero_ref_dbfs, self.overload_threshold_dbfs
                ),
            });
        }
        if self.overload_threshold_dbfs > 6.0 || self.overload_threshold_dbfs < -6.0 {
            return Err(MeteringSpecError::InvalidCalibration {
                detail_zh: format!(
                    "过载削波阈值 {:.2} dBFS 超出 [-6.0, 6.0] dBFS 范围",
                    self.overload_threshold_dbfs
                ),
            });
        }
        if self.true_peak_ceiling_dbtp > 3.0 || self.true_peak_ceiling_dbtp < -12.0 {
            return Err(MeteringSpecError::InvalidCalibration {
                detail_zh: format!(
                    "真峰值上限 {:.2} dBTP 超出 [-12.0, 3.0] dBTP 范围",
                    self.true_peak_ceiling_dbtp
                ),
            });
        }
        if self.clip_latch_consecutive_samples == 0 || self.clip_latch_consecutive_samples > 64 {
            return Err(MeteringSpecError::InvalidCalibration {
                detail_zh: format!(
                    "连续削波锁存采样数 {} 必须位于 [1, 64] 区间内",
                    self.clip_latch_consecutive_samples
                ),
            });
        }
        Ok(())
    }

    pub fn digital_headroom_db(&self) -> f64 {
        -self.zero_ref_dbfs
    }

    pub fn analog_clipping_dbu(&self) -> f64 {
        self.analog_ref_dbu + self.digital_headroom_db()
    }
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() {
        return DB_FLOOR_MIN;
    }
    let abs_amp = amplitude.abs();
    if abs_amp <= 1e-12 {
        return DB_FLOOR_MIN;
    }
    let db = 20.0 * abs_amp.log10();
    if db < DB_FLOOR_MIN { DB_FLOOR_MIN } else { db }
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() || dbfs <= DB_FLOOR_MIN {
        return 0.0;
    }
    10.0_f64.powf(dbfs / 20.0)
}

pub fn rms_to_dbfs(rms_amplitude: f64, convention: RmsScaleConvention) -> f64 {
    let base = linear_to_dbfs(rms_amplitude);
    if base <= DB_FLOOR_MIN {
        return DB_FLOOR_MIN;
    }
    base + convention.offset_db()
}

pub fn dbfs_to_vu(dbfs: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    dbfs - cal.zero_ref_dbfs
}

pub fn vu_to_dbfs(vu: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    vu + cal.zero_ref_dbfs
}

pub fn dbfs_to_dbu(dbfs: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    (dbfs - cal.zero_ref_dbfs) + cal.analog_ref_dbu
}

pub fn dbu_to_dbfs(dbu: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    (dbu - cal.analog_ref_dbu) + cal.zero_ref_dbfs
}

pub fn dbu_to_dbv(dbu: f64) -> f64 {
    dbu + DBU_TO_DBV_OFFSET
}

pub fn dbv_to_dbu(dbv: f64) -> f64 {
    dbv - DBU_TO_DBV_OFFSET
}

pub fn dbfs_to_bbc_ppm(dbfs: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    4.0 + (dbfs - cal.zero_ref_dbfs) / 4.0
}

pub fn bbc_ppm_to_dbfs(ppm_mark: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    cal.zero_ref_dbfs + (ppm_mark - 4.0) * 4.0
}

pub fn dbfs_to_ebu_ppm(dbfs: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    dbfs - cal.zero_ref_dbfs
}

pub fn ebu_ppm_to_dbfs(ebu_db: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    cal.zero_ref_dbfs + ebu_db
}

pub fn dbfs_to_spl_dbc(dbfs: f64, cal: &ReferenceCalibrationSpec) -> f64 {
    cal.nominal_spl_dbc + (dbfs - cal.zero_ref_dbfs)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BallisticsCoeffs {
    pub sample_rate_hz: u32,
    pub attack_alpha: f64,
    pub release_alpha: f64,
    pub release_db_per_sample: f64,
    pub peak_hold_samples: u64,
    pub peak_hold_decay_db_per_sample: f64,
    pub vu_damping_ratio: f64,
    pub vu_omega_rad_per_sample: f64,
}

impl BallisticsCoeffs {
    pub fn compute(
        profile: &BallisticsProfile,
        sample_rate_hz: u32,
    ) -> Result<Self, MeteringSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        profile.validate()?;
        let sr = sample_rate_hz as f64;

        let attack_alpha = if profile.integration_time_ms <= 0.0 {
            1.0
        } else {
            let tau_sec = match profile.standard {
                MeterStandard::PpmTypeIDin45406
                | MeterStandard::PpmTypeINordicN9
                | MeterStandard::PpmTypeIIaBbc
                | MeterStandard::PpmTypeIIbEbu => (profile.integration_time_ms / 1000.0) / 4.6,
                MeterStandard::VuAnsiC165 => {
                    (profile.integration_time_ms / 1000.0) / 4.605170185988091
                }
                _ => profile.integration_time_ms / 1000.0,
            };
            1.0 - (-1.0 / (tau_sec * sr)).exp()
        };

        let release_tau_sec = (profile.return_time_ms / 1000.0)
            / (profile.return_drop_db * core::f64::consts::LN_10 / 20.0);
        let release_alpha = 1.0 - (-1.0 / (release_tau_sec * sr)).exp();
        let release_db_per_sample = profile.return_rate_db_per_sec() / sr;

        let peak_hold_samples = ((profile.peak_hold_ms / 1000.0) * sr).round() as u64;
        let peak_hold_decay_db_per_sample = profile.peak_hold_decay_db_per_sec / sr;

        let overshoot_ratio = (profile.overshoot_percent / 100.0).clamp(0.0, 0.15);
        let vu_damping_ratio = if overshoot_ratio <= 1e-6 {
            1.0
        } else {
            let ln_os = overshoot_ratio.ln();
            let ln_sq = ln_os * ln_os;
            (-ln_os / (PI * PI + ln_sq).sqrt()).clamp(0.5, 1.0)
        };
        let rise_sec = (profile.integration_time_ms / 1000.0).max(0.001);
        let omega_n = if vu_damping_ratio < 0.999 {
            let wd_factor = (1.0 - vu_damping_ratio * vu_damping_ratio).sqrt();
            let theta = (wd_factor / vu_damping_ratio).atan();
            (PI - theta) / (rise_sec * wd_factor)
        } else {
            4.75 / rise_sec
        };
        let vu_omega_rad_per_sample = omega_n / sr;

        Ok(Self {
            sample_rate_hz,
            attack_alpha,
            release_alpha,
            release_db_per_sample,
            peak_hold_samples,
            peak_hold_decay_db_per_sample,
            vu_damping_ratio,
            vu_omega_rad_per_sample,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ScalePoint {
    pub level_db: f64,
    pub normalized_pos: f64,
    pub label: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MeterScaleSpec {
    pub standard: MeterStandard,
    pub points: Vec<ScalePoint>,
}

impl MeterScaleSpec {
    pub fn preset(standard: MeterStandard) -> Self {
        let points = match standard {
            MeterStandard::VuAnsiC165 => vec![
                ScalePoint {
                    level_db: -20.0,
                    normalized_pos: 0.0,
                    label: "-20".to_string(),
                },
                ScalePoint {
                    level_db: -10.0,
                    normalized_pos: 0.24,
                    label: "-10".to_string(),
                },
                ScalePoint {
                    level_db: -7.0,
                    normalized_pos: 0.36,
                    label: "-7".to_string(),
                },
                ScalePoint {
                    level_db: -5.0,
                    normalized_pos: 0.46,
                    label: "-5".to_string(),
                },
                ScalePoint {
                    level_db: -3.0,
                    normalized_pos: 0.58,
                    label: "-3".to_string(),
                },
                ScalePoint {
                    level_db: -1.0,
                    normalized_pos: 0.69,
                    label: "-1".to_string(),
                },
                ScalePoint {
                    level_db: 0.0,
                    normalized_pos: 0.75,
                    label: "0".to_string(),
                },
                ScalePoint {
                    level_db: 1.0,
                    normalized_pos: 0.83,
                    label: "+1".to_string(),
                },
                ScalePoint {
                    level_db: 2.0,
                    normalized_pos: 0.91,
                    label: "+2".to_string(),
                },
                ScalePoint {
                    level_db: 3.0,
                    normalized_pos: 1.0,
                    label: "+3".to_string(),
                },
            ],
            MeterStandard::PpmTypeIIaBbc => vec![
                ScalePoint {
                    level_db: -12.0,
                    normalized_pos: 0.0,
                    label: "1".to_string(),
                },
                ScalePoint {
                    level_db: -8.0,
                    normalized_pos: 1.0 / 6.0,
                    label: "2".to_string(),
                },
                ScalePoint {
                    level_db: -4.0,
                    normalized_pos: 2.0 / 6.0,
                    label: "3".to_string(),
                },
                ScalePoint {
                    level_db: 0.0,
                    normalized_pos: 3.0 / 6.0,
                    label: "4".to_string(),
                },
                ScalePoint {
                    level_db: 4.0,
                    normalized_pos: 4.0 / 6.0,
                    label: "5".to_string(),
                },
                ScalePoint {
                    level_db: 8.0,
                    normalized_pos: 5.0 / 6.0,
                    label: "6".to_string(),
                },
                ScalePoint {
                    level_db: 12.0,
                    normalized_pos: 1.0,
                    label: "7".to_string(),
                },
            ],
            MeterStandard::PpmTypeIIbEbu => vec![
                ScalePoint {
                    level_db: -12.0,
                    normalized_pos: 0.0,
                    label: "-12".to_string(),
                },
                ScalePoint {
                    level_db: -8.0,
                    normalized_pos: 1.0 / 6.0,
                    label: "-8".to_string(),
                },
                ScalePoint {
                    level_db: -4.0,
                    normalized_pos: 2.0 / 6.0,
                    label: "-4".to_string(),
                },
                ScalePoint {
                    level_db: 0.0,
                    normalized_pos: 3.0 / 6.0,
                    label: "TEST".to_string(),
                },
                ScalePoint {
                    level_db: 4.0,
                    normalized_pos: 4.0 / 6.0,
                    label: "+4".to_string(),
                },
                ScalePoint {
                    level_db: 8.0,
                    normalized_pos: 5.0 / 6.0,
                    label: "+8".to_string(),
                },
                ScalePoint {
                    level_db: 12.0,
                    normalized_pos: 1.0,
                    label: "+12".to_string(),
                },
            ],
            MeterStandard::PpmTypeIDin45406 => vec![
                ScalePoint {
                    level_db: -50.0,
                    normalized_pos: 0.0,
                    label: "-50".to_string(),
                },
                ScalePoint {
                    level_db: -40.0,
                    normalized_pos: 0.12,
                    label: "-40".to_string(),
                },
                ScalePoint {
                    level_db: -30.0,
                    normalized_pos: 0.25,
                    label: "-30".to_string(),
                },
                ScalePoint {
                    level_db: -20.0,
                    normalized_pos: 0.42,
                    label: "-20".to_string(),
                },
                ScalePoint {
                    level_db: -10.0,
                    normalized_pos: 0.65,
                    label: "-10".to_string(),
                },
                ScalePoint {
                    level_db: -5.0,
                    normalized_pos: 0.78,
                    label: "-5".to_string(),
                },
                ScalePoint {
                    level_db: 0.0,
                    normalized_pos: 0.90,
                    label: "0".to_string(),
                },
                ScalePoint {
                    level_db: 5.0,
                    normalized_pos: 1.0,
                    label: "+5".to_string(),
                },
            ],
            MeterStandard::PpmTypeINordicN9 => vec![
                ScalePoint {
                    level_db: -42.0,
                    normalized_pos: 0.0,
                    label: "-42".to_string(),
                },
                ScalePoint {
                    level_db: -24.0,
                    normalized_pos: 0.25,
                    label: "-24".to_string(),
                },
                ScalePoint {
                    level_db: -12.0,
                    normalized_pos: 0.48,
                    label: "-12".to_string(),
                },
                ScalePoint {
                    level_db: -6.0,
                    normalized_pos: 0.62,
                    label: "-6".to_string(),
                },
                ScalePoint {
                    level_db: 0.0,
                    normalized_pos: 0.76,
                    label: "TEST".to_string(),
                },
                ScalePoint {
                    level_db: 6.0,
                    normalized_pos: 0.88,
                    label: "+6".to_string(),
                },
                ScalePoint {
                    level_db: 9.0,
                    normalized_pos: 0.94,
                    label: "+9".to_string(),
                },
                ScalePoint {
                    level_db: 12.0,
                    normalized_pos: 1.0,
                    label: "+12".to_string(),
                },
            ],
            MeterStandard::DigitalSamplePeak | MeterStandard::ItuBs1770TruePeak => vec![
                ScalePoint {
                    level_db: -70.0,
                    normalized_pos: 0.0,
                    label: "-70".to_string(),
                },
                ScalePoint {
                    level_db: -60.0,
                    normalized_pos: 0.025,
                    label: "-60".to_string(),
                },
                ScalePoint {
                    level_db: -50.0,
                    normalized_pos: 0.075,
                    label: "-50".to_string(),
                },
                ScalePoint {
                    level_db: -40.0,
                    normalized_pos: 0.15,
                    label: "-40".to_string(),
                },
                ScalePoint {
                    level_db: -30.0,
                    normalized_pos: 0.30,
                    label: "-30".to_string(),
                },
                ScalePoint {
                    level_db: -20.0,
                    normalized_pos: 0.50,
                    label: "-20".to_string(),
                },
                ScalePoint {
                    level_db: -10.0,
                    normalized_pos: 0.75,
                    label: "-10".to_string(),
                },
                ScalePoint {
                    level_db: 0.0,
                    normalized_pos: 1.0,
                    label: "0".to_string(),
                },
            ],
            MeterStandard::KSystem12 => build_k_scale(12.0),
            MeterStandard::KSystem14 => build_k_scale(14.0),
            MeterStandard::KSystem20 => build_k_scale(20.0),
        };
        Self { standard, points }
    }

    pub fn validate(&self) -> Result<(), MeteringSpecError> {
        if self.points.len() < 2 {
            return Err(MeteringSpecError::InvalidScaleSpec {
                detail_zh: "刻度映射表至少需要包含 2 个单调递增刻度锚点".to_string(),
            });
        }
        let mut prev_db = f64::NEG_INFINITY;
        let mut prev_pos = -1.0;
        for pt in &self.points {
            ensure_finite(pt.level_db, "刻度电平值")?;
            ensure_finite(pt.normalized_pos, "刻度归一化位置")?;
            if pt.normalized_pos < 0.0 || pt.normalized_pos > 1.0 {
                return Err(MeteringSpecError::InvalidScaleSpec {
                    detail_zh: format!(
                        "刻度点“{}”的归一化位置 {:.4} 超出 [0.0, 1.0] 范围",
                        pt.label, pt.normalized_pos
                    ),
                });
            }
            if pt.level_db <= prev_db || pt.normalized_pos <= prev_pos {
                return Err(MeteringSpecError::InvalidScaleSpec {
                    detail_zh: format!(
                        "刻度点“{}”未满足电平与归一化位置严格单调递增约束",
                        pt.label
                    ),
                });
            }
            prev_db = pt.level_db;
            prev_pos = pt.normalized_pos;
        }
        Ok(())
    }

    pub fn map_db_to_normalized(&self, level_db: f64) -> f64 {
        if !level_db.is_finite() || self.points.is_empty() {
            return 0.0;
        }
        let first = &self.points[0];
        if level_db <= first.level_db {
            return first.normalized_pos;
        }
        let last = &self.points[self.points.len() - 1];
        if level_db >= last.level_db {
            return last.normalized_pos;
        }
        for pair in self.points.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            if level_db >= a.level_db && level_db <= b.level_db {
                let span = b.level_db - a.level_db;
                if span <= 0.0 {
                    return a.normalized_pos;
                }
                let t = (level_db - a.level_db) / span;
                return a.normalized_pos + t * (b.normalized_pos - a.normalized_pos);
            }
        }
        last.normalized_pos
    }
}

fn build_k_scale(headroom_db: f64) -> Vec<ScalePoint> {
    vec![
        ScalePoint {
            level_db: -48.0,
            normalized_pos: 0.0,
            label: "-48".to_string(),
        },
        ScalePoint {
            level_db: -24.0,
            normalized_pos: 0.25,
            label: "-24".to_string(),
        },
        ScalePoint {
            level_db: -12.0,
            normalized_pos: 0.45,
            label: "-12".to_string(),
        },
        ScalePoint {
            level_db: -6.0,
            normalized_pos: 0.58,
            label: "-6".to_string(),
        },
        ScalePoint {
            level_db: 0.0,
            normalized_pos: 0.72,
            label: "0".to_string(),
        },
        ScalePoint {
            level_db: headroom_db * 0.5,
            normalized_pos: 0.86,
            label: format!("+{:.0}", headroom_db * 0.5),
        },
        ScalePoint {
            level_db: headroom_db,
            normalized_pos: 1.0,
            label: format!("+{:.0}", headroom_db),
        },
    ]
}

#[derive(Clone, Debug)]
struct TruePeakFilter4x {
    history: [f64; 12],
    phases: [[f64; 12]; 4],
}

impl TruePeakFilter4x {
    fn new() -> Self {
        let mut phases = [[0.0_f64; 12]; 4];
        for p in 0..4 {
            let frac = (p as f64) * 0.25;
            let mut sum = 0.0;
            for k in 0..12 {
                let x = (k as f64) - 5.0 - frac;
                let sinc = if x.abs() < 1e-12 {
                    1.0
                } else {
                    (PI * x).sin() / (PI * x)
                };
                let w = 0.54 - 0.46 * ((2.0 * PI * (k as f64)) / 11.0).cos();
                let coeff = sinc * w;
                phases[p][k] = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for coeff in &mut phases[p] {
                    *coeff /= sum;
                }
            }
        }
        Self {
            history: [0.0; 12],
            phases,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0; 12];
    }

    fn process_sample(&mut self, sample: f64) -> f64 {
        for idx in (1..12).rev() {
            self.history[idx] = self.history[idx - 1];
        }
        self.history[0] = sample;

        let mut max_abs = sample.abs();
        for phase in &self.phases {
            let mut acc = 0.0;
            for k in 0..12 {
                acc += self.history[k] * phase[k];
            }
            let a = acc.abs();
            if a > max_abs {
                max_abs = a;
            }
        }
        max_abs
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MeterFrameReading {
    pub standard: MeterStandard,
    pub display_db: f64,
    pub dbfs: f64,
    pub dbu: f64,
    pub dbv: f64,
    pub spl_dbc: f64,
    pub bbc_ppm_mark: f64,
    pub peak_hold_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub normalized_position: f64,
    pub zone: MeterZone,
    pub clip_latched: bool,
    pub clip_event_count: u64,
    pub processed_samples: u64,
}

#[derive(Clone, Debug)]
pub struct ChannelMeterState {
    profile: BallisticsProfile,
    calibration: ReferenceCalibrationSpec,
    scale: MeterScaleSpec,
    coeffs: BallisticsCoeffs,
    envelope_linear: f64,
    envelope_db: f64,
    rms_power: f64,
    vu_pos: f64,
    vu_vel: f64,
    peak_hold_dbfs: f64,
    peak_hold_remaining: u64,
    true_peak_filter: TruePeakFilter4x,
    true_peak_max_dbtp: f64,
    consecutive_clip_samples: u32,
    clip_latched: bool,
    clip_event_count: u64,
    processed_samples: u64,
}

impl ChannelMeterState {
    pub fn new(
        profile: BallisticsProfile,
        calibration: ReferenceCalibrationSpec,
        sample_rate_hz: u32,
    ) -> Result<Self, MeteringSpecError> {
        profile.validate()?;
        calibration.validate()?;
        let coeffs = BallisticsCoeffs::compute(&profile, sample_rate_hz)?;
        let scale = MeterScaleSpec::preset(profile.standard);
        scale.validate()?;
        Ok(Self {
            profile,
            calibration,
            scale,
            coeffs,
            envelope_linear: 0.0,
            envelope_db: DB_FLOOR_MIN,
            rms_power: 0.0,
            vu_pos: 0.0,
            vu_vel: 0.0,
            peak_hold_dbfs: DB_FLOOR_MIN,
            peak_hold_remaining: 0,
            true_peak_filter: TruePeakFilter4x::new(),
            true_peak_max_dbtp: DB_FLOOR_MIN,
            consecutive_clip_samples: 0,
            clip_latched: false,
            clip_event_count: 0,
            processed_samples: 0,
        })
    }

    pub fn with_custom_scale(mut self, scale: MeterScaleSpec) -> Result<Self, MeteringSpecError> {
        scale.validate()?;
        self.scale = scale;
        Ok(self)
    }

    pub fn profile(&self) -> BallisticsProfile {
        self.profile
    }

    pub fn calibration(&self) -> ReferenceCalibrationSpec {
        self.calibration
    }

    pub fn coeffs(&self) -> BallisticsCoeffs {
        self.coeffs
    }

    pub fn reset_all(&mut self) {
        self.envelope_linear = 0.0;
        self.envelope_db = DB_FLOOR_MIN;
        self.rms_power = 0.0;
        self.vu_pos = 0.0;
        self.vu_vel = 0.0;
        self.peak_hold_dbfs = DB_FLOOR_MIN;
        self.peak_hold_remaining = 0;
        self.true_peak_filter.reset();
        self.true_peak_max_dbtp = DB_FLOOR_MIN;
        self.consecutive_clip_samples = 0;
        self.clip_latched = false;
        self.clip_event_count = 0;
        self.processed_samples = 0;
    }

    pub fn reset_clip_and_hold(&mut self) {
        self.peak_hold_dbfs = self.envelope_db;
        self.peak_hold_remaining = 0;
        self.true_peak_max_dbtp = self.envelope_db;
        self.consecutive_clip_samples = 0;
        self.clip_latched = false;
    }

    pub fn process_sample(&mut self, sample: f64) -> Result<(), MeteringSpecError> {
        if !sample.is_finite() {
            return Err(MeteringSpecError::NonFiniteValue {
                field_zh: "音频采样值".to_string(),
            });
        }
        let abs_val = sample.abs();
        let tp_amp = self.true_peak_filter.process_sample(sample);
        let tp_db = linear_to_dbfs(tp_amp);
        if tp_db > self.true_peak_max_dbtp {
            self.true_peak_max_dbtp = tp_db;
        }

        let sample_db = linear_to_dbfs(abs_val);
        if tp_db >= self.calibration.true_peak_ceiling_dbtp {
            if !self.clip_latched {
                self.clip_event_count = self.clip_event_count.saturating_add(1);
            }
            self.clip_latched = true;
        }
        if sample_db >= self.calibration.overload_threshold_dbfs {
            self.consecutive_clip_samples = self.consecutive_clip_samples.saturating_add(1);
            if self.consecutive_clip_samples >= self.calibration.clip_latch_consecutive_samples {
                if !self.clip_latched {
                    self.clip_event_count = self.clip_event_count.saturating_add(1);
                }
                self.clip_latched = true;
            }
        } else {
            self.consecutive_clip_samples = 0;
        }

        match self.profile.detector {
            DetectorTopology::AverageRectified => {
                let sine_equiv = abs_val * (PI * 0.5);
                let w = self.coeffs.vu_omega_rad_per_sample;
                let z = self.coeffs.vu_damping_ratio;
                let accel = w * w * (sine_equiv - self.vu_pos) - 2.0 * z * w * self.vu_vel;
                self.vu_vel += accel;
                self.vu_pos = (self.vu_pos + self.vu_vel).max(0.0);
                self.envelope_linear = self.vu_pos;
                self.envelope_db = linear_to_dbfs(self.envelope_linear);
            }
            DetectorTopology::RmsWindow => {
                let sq = sample * sample;
                self.rms_power += self.coeffs.attack_alpha * (sq - self.rms_power);
                let rms = self.rms_power.max(0.0).sqrt();
                self.envelope_linear = rms;
                self.envelope_db = rms_to_dbfs(rms, self.calibration.rms_convention);
            }
            DetectorTopology::QuasiPeak => {
                if abs_val >= self.envelope_linear {
                    self.envelope_linear +=
                        self.coeffs.attack_alpha * (abs_val - self.envelope_linear);
                    self.envelope_db = linear_to_dbfs(self.envelope_linear);
                } else {
                    let next_db =
                        (self.envelope_db - self.coeffs.release_db_per_sample).max(DB_FLOOR_MIN);
                    let next_lin = dbfs_to_linear(next_db);
                    if abs_val > next_lin {
                        self.envelope_linear = abs_val;
                        self.envelope_db = linear_to_dbfs(abs_val);
                    } else {
                        self.envelope_linear = next_lin;
                        self.envelope_db = next_db;
                    }
                }
            }
            DetectorTopology::SamplePeak => {
                if sample_db >= self.envelope_db {
                    self.envelope_db = sample_db;
                    self.envelope_linear = abs_val;
                } else {
                    self.envelope_db =
                        (self.envelope_db - self.coeffs.release_db_per_sample).max(DB_FLOOR_MIN);
                    self.envelope_linear = dbfs_to_linear(self.envelope_db);
                }
            }
            DetectorTopology::TruePeak4x => {
                if tp_db >= self.envelope_db {
                    self.envelope_db = tp_db;
                    self.envelope_linear = tp_amp;
                } else {
                    self.envelope_db =
                        (self.envelope_db - self.coeffs.release_db_per_sample).max(DB_FLOOR_MIN);
                    self.envelope_linear = dbfs_to_linear(self.envelope_db);
                }
            }
        }

        let current_peak_ref = match self.profile.detector {
            DetectorTopology::TruePeak4x => tp_db,
            _ => self.envelope_db,
        };
        if current_peak_ref >= self.peak_hold_dbfs {
            self.peak_hold_dbfs = current_peak_ref;
            self.peak_hold_remaining = self.coeffs.peak_hold_samples;
        } else if !self.profile.infinite_peak_hold {
            if self.peak_hold_remaining > 0 {
                self.peak_hold_remaining -= 1;
            } else {
                self.peak_hold_dbfs = (self.peak_hold_dbfs
                    - self.coeffs.peak_hold_decay_db_per_sample)
                    .max(self.envelope_db);
            }
        }

        self.processed_samples = self.processed_samples.saturating_add(1);
        Ok(())
    }

    pub fn process_block(
        &mut self,
        samples: &[f64],
    ) -> Result<MeterFrameReading, MeteringSpecError> {
        if samples.is_empty() {
            return Err(MeteringSpecError::EmptyAudioBlock);
        }
        for &s in samples {
            self.process_sample(s)?;
        }
        Ok(self.reading())
    }

    pub fn reading(&self) -> MeterFrameReading {
        let dbfs = self.envelope_db;
        let display_db = match self.profile.standard {
            MeterStandard::DigitalSamplePeak | MeterStandard::ItuBs1770TruePeak => dbfs,
            _ => dbfs - self.calibration.zero_ref_dbfs,
        };
        let dbu = dbfs_to_dbu(dbfs, &self.calibration);
        let dbv = dbu_to_dbv(dbu);
        let spl_dbc = dbfs_to_spl_dbc(dbfs, &self.calibration);
        let bbc_ppm_mark = dbfs_to_bbc_ppm(dbfs, &self.calibration);
        let normalized_position = self.scale.map_db_to_normalized(display_db);
        let zone = classify_zone(dbfs, self.clip_latched, &self.calibration);

        MeterFrameReading {
            standard: self.profile.standard,
            display_db,
            dbfs,
            dbu,
            dbv,
            spl_dbc,
            bbc_ppm_mark,
            peak_hold_dbfs: self.peak_hold_dbfs,
            true_peak_dbtp: self.true_peak_max_dbtp,
            normalized_position,
            zone,
            clip_latched: self.clip_latched,
            clip_event_count: self.clip_event_count,
            processed_samples: self.processed_samples,
        }
    }
}

fn classify_zone(dbfs: f64, clip_latched: bool, cal: &ReferenceCalibrationSpec) -> MeterZone {
    if clip_latched || dbfs >= cal.overload_threshold_dbfs {
        MeterZone::OverloadClip
    } else if dbfs >= cal.headroom_warning_dbfs {
        MeterZone::HeadroomWarning
    } else if dbfs <= -60.0 {
        MeterZone::Floor
    } else {
        MeterZone::Nominal
    }
}

#[derive(Clone, Debug)]
pub struct ChannelStripMeterSlot {
    pub channel_id: String,
    pub label_zh: String,
    pub link_mode: ChannelLinkMode,
    pub channel_count: usize,
    pub meters: Vec<ChannelMeterState>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct StripMeterSummary {
    pub channel_id: String,
    pub label_zh: String,
    pub link_mode: ChannelLinkMode,
    pub per_channel: Vec<MeterFrameReading>,
    pub linked_dbfs: f64,
    pub linked_display_db: f64,
    pub any_clip_latched: bool,
    pub worst_zone: MeterZone,
}

#[derive(Clone, Debug)]
pub struct MixerMeterBank {
    sample_rate_hz: u32,
    global_calibration: ReferenceCalibrationSpec,
    slots: BTreeMap<String, ChannelStripMeterSlot>,
}

impl MixerMeterBank {
    pub fn new(
        sample_rate_hz: u32,
        global_calibration: ReferenceCalibrationSpec,
    ) -> Result<Self, MeteringSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        global_calibration.validate()?;
        Ok(Self {
            sample_rate_hz,
            global_calibration,
            slots: BTreeMap::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn global_calibration(&self) -> ReferenceCalibrationSpec {
        self.global_calibration
    }

    pub fn channel_ids(&self) -> BTreeSet<String> {
        self.slots.keys().cloned().collect()
    }

    pub fn register_strip(
        &mut self,
        channel_id: impl Into<String>,
        label_zh: impl Into<String>,
        profile: BallisticsProfile,
        calibration_override: Option<ReferenceCalibrationSpec>,
        link_mode: ChannelLinkMode,
        channel_count: usize,
    ) -> Result<(), MeteringSpecError> {
        let id = channel_id.into();
        if id.trim().is_empty() {
            return Err(MeteringSpecError::OutOfRange {
                field_zh: "通道标识".to_string(),
                detail_zh: "通道标识不能为空白字符串".to_string(),
            });
        }
        if self.slots.contains_key(&id) {
            return Err(MeteringSpecError::DuplicateChannelId { channel_id: id });
        }
        if channel_count == 0 || channel_count > 16 {
            return Err(MeteringSpecError::OutOfRange {
                field_zh: "通道声道数".to_string(),
                detail_zh: format!("声道数 {} 超出 [1, 16] 合法范围", channel_count),
            });
        }
        if link_mode == ChannelLinkMode::MidSide && channel_count != 2 {
            return Err(MeteringSpecError::OutOfRange {
                field_zh: "中侧声道联动".to_string(),
                detail_zh: format!(
                    "M/S 联动模式仅支持 2 声道立体声，当前为 {} 声道",
                    channel_count
                ),
            });
        }
        let cal = calibration_override.unwrap_or(self.global_calibration);
        cal.validate()?;
        profile.validate()?;
        let mut meters = Vec::with_capacity(channel_count);
        for _ in 0..channel_count {
            meters.push(ChannelMeterState::new(profile, cal, self.sample_rate_hz)?);
        }
        self.slots.insert(
            id.clone(),
            ChannelStripMeterSlot {
                channel_id: id,
                label_zh: label_zh.into(),
                link_mode,
                channel_count,
                meters,
            },
        );
        Ok(())
    }

    pub fn remove_strip(&mut self, channel_id: &str) -> Result<(), MeteringSpecError> {
        if self.slots.remove(channel_id).is_none() {
            return Err(MeteringSpecError::ChannelNotFound {
                channel_id: channel_id.to_string(),
            });
        }
        Ok(())
    }

    pub fn process_strip_block(
        &mut self,
        channel_id: &str,
        channel_buffers: &[&[f64]],
    ) -> Result<StripMeterSummary, MeteringSpecError> {
        let slot =
            self.slots
                .get_mut(channel_id)
                .ok_or_else(|| MeteringSpecError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                })?;
        if channel_buffers.len() != slot.channel_count {
            return Err(MeteringSpecError::ChannelCountMismatch {
                expected: slot.channel_count,
                actual: channel_buffers.len(),
            });
        }
        let block_len = channel_buffers[0].len();
        if block_len == 0 {
            return Err(MeteringSpecError::EmptyAudioBlock);
        }
        for buf in channel_buffers.iter().skip(1) {
            if buf.len() != block_len {
                return Err(MeteringSpecError::OutOfRange {
                    field_zh: "声道采样块长度".to_string(),
                    detail_zh: format!(
                        "各声道采样块长度不一致：首声道 {} 采样，其余声道 {} 采样",
                        block_len,
                        buf.len()
                    ),
                });
            }
        }

        if slot.link_mode == ChannelLinkMode::MidSide {
            let mut mid = Vec::with_capacity(block_len);
            let mut side = Vec::with_capacity(block_len);
            let scale = core::f64::consts::FRAC_1_SQRT_2;
            for idx in 0..block_len {
                let l = channel_buffers[0][idx];
                let r = channel_buffers[1][idx];
                mid.push((l + r) * scale);
                side.push((l - r) * scale);
            }
            slot.meters[0].process_block(&mid)?;
            slot.meters[1].process_block(&side)?;
        } else {
            for (meter, buf) in slot.meters.iter_mut().zip(channel_buffers.iter()) {
                meter.process_block(buf)?;
            }
        }

        Ok(summarize_slot(slot))
    }

    pub fn strip_summary(&self, channel_id: &str) -> Result<StripMeterSummary, MeteringSpecError> {
        let slot =
            self.slots
                .get(channel_id)
                .ok_or_else(|| MeteringSpecError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                })?;
        Ok(summarize_slot(slot))
    }

    pub fn reset_all_clips(&mut self) {
        for slot in self.slots.values_mut() {
            for meter in &mut slot.meters {
                meter.reset_clip_and_hold();
            }
        }
    }

    pub fn capture_snapshot(&self, revision: u64) -> MeterBankSnapshot {
        let mut strips = BTreeMap::new();
        for (id, slot) in &self.slots {
            strips.insert(id.clone(), summarize_slot(slot));
        }
        let mut snapshot = MeterBankSnapshot {
            revision,
            sample_rate_hz: self.sample_rate_hz,
            global_calibration: self.global_calibration,
            strips,
            checksum_fnv1a64: 0,
        };
        snapshot.checksum_fnv1a64 = snapshot.compute_checksum();
        snapshot
    }
}

fn summarize_slot(slot: &ChannelStripMeterSlot) -> StripMeterSummary {
    let per_channel: Vec<MeterFrameReading> = slot.meters.iter().map(|m| m.reading()).collect();
    let any_clip_latched = per_channel.iter().any(|r| r.clip_latched);
    let worst_zone = per_channel
        .iter()
        .map(|r| r.zone)
        .max()
        .unwrap_or(MeterZone::Floor);

    let linked_dbfs = match slot.link_mode {
        ChannelLinkMode::Independent | ChannelLinkMode::MaxLinked | ChannelLinkMode::MidSide => {
            per_channel
                .iter()
                .map(|r| r.dbfs)
                .fold(DB_FLOOR_MIN, f64::max)
        }
        ChannelLinkMode::RmsPowerSummed => {
            let mean_sq: f64 = per_channel
                .iter()
                .map(|r| {
                    let lin = dbfs_to_linear(r.dbfs);
                    lin * lin
                })
                .sum::<f64>()
                / (per_channel.len().max(1) as f64);
            linear_to_dbfs(mean_sq.sqrt())
        }
    };

    let ref_cal = slot
        .meters
        .first()
        .map(|m| m.calibration())
        .unwrap_or_else(|| ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu));
    let ref_std = slot
        .meters
        .first()
        .map(|m| m.profile().standard)
        .unwrap_or(MeterStandard::DigitalSamplePeak);
    let linked_display_db = match ref_std {
        MeterStandard::DigitalSamplePeak | MeterStandard::ItuBs1770TruePeak => linked_dbfs,
        _ => linked_dbfs - ref_cal.zero_ref_dbfs,
    };

    StripMeterSummary {
        channel_id: slot.channel_id.clone(),
        label_zh: slot.label_zh.clone(),
        link_mode: slot.link_mode,
        per_channel,
        linked_dbfs,
        linked_display_db,
        any_clip_latched,
        worst_zone,
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct MeterBankSnapshot {
    pub revision: u64,
    pub sample_rate_hz: u32,
    pub global_calibration: ReferenceCalibrationSpec,
    pub strips: BTreeMap<String, StripMeterSummary>,
    pub checksum_fnv1a64: u64,
}

impl MeterBankSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_u64(&mut h, self.revision);
        fnv_u64(&mut h, self.sample_rate_hz as u64);
        fnv_f64_quantized(&mut h, self.global_calibration.zero_ref_dbfs);
        fnv_f64_quantized(&mut h, self.global_calibration.analog_ref_dbu);
        fnv_f64_quantized(&mut h, self.global_calibration.nominal_spl_dbc);
        fnv_u64(
            &mut h,
            self.global_calibration.rms_convention.code_id() as u64,
        );
        for (id, strip) in &self.strips {
            fnv_str(&mut h, id);
            fnv_u64(&mut h, strip.link_mode.code_id() as u64);
            fnv_f64_quantized(&mut h, strip.linked_dbfs);
            fnv_u64(&mut h, u64::from(strip.any_clip_latched));
            fnv_u64(&mut h, strip.worst_zone.code_id() as u64);
            for r in &strip.per_channel {
                fnv_u64(&mut h, r.standard.code_id() as u64);
                fnv_f64_quantized(&mut h, r.dbfs);
                fnv_f64_quantized(&mut h, r.peak_hold_dbfs);
                fnv_f64_quantized(&mut h, r.true_peak_dbtp);
                fnv_u64(&mut h, r.clip_event_count);
                fnv_u64(&mut h, r.processed_samples);
            }
        }
        h
    }

    pub fn verify_integrity(&self) -> Result<(), MeteringSpecError> {
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv1a64 {
            return Err(MeteringSpecError::ChecksumMismatch {
                expected: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct StripDiffEntry {
    pub channel_id: String,
    pub linked_dbfs_delta: f64,
    pub clip_state_changed: bool,
    pub zone_before: MeterZone,
    pub zone_after: MeterZone,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MeterBankSnapshotDiff {
    pub added_channels: BTreeSet<String>,
    pub removed_channels: BTreeSet<String>,
    pub changed_strips: Vec<StripDiffEntry>,
}

pub fn diff_bank_snapshots(
    before: &MeterBankSnapshot,
    after: &MeterBankSnapshot,
) -> Result<MeterBankSnapshotDiff, MeteringSpecError> {
    before.verify_integrity()?;
    after.verify_integrity()?;

    let mut added_channels = BTreeSet::new();
    let mut removed_channels = BTreeSet::new();
    let mut changed_strips = Vec::new();

    for key in after.strips.keys() {
        if !before.strips.contains_key(key) {
            added_channels.insert(key.clone());
        }
    }
    for (key, old_strip) in &before.strips {
        match after.strips.get(key) {
            None => {
                removed_channels.insert(key.clone());
            }
            Some(new_strip) => {
                let delta = new_strip.linked_dbfs - old_strip.linked_dbfs;
                let clip_changed = new_strip.any_clip_latched != old_strip.any_clip_latched;
                let zone_changed = new_strip.worst_zone != old_strip.worst_zone;
                if delta.abs() > 1e-4 || clip_changed || zone_changed {
                    changed_strips.push(StripDiffEntry {
                        channel_id: key.clone(),
                        linked_dbfs_delta: delta,
                        clip_state_changed: clip_changed,
                        zone_before: old_strip.worst_zone,
                        zone_after: new_strip.worst_zone,
                    });
                }
            }
        }
    }

    Ok(MeterBankSnapshotDiff {
        added_channels,
        removed_channels,
        changed_strips,
    })
}

#[derive(Clone, PartialEq, Debug)]
pub struct CalibrationCheckItem {
    pub check_id: String,
    pub description_zh: String,
    pub target_db: f64,
    pub measured_db: f64,
    pub tolerance_db: f64,
    pub passed: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CalibrationAuditReport {
    pub standard: MeterStandard,
    pub sample_rate_hz: u32,
    pub calibration: ReferenceCalibrationSpec,
    pub checks: Vec<CalibrationCheckItem>,
    pub compliance_score_bps: u32,
    pub checksum_fnv1a64: u64,
}

impl CalibrationAuditReport {
    pub fn all_passed(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }

    pub fn render_summary_zh(&self) -> String {
        let passed_count = self.checks.iter().filter(|c| c.passed).count();
        let total = self.checks.len();
        let mut out = format!(
            "表头弹道与校准审计报告 | 标准：{} | 采样率：{} Hz | 0基准：{:.2} dBFS（{:.2} dBu） | 通过：{}/{} | 合规评分：{} bps | 校验和：0x{:016x}",
            self.standard.label_zh(),
            self.sample_rate_hz,
            self.calibration.zero_ref_dbfs,
            self.calibration.analog_ref_dbu,
            passed_count,
            total,
            self.compliance_score_bps,
            self.checksum_fnv1a64
        );
        for item in &self.checks {
            let status = if item.passed { "通过" } else { "失败" };
            out.push_str(&format!(
                "\n- [{}] {}：实测 {:.2} dB（目标 {:.2} dB，容差 ±{:.2} dB）",
                status, item.description_zh, item.measured_db, item.target_db, item.tolerance_db
            ));
        }
        out
    }
}

pub fn generate_sine_tone(
    sample_rate_hz: u32,
    freq_hz: f64,
    peak_dbfs: f64,
    duration_ms: f64,
    phase_rad: f64,
) -> Result<Vec<f64>, MeteringSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    ensure_finite(freq_hz, "正弦测试频率")?;
    ensure_finite(peak_dbfs, "正弦峰值电平")?;
    ensure_finite(duration_ms, "测试信号时长")?;
    ensure_finite(phase_rad, "初始相位")?;

    let nyquist = (sample_rate_hz as f64) * 0.5;
    if freq_hz <= 0.0 || freq_hz >= nyquist {
        return Err(MeteringSpecError::OutOfRange {
            field_zh: "正弦测试频率".to_string(),
            detail_zh: format!(
                "频率 {:.2} Hz 必须位于 (0, {:.2}) Hz 区间内",
                freq_hz, nyquist
            ),
        });
    }
    if duration_ms <= 0.0 || duration_ms > 30000.0 {
        return Err(MeteringSpecError::OutOfRange {
            field_zh: "测试信号时长".to_string(),
            detail_zh: format!("时长 {:.2} ms 超出 (0, 30000] ms 范围", duration_ms),
        });
    }
    let count = ((duration_ms / 1000.0) * (sample_rate_hz as f64)).round() as usize;
    let count = count.max(1);
    let amp = dbfs_to_linear(peak_dbfs);
    let sr = sample_rate_hz as f64;
    let mut out = Vec::with_capacity(count);
    for n in 0..count {
        let angle = 2.0 * PI * freq_hz * (n as f64) / sr + phase_rad;
        out.push(amp * angle.sin());
    }
    Ok(out)
}

pub fn run_ballistics_compliance_audit(
    profile: BallisticsProfile,
    calibration: ReferenceCalibrationSpec,
    sample_rate_hz: u32,
) -> Result<CalibrationAuditReport, MeteringSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    profile.validate()?;
    calibration.validate()?;

    let mut checks = Vec::new();
    let ref_dbfs = calibration.zero_ref_dbfs;

    let mut steady_meter = ChannelMeterState::new(profile, calibration, sample_rate_hz)?;
    let steady_ms = (profile.integration_time_ms * 5.0).clamp(400.0, 3500.0);
    let steady_tone = generate_sine_tone(sample_rate_hz, 1000.0, ref_dbfs, steady_ms, 0.0)?;
    let steady_reading = steady_meter.process_block(&steady_tone)?;
    let expected_steady = match profile.standard {
        MeterStandard::DigitalSamplePeak | MeterStandard::ItuBs1770TruePeak => ref_dbfs,
        _ => 0.0,
    };
    let steady_tol = match profile.detector {
        DetectorTopology::AverageRectified => 0.35,
        DetectorTopology::RmsWindow => {
            if calibration.rms_convention == RmsScaleConvention::Aes17Sine {
                0.35
            } else {
                3.25
            }
        }
        _ => 0.30,
    };
    checks.push(CalibrationCheckItem {
        check_id: "steady_alignment".to_string(),
        description_zh: "1 kHz 基准稳态正弦对齐检验".to_string(),
        target_db: expected_steady,
        measured_db: steady_reading.display_db,
        tolerance_db: steady_tol,
        passed: (steady_reading.display_db - expected_steady).abs() <= steady_tol,
    });

    if profile.integration_time_ms > 0.0 {
        let mut burst_meter = ChannelMeterState::new(profile, calibration, sample_rate_hz)?;
        let burst_freq = match profile.standard {
            MeterStandard::PpmTypeIDin45406
            | MeterStandard::PpmTypeINordicN9
            | MeterStandard::PpmTypeIIaBbc
            | MeterStandard::PpmTypeIIbEbu => 5000.0,
            _ => 1000.0,
        };
        let burst_tone = generate_sine_tone(
            sample_rate_hz,
            burst_freq,
            ref_dbfs,
            profile.integration_time_ms,
            0.0,
        )?;
        let burst_reading = burst_meter.process_block(&burst_tone)?;
        let (target_burst, burst_tol) = match profile.standard {
            MeterStandard::VuAnsiC165 => (0.0, 1.0),
            MeterStandard::PpmTypeIDin45406
            | MeterStandard::PpmTypeINordicN9
            | MeterStandard::PpmTypeIIaBbc
            | MeterStandard::PpmTypeIIbEbu => (-2.0, 1.5),
            _ => (-2.0, 2.5),
        };
        checks.push(CalibrationCheckItem {
            check_id: "integration_burst".to_string(),
            description_zh: format!("{:.0} ms 突发脉冲积分响应检验", profile.integration_time_ms),
            target_db: target_burst,
            measured_db: burst_reading.display_db,
            tolerance_db: burst_tol,
            passed: (burst_reading.display_db - target_burst).abs() <= burst_tol,
        });
    }

    let silence_len =
        ((profile.return_time_ms / 1000.0) * (sample_rate_hz as f64)).round() as usize;
    let silence = vec![0.0_f64; silence_len.max(1)];
    let before_drop = steady_meter.reading().display_db;
    let after_drop_reading = steady_meter.process_block(&silence)?;
    let actual_drop = before_drop - after_drop_reading.display_db;
    let drop_tol = match profile.detector {
        DetectorTopology::AverageRectified => 2.0,
        DetectorTopology::RmsWindow => 1.5,
        _ => 1.5,
    };
    let drop_passed = match profile.detector {
        DetectorTopology::AverageRectified => actual_drop >= profile.return_drop_db - drop_tol,
        _ => (actual_drop - profile.return_drop_db).abs() <= drop_tol,
    };
    checks.push(CalibrationCheckItem {
        check_id: "return_fallback".to_string(),
        description_zh: format!("{:.0} ms 静音回落衰减检验", profile.return_time_ms),
        target_db: profile.return_drop_db,
        measured_db: actual_drop,
        tolerance_db: drop_tol,
        passed: drop_passed,
    });

    let passed_count = checks.iter().filter(|c| c.passed).count() as u32;
    let total_count = checks.len().max(1) as u32;
    let compliance_score_bps = (passed_count * 10000) / total_count;

    let mut h = FNV_OFFSET_BASIS;
    fnv_u64(&mut h, profile.standard.code_id() as u64);
    fnv_u64(&mut h, sample_rate_hz as u64);
    fnv_f64_quantized(&mut h, calibration.zero_ref_dbfs);
    fnv_u64(&mut h, compliance_score_bps as u64);
    for c in &checks {
        fnv_str(&mut h, &c.check_id);
        fnv_f64_quantized(&mut h, c.measured_db);
        fnv_u64(&mut h, u64::from(c.passed));
    }

    Ok(CalibrationAuditReport {
        standard: profile.standard,
        sample_rate_hz,
        calibration,
        checks,
        compliance_score_bps,
        checksum_fnv1a64: h,
    })
}

fn validate_sample_rate(rate_hz: u32) -> Result<(), MeteringSpecError> {
    if !(8000..=768000).contains(&rate_hz) {
        return Err(MeteringSpecError::InvalidSampleRate { rate_hz });
    }
    Ok(())
}

fn ensure_finite(value: f64, field_zh: &str) -> Result<(), MeteringSpecError> {
    if !value.is_finite() {
        return Err(MeteringSpecError::NonFiniteValue {
            field_zh: field_zh.to_string(),
        });
    }
    Ok(())
}

fn fnv_bytes(state: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *state ^= u64::from(b);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_u64(state: &mut u64, val: u64) {
    fnv_bytes(state, &val.to_le_bytes());
}

fn fnv_str(state: &mut u64, s: &str) {
    fnv_u64(state, s.len() as u64);
    fnv_bytes(state, s.as_bytes());
}

fn fnv_f64_quantized(state: &mut u64, val: f64) {
    let q = if val.is_finite() {
        (val * 10000.0).round() as i64
    } else {
        i64::MIN
    };
    fnv_bytes(state, &q.to_le_bytes());
}

#[cfg(test)]
mod tests;
