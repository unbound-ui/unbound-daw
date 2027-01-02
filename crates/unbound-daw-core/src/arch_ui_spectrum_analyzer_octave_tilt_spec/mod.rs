use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpectrumTiltError {
    InvalidSampleRate {
        value_bits: u64,
    },
    InvalidFftSize {
        fft_size: usize,
    },
    InvalidCustomFraction {
        numerator: u32,
        denominator: u32,
    },
    InvalidTiltSlope {
        db_per_octave_bits: u64,
    },
    InvalidScaleRange {
        reason: String,
    },
    InvalidBallistics {
        field: String,
        value_bits: u64,
    },
    InvalidFloorClamp {
        value_bits: u64,
    },
    InvalidRenderPointCount {
        count: usize,
    },
    InvalidFrequency {
        freq_hz_bits: u64,
        min_hz_bits: u64,
        max_hz_bits: u64,
    },
    InvalidNormalizedPosition {
        value_bits: u64,
    },
    BinLengthMismatch {
        expected_len: usize,
        actual_len: usize,
    },
    PointLengthMismatch {
        expected_len: usize,
        actual_len: usize,
    },
    NonFiniteMagnitude {
        index: usize,
    },
    InvalidTimeStep {
        dt_ms_bits: u64,
    },
    EmptyFrequencyBand,
}

impl fmt::Display for SpectrumTiltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "采样率非法：{value} Hz，必须为有限值且位于 8000 至 768000 Hz 之间"
                )
            }
            Self::InvalidFftSize { fft_size } => {
                write!(
                    f,
                    "FFT 点数非法：{fft_size}，必须为 2 的幂次且位于 64 至 65536 之间"
                )
            }
            Self::InvalidCustomFraction {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "自定义倍频程分数非法：{numerator}/{denominator}，分子与分母均须大于 0 且平滑宽度不得超过 4.0 倍频程"
                )
            }
            Self::InvalidTiltSlope { db_per_octave_bits } => {
                let value = f64::from_bits(*db_per_octave_bits);
                write!(
                    f,
                    "倾斜斜率非法：{value} dB/oct，必须为有限值且位于 -12.0 至 +12.0 dB/oct 之间"
                )
            }
            Self::InvalidScaleRange { reason } => {
                write!(f, "显示刻度范围非法：{reason}")
            }
            Self::InvalidBallistics { field, value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "弹道时间参数非法（{field}）：{value} ms，必须为有限值且位于 0.0 至 10000.0 ms 之间"
                )
            }
            Self::InvalidFloorClamp { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "底噪截断电平非法：{value} dB，必须为有限值且位于 -240.0 至 0.0 dB 之间"
                )
            }
            Self::InvalidRenderPointCount { count } => {
                write!(f, "最大渲染点数非法：{count}，必须位于 16 至 8192 之间")
            }
            Self::InvalidFrequency {
                freq_hz_bits,
                min_hz_bits,
                max_hz_bits,
            } => {
                let freq = f64::from_bits(*freq_hz_bits);
                let min_hz = f64::from_bits(*min_hz_bits);
                let max_hz = f64::from_bits(*max_hz_bits);
                write!(
                    f,
                    "频率值越界：{freq} Hz，有效范围为 {min_hz} 至 {max_hz} Hz"
                )
            }
            Self::InvalidNormalizedPosition { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "归一化坐标非法：{value}，必须为有限值且位于 0.0 至 1.0 之间"
                )
            }
            Self::BinLengthMismatch {
                expected_len,
                actual_len,
            } => {
                write!(
                    f,
                    "频谱 bin 数量不匹配：需要 {expected_len} 个，实际传入 {actual_len} 个"
                )
            }
            Self::PointLengthMismatch {
                expected_len,
                actual_len,
            } => {
                write!(
                    f,
                    "分析点数量不匹配：需要 {expected_len} 个，实际传入 {actual_len} 个"
                )
            }
            Self::NonFiniteMagnitude { index } => {
                write!(f, "第 {index} 个频谱幅值不是有限浮点数")
            }
            Self::InvalidTimeStep { dt_ms_bits } => {
                let value = f64::from_bits(*dt_ms_bits);
                write!(f, "帧时间步长非法：{value} ms，必须为有限值且大于 0.0 ms")
            }
            Self::EmptyFrequencyBand => {
                write!(f, "分析点集合为空，无法汇总频段能量")
            }
        }
    }
}

impl Error for SpectrumTiltError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveSmoothingMode {
    Off,
    Octave1,
    Octave1Over2,
    Octave1Over3,
    Octave1Over6,
    Octave1Over12,
    Octave1Over24,
    Octave1Over48,
    CustomFraction { numerator: u32, denominator: u32 },
}

impl OctaveSmoothingMode {
    pub fn validate(&self) -> Result<(), SpectrumTiltError> {
        match *self {
            Self::CustomFraction {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(SpectrumTiltError::InvalidCustomFraction {
                        numerator,
                        denominator,
                    });
                }
                let octaves = f64::from(numerator) / f64::from(denominator);
                if !octaves.is_finite() || octaves <= 0.0 || octaves > 4.0 {
                    return Err(SpectrumTiltError::InvalidCustomFraction {
                        numerator,
                        denominator,
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn fraction_octaves(&self) -> Option<f64> {
        match *self {
            Self::Off => None,
            Self::Octave1 => Some(1.0),
            Self::Octave1Over2 => Some(1.0 / 2.0),
            Self::Octave1Over3 => Some(1.0 / 3.0),
            Self::Octave1Over6 => Some(1.0 / 6.0),
            Self::Octave1Over12 => Some(1.0 / 12.0),
            Self::Octave1Over24 => Some(1.0 / 24.0),
            Self::Octave1Over48 => Some(1.0 / 48.0),
            Self::CustomFraction {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    None
                } else {
                    Some(f64::from(numerator) / f64::from(denominator))
                }
            }
        }
    }

    pub fn half_bandwidth_ratio(&self) -> Option<f64> {
        self.fraction_octaves().map(|oct| 2.0_f64.powf(oct * 0.5))
    }

    pub fn display_label_zh(&self) -> String {
        match *self {
            Self::Off => String::from("关闭平滑"),
            Self::Octave1 => String::from("1 倍频程"),
            Self::Octave1Over2 => String::from("1/2 倍频程"),
            Self::Octave1Over3 => String::from("1/3 倍频程"),
            Self::Octave1Over6 => String::from("1/6 倍频程"),
            Self::Octave1Over12 => String::from("1/12 倍频程"),
            Self::Octave1Over24 => String::from("1/24 倍频程"),
            Self::Octave1Over48 => String::from("1/48 倍频程"),
            Self::CustomFraction {
                numerator,
                denominator,
            } => format!("{numerator}/{denominator} 倍频程"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmoothingKernel {
    PowerAverage,
    DbArithmeticAverage,
    GaussianLogFrequency,
    PeakHoldEnvelope,
}

impl SmoothingKernel {
    pub fn display_label_zh(&self) -> &'static str {
        match self {
            Self::PowerAverage => "功率平均",
            Self::DbArithmeticAverage => "分贝算术平均",
            Self::GaussianLogFrequency => "对数频率高斯加权",
            Self::PeakHoldEnvelope => "窗口峰值包络",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TiltSlopePreset {
    Flat,
    PinkNoise3Db,
    Mixing4_5Db,
    Warm3_5Db,
    Bright1_5Db,
    Mastering4Db,
    Custom { db_per_octave: f64 },
}

impl TiltSlopePreset {
    pub fn db_per_octave(&self) -> f64 {
        match *self {
            Self::Flat => 0.0,
            Self::PinkNoise3Db => 3.0,
            Self::Mixing4_5Db => 4.5,
            Self::Warm3_5Db => 3.5,
            Self::Bright1_5Db => 1.5,
            Self::Mastering4Db => 4.0,
            Self::Custom { db_per_octave } => db_per_octave,
        }
    }

    pub fn validate(&self) -> Result<(), SpectrumTiltError> {
        let slope = self.db_per_octave();
        if !slope.is_finite() || !(-12.0..=12.0).contains(&slope) {
            return Err(SpectrumTiltError::InvalidTiltSlope {
                db_per_octave_bits: slope.to_bits(),
            });
        }
        Ok(())
    }

    pub fn display_label_zh(&self) -> String {
        match *self {
            Self::Flat => String::from("平坦（0.0 dB/oct）"),
            Self::PinkNoise3Db => String::from("粉红噪声基准（+3.0 dB/oct）"),
            Self::Mixing4_5Db => String::from("混音平衡（+4.5 dB/oct）"),
            Self::Warm3_5Db => String::from("温暖参考（+3.5 dB/oct）"),
            Self::Bright1_5Db => String::from("明亮参考（+1.5 dB/oct）"),
            Self::Mastering4Db => String::from("母带倾斜（+4.0 dB/oct）"),
            Self::Custom { db_per_octave } => format!("自定义（{db_per_octave:+.2} dB/oct）"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayScaleRange {
    pub min_db: f64,
    pub max_db: f64,
    pub min_hz: f64,
    pub max_hz: f64,
    pub reference_hz: f64,
}

impl DisplayScaleRange {
    pub fn standard_studio() -> Self {
        Self {
            min_db: -96.0,
            max_db: 6.0,
            min_hz: 20.0,
            max_hz: 20_000.0,
            reference_hz: 1_000.0,
        }
    }

    pub fn mastering_zoom() -> Self {
        Self {
            min_db: -72.0,
            max_db: 3.0,
            min_hz: 20.0,
            max_hz: 22_000.0,
            reference_hz: 1_000.0,
        }
    }

    pub fn validate(&self) -> Result<(), SpectrumTiltError> {
        if !self.min_db.is_finite() || !self.max_db.is_finite() {
            return Err(SpectrumTiltError::InvalidScaleRange {
                reason: String::from("分贝上下界必须为有限浮点数"),
            });
        }
        if self.min_db >= self.max_db {
            return Err(SpectrumTiltError::InvalidScaleRange {
                reason: format!("最小分贝 {} 必须小于最大分贝 {}", self.min_db, self.max_db),
            });
        }
        if (self.max_db - self.min_db) < 6.0 {
            return Err(SpectrumTiltError::InvalidScaleRange {
                reason: String::from("分贝显示跨度不得小于 6.0 dB"),
            });
        }
        if !self.min_hz.is_finite() || !self.max_hz.is_finite() || !self.reference_hz.is_finite() {
            return Err(SpectrumTiltError::InvalidScaleRange {
                reason: String::from("频率边界与参考锚点必须为有限浮点数"),
            });
        }
        if self.min_hz < 1.0 || self.min_hz >= self.max_hz {
            return Err(SpectrumTiltError::InvalidScaleRange {
                reason: format!(
                    "频率范围非法：{} Hz 至 {} Hz（下界至少为 1.0 Hz 且小于上界）",
                    self.min_hz, self.max_hz
                ),
            });
        }
        if self.reference_hz < self.min_hz || self.reference_hz > self.max_hz {
            return Err(SpectrumTiltError::InvalidScaleRange {
                reason: format!(
                    "倾斜参考频率 {} Hz 必须位于 {} 至 {} Hz 之间",
                    self.reference_hz, self.min_hz, self.max_hz
                ),
            });
        }
        Ok(())
    }

    pub fn db_span(&self) -> f64 {
        self.max_db - self.min_db
    }

    pub fn log_freq_position(&self, freq_hz: f64) -> Result<f64, SpectrumTiltError> {
        self.validate()?;
        if !freq_hz.is_finite() || freq_hz < self.min_hz || freq_hz > self.max_hz {
            return Err(SpectrumTiltError::InvalidFrequency {
                freq_hz_bits: freq_hz.to_bits(),
                min_hz_bits: self.min_hz.to_bits(),
                max_hz_bits: self.max_hz.to_bits(),
            });
        }
        let log_min = self.min_hz.log2();
        let log_max = self.max_hz.log2();
        let pos = (freq_hz.log2() - log_min) / (log_max - log_min);
        Ok(pos.clamp(0.0, 1.0))
    }

    pub fn freq_from_log_position(&self, norm: f64) -> Result<f64, SpectrumTiltError> {
        self.validate()?;
        if !norm.is_finite() || !(0.0..=1.0).contains(&norm) {
            return Err(SpectrumTiltError::InvalidNormalizedPosition {
                value_bits: norm.to_bits(),
            });
        }
        let log_min = self.min_hz.log2();
        let log_max = self.max_hz.log2();
        Ok(2.0_f64.powf(log_min + norm * (log_max - log_min)))
    }

    pub fn db_to_normalized_y(&self, db: f64) -> f64 {
        if !db.is_finite() || self.max_db <= self.min_db {
            return 0.0;
        }
        ((db - self.min_db) / (self.max_db - self.min_db)).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpectrumAnalyzerPreset {
    MixingStandard,
    MasteringPrecision,
    SoundDesignDetail,
    LiveFastOverview,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumTiltConfig {
    pub sample_rate_hz: f64,
    pub fft_size: usize,
    pub smoothing_mode: OctaveSmoothingMode,
    pub smoothing_kernel: SmoothingKernel,
    pub tilt_slope: TiltSlopePreset,
    pub scale_range: DisplayScaleRange,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub floor_clamp_db: f64,
    pub max_render_points: usize,
}

impl SpectrumTiltConfig {
    pub fn from_preset(preset: SpectrumAnalyzerPreset) -> Self {
        match preset {
            SpectrumAnalyzerPreset::MixingStandard => Self {
                sample_rate_hz: 48_000.0,
                fft_size: 4096,
                smoothing_mode: OctaveSmoothingMode::Octave1Over6,
                smoothing_kernel: SmoothingKernel::PowerAverage,
                tilt_slope: TiltSlopePreset::Mixing4_5Db,
                scale_range: DisplayScaleRange::standard_studio(),
                attack_ms: 12.0,
                release_ms: 180.0,
                floor_clamp_db: -120.0,
                max_render_points: 512,
            },
            SpectrumAnalyzerPreset::MasteringPrecision => Self {
                sample_rate_hz: 96_000.0,
                fft_size: 8192,
                smoothing_mode: OctaveSmoothingMode::Octave1Over24,
                smoothing_kernel: SmoothingKernel::GaussianLogFrequency,
                tilt_slope: TiltSlopePreset::Mastering4Db,
                scale_range: DisplayScaleRange::mastering_zoom(),
                attack_ms: 25.0,
                release_ms: 350.0,
                floor_clamp_db: -144.0,
                max_render_points: 1024,
            },
            SpectrumAnalyzerPreset::SoundDesignDetail => Self {
                sample_rate_hz: 48_000.0,
                fft_size: 8192,
                smoothing_mode: OctaveSmoothingMode::Off,
                smoothing_kernel: SmoothingKernel::PeakHoldEnvelope,
                tilt_slope: TiltSlopePreset::Flat,
                scale_range: DisplayScaleRange::standard_studio(),
                attack_ms: 4.0,
                release_ms: 120.0,
                floor_clamp_db: -132.0,
                max_render_points: 1024,
            },
            SpectrumAnalyzerPreset::LiveFastOverview => Self {
                sample_rate_hz: 44_100.0,
                fft_size: 2048,
                smoothing_mode: OctaveSmoothingMode::Octave1Over3,
                smoothing_kernel: SmoothingKernel::PowerAverage,
                tilt_slope: TiltSlopePreset::PinkNoise3Db,
                scale_range: DisplayScaleRange::standard_studio(),
                attack_ms: 8.0,
                release_ms: 90.0,
                floor_clamp_db: -100.0,
                max_render_points: 256,
            },
        }
    }

    pub fn validate(&self) -> Result<(), SpectrumTiltError> {
        if !self.sample_rate_hz.is_finite() || !(8_000.0..=768_000.0).contains(&self.sample_rate_hz)
        {
            return Err(SpectrumTiltError::InvalidSampleRate {
                value_bits: self.sample_rate_hz.to_bits(),
            });
        }
        if !self.fft_size.is_power_of_two() || !(64..=65_536).contains(&self.fft_size) {
            return Err(SpectrumTiltError::InvalidFftSize {
                fft_size: self.fft_size,
            });
        }
        self.smoothing_mode.validate()?;
        self.tilt_slope.validate()?;
        self.scale_range.validate()?;
        let nyquist = self.nyquist_hz();
        if self.scale_range.max_hz > nyquist {
            return Err(SpectrumTiltError::InvalidScaleRange {
                reason: format!(
                    "最大显示频率 {} Hz 超过奈奎斯特频率 {nyquist} Hz",
                    self.scale_range.max_hz
                ),
            });
        }
        if !self.attack_ms.is_finite() || !(0.0..=10_000.0).contains(&self.attack_ms) {
            return Err(SpectrumTiltError::InvalidBallistics {
                field: String::from("起音时间"),
                value_bits: self.attack_ms.to_bits(),
            });
        }
        if !self.release_ms.is_finite() || !(0.0..=10_000.0).contains(&self.release_ms) {
            return Err(SpectrumTiltError::InvalidBallistics {
                field: String::from("释放时间"),
                value_bits: self.release_ms.to_bits(),
            });
        }
        if !self.floor_clamp_db.is_finite() || !(-240.0..=0.0).contains(&self.floor_clamp_db) {
            return Err(SpectrumTiltError::InvalidFloorClamp {
                value_bits: self.floor_clamp_db.to_bits(),
            });
        }
        if !(16..=8192).contains(&self.max_render_points) {
            return Err(SpectrumTiltError::InvalidRenderPointCount {
                count: self.max_render_points,
            });
        }
        Ok(())
    }

    pub fn nyquist_hz(&self) -> f64 {
        self.sample_rate_hz * 0.5
    }

    pub fn bin_count(&self) -> usize {
        self.fft_size / 2 + 1
    }

    pub fn bin_bandwidth_hz(&self) -> f64 {
        self.sample_rate_hz / (self.fft_size as f64)
    }

    pub fn bin_frequency_hz(&self, bin_index: usize) -> f64 {
        (bin_index as f64) * self.bin_bandwidth_hz()
    }

    pub fn tilt_offset_db(&self, freq_hz: f64) -> Result<f64, SpectrumTiltError> {
        self.tilt_slope.validate()?;
        self.scale_range.validate()?;
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(SpectrumTiltError::InvalidFrequency {
                freq_hz_bits: freq_hz.to_bits(),
                min_hz_bits: self.scale_range.min_hz.to_bits(),
                max_hz_bits: self.scale_range.max_hz.to_bits(),
            });
        }
        let octaves_from_ref = (freq_hz / self.scale_range.reference_hz).log2();
        Ok(octaves_from_ref * self.tilt_slope.db_per_octave())
    }

    pub fn effective_db_with_tilt(
        &self,
        freq_hz: f64,
        raw_db: f64,
    ) -> Result<f64, SpectrumTiltError> {
        let clamped = raw_db.max(self.floor_clamp_db);
        let offset = self.tilt_offset_db(freq_hz)?;
        Ok(clamped + offset)
    }

    pub fn build_plan(&self) -> Result<SpectrumAnalysisPlan, SpectrumTiltError> {
        self.validate()?;
        let nyquist = self.nyquist_hz();
        let bin_bw = self.bin_bandwidth_hz();
        let max_bin = self.bin_count() - 1;
        let mut target_frequencies = Vec::with_capacity(self.max_render_points);
        let mut windows = BTreeMap::new();
        let mut applied_tilt_offsets_db = Vec::with_capacity(self.max_render_points);
        let denom = (self.max_render_points - 1) as f64;
        for idx in 0..self.max_render_points {
            let norm_x = (idx as f64) / denom;
            let freq_hz = self.scale_range.freq_from_log_position(norm_x)?;
            let offset_db = self.tilt_offset_db(freq_hz)?;
            let (low_hz, high_hz, start_bin, end_bin) =
                match self.smoothing_mode.half_bandwidth_ratio() {
                    Some(ratio) => {
                        let lo = (freq_hz / ratio).max(self.scale_range.min_hz);
                        let hi = (freq_hz * ratio).min(nyquist);
                        let mut s_bin = (lo / bin_bw).floor() as usize;
                        let mut e_bin = (hi / bin_bw).ceil() as usize;
                        if s_bin < 1 {
                            s_bin = 1;
                        }
                        if s_bin > max_bin {
                            s_bin = max_bin;
                        }
                        if e_bin > max_bin {
                            e_bin = max_bin;
                        }
                        if e_bin < s_bin {
                            e_bin = s_bin;
                        }
                        (lo, hi, s_bin, e_bin)
                    }
                    None => {
                        let nearest = ((freq_hz / bin_bw).round() as usize).clamp(1, max_bin);
                        let exact_hz = (nearest as f64) * bin_bw;
                        (exact_hz, exact_hz, nearest, nearest)
                    }
                };
            target_frequencies.push(freq_hz);
            applied_tilt_offsets_db.push(offset_db);
            windows.insert(
                idx,
                FrequencyWindow {
                    center_hz: freq_hz,
                    low_hz,
                    high_hz,
                    start_bin,
                    end_bin,
                },
            );
        }
        Ok(SpectrumAnalysisPlan {
            config: self.clone(),
            target_frequencies,
            windows,
            applied_tilt_offsets_db,
            nyquist_hz: nyquist,
        })
    }

    pub fn config_fingerprint_fnv1a(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        let mut feed = |bytes: &[u8]| {
            for &b in bytes {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
        };
        feed(&self.sample_rate_hz.to_bits().to_le_bytes());
        feed(&(self.fft_size as u64).to_le_bytes());
        match self.smoothing_mode {
            OctaveSmoothingMode::Off => feed(&[0]),
            OctaveSmoothingMode::Octave1 => feed(&[1]),
            OctaveSmoothingMode::Octave1Over2 => feed(&[2]),
            OctaveSmoothingMode::Octave1Over3 => feed(&[3]),
            OctaveSmoothingMode::Octave1Over6 => feed(&[4]),
            OctaveSmoothingMode::Octave1Over12 => feed(&[5]),
            OctaveSmoothingMode::Octave1Over24 => feed(&[6]),
            OctaveSmoothingMode::Octave1Over48 => feed(&[7]),
            OctaveSmoothingMode::CustomFraction {
                numerator,
                denominator,
            } => {
                feed(&[8]);
                feed(&numerator.to_le_bytes());
                feed(&denominator.to_le_bytes());
            }
        }
        match self.smoothing_kernel {
            SmoothingKernel::PowerAverage => feed(&[0]),
            SmoothingKernel::DbArithmeticAverage => feed(&[1]),
            SmoothingKernel::GaussianLogFrequency => feed(&[2]),
            SmoothingKernel::PeakHoldEnvelope => feed(&[3]),
        }
        feed(&self.tilt_slope.db_per_octave().to_bits().to_le_bytes());
        feed(&self.scale_range.min_db.to_bits().to_le_bytes());
        feed(&self.scale_range.max_db.to_bits().to_le_bytes());
        feed(&self.scale_range.min_hz.to_bits().to_le_bytes());
        feed(&self.scale_range.max_hz.to_bits().to_le_bytes());
        feed(&self.scale_range.reference_hz.to_bits().to_le_bytes());
        feed(&self.attack_ms.to_bits().to_le_bytes());
        feed(&self.release_ms.to_bits().to_le_bytes());
        feed(&self.floor_clamp_db.to_bits().to_le_bytes());
        feed(&(self.max_render_points as u64).to_le_bytes());
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyWindow {
    pub center_hz: f64,
    pub low_hz: f64,
    pub high_hz: f64,
    pub start_bin: usize,
    pub end_bin: usize,
}

impl FrequencyWindow {
    pub fn bin_span(&self) -> usize {
        self.end_bin.saturating_sub(self.start_bin) + 1
    }

    pub fn width_octaves(&self) -> f64 {
        if self.low_hz <= 0.0 || self.high_hz <= self.low_hz {
            return 0.0;
        }
        (self.high_hz / self.low_hz).log2()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalyzerPoint {
    pub freq_hz: f64,
    pub raw_db: f64,
    pub smoothed_db: f64,
    pub tilted_db: f64,
    pub norm_x: f64,
    pub norm_y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumBandSummary {
    pub band_name: String,
    pub low_hz: f64,
    pub high_hz: f64,
    pub peak_db: f64,
    pub average_db: f64,
    pub tilted_peak_db: f64,
    pub point_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumAnalysisPlan {
    pub config: SpectrumTiltConfig,
    pub target_frequencies: Vec<f64>,
    pub windows: BTreeMap<usize, FrequencyWindow>,
    pub applied_tilt_offsets_db: Vec<f64>,
    pub nyquist_hz: f64,
}

impl SpectrumAnalysisPlan {
    pub fn evaluate_magnitudes_db(
        &self,
        raw_bin_db: &[f64],
    ) -> Result<Vec<AnalyzerPoint>, SpectrumTiltError> {
        let expected = self.config.bin_count();
        if raw_bin_db.len() != expected {
            return Err(SpectrumTiltError::BinLengthMismatch {
                expected_len: expected,
                actual_len: raw_bin_db.len(),
            });
        }
        for (idx, &val) in raw_bin_db.iter().enumerate() {
            if !val.is_finite() {
                return Err(SpectrumTiltError::NonFiniteMagnitude { index: idx });
            }
        }
        let bin_bw = self.config.bin_bandwidth_hz();
        let floor = self.config.floor_clamp_db;
        let max_bin = expected - 1;
        let mut points = Vec::with_capacity(self.target_frequencies.len());
        for (idx, &freq_hz) in self.target_frequencies.iter().enumerate() {
            let window = match self.windows.get(&idx) {
                Some(w) => *w,
                None => continue,
            };
            let nearest_bin = ((freq_hz / bin_bw).round() as usize).clamp(1, max_bin);
            let raw_db = raw_bin_db[nearest_bin].max(floor);
            let smoothed_db = self.compute_window_db(raw_bin_db, window, bin_bw, floor);
            let tilt_offset = self.applied_tilt_offsets_db[idx];
            let tilted_db = smoothed_db + tilt_offset;
            let norm_x = self.config.scale_range.log_freq_position(freq_hz)?;
            let norm_y = self.config.scale_range.db_to_normalized_y(tilted_db);
            points.push(AnalyzerPoint {
                freq_hz,
                raw_db,
                smoothed_db,
                tilted_db,
                norm_x,
                norm_y,
            });
        }
        Ok(points)
    }

    fn compute_window_db(
        &self,
        raw_bin_db: &[f64],
        window: FrequencyWindow,
        bin_bw: f64,
        floor: f64,
    ) -> f64 {
        let slice = &raw_bin_db[window.start_bin..=window.end_bin];
        match self.config.smoothing_kernel {
            SmoothingKernel::PowerAverage => {
                let mut sum_power = 0.0_f64;
                for &db in slice {
                    let clamped = db.max(floor);
                    sum_power += 10.0_f64.powf(clamped * 0.1);
                }
                let mean_power = sum_power / (slice.len() as f64);
                (10.0_f64 * mean_power.max(1e-24).log10()).max(floor)
            }
            SmoothingKernel::DbArithmeticAverage => {
                let mut sum_db = 0.0_f64;
                for &db in slice {
                    sum_db += db.max(floor);
                }
                sum_db / (slice.len() as f64)
            }
            SmoothingKernel::GaussianLogFrequency => {
                let half_oct = (window.width_octaves() * 0.5).max(1e-6);
                let sigma = (half_oct * 0.5).max(1e-6);
                let center_log = window.center_hz.max(1.0).log2();
                let mut weighted_power = 0.0_f64;
                let mut weight_sum = 0.0_f64;
                for (offset, &db) in slice.iter().enumerate() {
                    let bin_idx = window.start_bin + offset;
                    let bin_hz = ((bin_idx as f64) * bin_bw).max(1.0);
                    let dist = (bin_hz.log2() - center_log) / sigma;
                    let weight = (-0.5 * dist * dist).exp();
                    let clamped = db.max(floor);
                    weighted_power += weight * 10.0_f64.powf(clamped * 0.1);
                    weight_sum += weight;
                }
                if weight_sum <= 0.0 {
                    return floor;
                }
                let mean_power = weighted_power / weight_sum;
                (10.0_f64 * mean_power.max(1e-24).log10()).max(floor)
            }
            SmoothingKernel::PeakHoldEnvelope => {
                let mut peak = floor;
                for &db in slice {
                    let clamped = db.max(floor);
                    if clamped > peak {
                        peak = clamped;
                    }
                }
                peak
            }
        }
    }

    pub fn summarize_bands(
        &self,
        points: &[AnalyzerPoint],
    ) -> Result<BTreeMap<String, SpectrumBandSummary>, SpectrumTiltError> {
        if points.is_empty() {
            return Err(SpectrumTiltError::EmptyFrequencyBand);
        }
        let definitions = [
            ("超低频", 20.0, 60.0),
            ("低频", 60.0, 250.0),
            ("中低频", 250.0, 500.0),
            ("中频", 500.0, 2_000.0),
            ("中高频", 2_000.0, 6_000.0),
            ("高频", 6_000.0, 20_000.0),
        ];
        let mut summaries = BTreeMap::new();
        for (name, lo, hi) in definitions {
            let mut peak_db = f64::NEG_INFINITY;
            let mut tilted_peak_db = f64::NEG_INFINITY;
            let mut power_sum = 0.0_f64;
            let mut count = 0_usize;
            for pt in points {
                if pt.freq_hz >= lo && pt.freq_hz <= hi {
                    if pt.smoothed_db > peak_db {
                        peak_db = pt.smoothed_db;
                    }
                    if pt.tilted_db > tilted_peak_db {
                        tilted_peak_db = pt.tilted_db;
                    }
                    power_sum += 10.0_f64.powf(pt.smoothed_db * 0.1);
                    count += 1;
                }
            }
            if count > 0 {
                let average_db = (10.0_f64 * (power_sum / (count as f64)).max(1e-24).log10())
                    .max(self.config.floor_clamp_db);
                summaries.insert(
                    String::from(name),
                    SpectrumBandSummary {
                        band_name: String::from(name),
                        low_hz: lo,
                        high_hz: hi,
                        peak_db,
                        average_db,
                        tilted_peak_db,
                        point_count: count,
                    },
                );
            }
        }
        Ok(summaries)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BallisticsState {
    values_db: BTreeMap<usize, f64>,
    point_count: usize,
    floor_db: f64,
}

impl BallisticsState {
    pub fn new(point_count: usize, floor_db: f64) -> Result<Self, SpectrumTiltError> {
        if !(16..=8192).contains(&point_count) {
            return Err(SpectrumTiltError::InvalidRenderPointCount { count: point_count });
        }
        if !floor_db.is_finite() || !(-240.0..=0.0).contains(&floor_db) {
            return Err(SpectrumTiltError::InvalidFloorClamp {
                value_bits: floor_db.to_bits(),
            });
        }
        let mut values_db = BTreeMap::new();
        for idx in 0..point_count {
            values_db.insert(idx, floor_db);
        }
        Ok(Self {
            values_db,
            point_count,
            floor_db,
        })
    }

    pub fn reset(&mut self) {
        for value in self.values_db.values_mut() {
            *value = self.floor_db;
        }
    }

    pub fn current_values(&self) -> Vec<f64> {
        self.values_db.values().copied().collect()
    }

    pub fn step_frame(
        &mut self,
        targets_db: &[f64],
        dt_ms: f64,
        attack_ms: f64,
        release_ms: f64,
    ) -> Result<Vec<f64>, SpectrumTiltError> {
        if targets_db.len() != self.point_count {
            return Err(SpectrumTiltError::PointLengthMismatch {
                expected_len: self.point_count,
                actual_len: targets_db.len(),
            });
        }
        if !dt_ms.is_finite() || dt_ms <= 0.0 {
            return Err(SpectrumTiltError::InvalidTimeStep {
                dt_ms_bits: dt_ms.to_bits(),
            });
        }
        if !attack_ms.is_finite() || !(0.0..=10_000.0).contains(&attack_ms) {
            return Err(SpectrumTiltError::InvalidBallistics {
                field: String::from("起音时间"),
                value_bits: attack_ms.to_bits(),
            });
        }
        if !release_ms.is_finite() || !(0.0..=10_000.0).contains(&release_ms) {
            return Err(SpectrumTiltError::InvalidBallistics {
                field: String::from("释放时间"),
                value_bits: release_ms.to_bits(),
            });
        }
        let mut output = Vec::with_capacity(self.point_count);
        for (idx, &target) in targets_db.iter().enumerate() {
            if !target.is_finite() {
                return Err(SpectrumTiltError::NonFiniteMagnitude { index: idx });
            }
            let clamped = target.max(self.floor_db);
            let prev = match self.values_db.get(&idx) {
                Some(&v) => v,
                None => self.floor_db,
            };
            let tau_ms = if clamped > prev {
                attack_ms
            } else {
                release_ms
            };
            let next = if tau_ms <= 0.0 {
                clamped
            } else {
                let coeff = (-dt_ms / tau_ms).exp();
                clamped + coeff * (prev - clamped)
            };
            self.values_db.insert(idx, next);
            output.push(next);
        }
        Ok(output)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpectrumPresetDiff {
    pub changed_fields: BTreeMap<String, (String, String)>,
    pub impact_tags: BTreeSet<String>,
}

impl SpectrumPresetDiff {
    pub fn is_empty(&self) -> bool {
        self.changed_fields.is_empty()
    }
}

pub fn diff_configs(
    before: &SpectrumTiltConfig,
    after: &SpectrumTiltConfig,
) -> Result<SpectrumPresetDiff, SpectrumTiltError> {
    before.validate()?;
    after.validate()?;
    let mut changed_fields = BTreeMap::new();
    let mut impact_tags = BTreeSet::new();

    if (before.sample_rate_hz - after.sample_rate_hz).abs() > f64::EPSILON {
        changed_fields.insert(
            String::from("sample_rate_hz"),
            (
                format!("{}", before.sample_rate_hz),
                format!("{}", after.sample_rate_hz),
            ),
        );
        impact_tags.insert(String::from("需要重建频率网格"));
    }
    if before.fft_size != after.fft_size {
        changed_fields.insert(
            String::from("fft_size"),
            (
                format!("{}", before.fft_size),
                format!("{}", after.fft_size),
            ),
        );
        impact_tags.insert(String::from("需要重建频率网格"));
    }
    if before.smoothing_mode != after.smoothing_mode {
        changed_fields.insert(
            String::from("smoothing_mode"),
            (
                before.smoothing_mode.display_label_zh(),
                after.smoothing_mode.display_label_zh(),
            ),
        );
        impact_tags.insert(String::from("需要重建平滑窗口"));
    }
    if before.smoothing_kernel != after.smoothing_kernel {
        changed_fields.insert(
            String::from("smoothing_kernel"),
            (
                String::from(before.smoothing_kernel.display_label_zh()),
                String::from(after.smoothing_kernel.display_label_zh()),
            ),
        );
        impact_tags.insert(String::from("仅需重算曲线"));
    }
    if (before.tilt_slope.db_per_octave() - after.tilt_slope.db_per_octave()).abs() > f64::EPSILON {
        changed_fields.insert(
            String::from("tilt_slope"),
            (
                before.tilt_slope.display_label_zh(),
                after.tilt_slope.display_label_zh(),
            ),
        );
        impact_tags.insert(String::from("仅需重算倾斜偏移"));
    }
    if before.scale_range != after.scale_range {
        changed_fields.insert(
            String::from("scale_range"),
            (
                format!(
                    "{}..={} dB, {}..={} Hz @ {} Hz",
                    before.scale_range.min_db,
                    before.scale_range.max_db,
                    before.scale_range.min_hz,
                    before.scale_range.max_hz,
                    before.scale_range.reference_hz
                ),
                format!(
                    "{}..={} dB, {}..={} Hz @ {} Hz",
                    after.scale_range.min_db,
                    after.scale_range.max_db,
                    after.scale_range.min_hz,
                    after.scale_range.max_hz,
                    after.scale_range.reference_hz
                ),
            ),
        );
        impact_tags.insert(String::from("需要刷新坐标刻度"));
    }
    if (before.attack_ms - after.attack_ms).abs() > f64::EPSILON {
        changed_fields.insert(
            String::from("attack_ms"),
            (
                format!("{}", before.attack_ms),
                format!("{}", after.attack_ms),
            ),
        );
        impact_tags.insert(String::from("需要更新弹道参数"));
    }
    if (before.release_ms - after.release_ms).abs() > f64::EPSILON {
        changed_fields.insert(
            String::from("release_ms"),
            (
                format!("{}", before.release_ms),
                format!("{}", after.release_ms),
            ),
        );
        impact_tags.insert(String::from("需要更新弹道参数"));
    }
    if (before.floor_clamp_db - after.floor_clamp_db).abs() > f64::EPSILON {
        changed_fields.insert(
            String::from("floor_clamp_db"),
            (
                format!("{}", before.floor_clamp_db),
                format!("{}", after.floor_clamp_db),
            ),
        );
        impact_tags.insert(String::from("仅需重算曲线"));
    }
    if before.max_render_points != after.max_render_points {
        changed_fields.insert(
            String::from("max_render_points"),
            (
                format!("{}", before.max_render_points),
                format!("{}", after.max_render_points),
            ),
        );
        impact_tags.insert(String::from("需要重建弹道状态"));
    }

    Ok(SpectrumPresetDiff {
        changed_fields,
        impact_tags,
    })
}

#[cfg(test)]
mod tests;
