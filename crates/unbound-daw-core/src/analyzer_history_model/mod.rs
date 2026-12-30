use std::collections::VecDeque;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ANALYZER_HISTORY_SCHEMA_VERSION: u32 = 1;
pub const MAX_RING_CAPACITY: usize = 65_536;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
pub const MIN_SUPPORTED_FREQ_HZ: f64 = 1.0;
pub const MIN_BAND_DB: f32 = -160.0;
pub const MAX_BAND_DB: f32 = 36.0;
pub const MIN_LUFS: f64 = -144.0;
pub const MAX_LUFS: f64 = 24.0;
pub const MIN_TRUE_PEAK_DBTP: f64 = -144.0;
pub const MAX_TRUE_PEAK_DBTP: f64 = 24.0;
pub const MAX_LOUDNESS_RANGE_LU: f64 = 144.0;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AnalyzerHistoryError {
    #[error("不支持的频段数量：{count}，仅支持 32、64 或 128 段")]
    UnsupportedBandCount { count: usize },
    #[error("环形缓冲区容量非法：{capacity}，必须在 1..={max} 范围内")]
    InvalidCapacity { capacity: usize, max: usize },
    #[error("采样率非法：{sample_rate_hz} Hz，必须在 {min}..={max} Hz 范围内")]
    InvalidSampleRate {
        sample_rate_hz: u32,
        min: u32,
        max: u32,
    },
    #[error("频率范围非法：min_hz={min_hz}、max_hz={max_hz}，奈奎斯特上限={nyquist_hz} Hz")]
    InvalidFrequencyRange {
        min_hz: String,
        max_hz: String,
        nyquist_hz: String,
    },
    #[error("FFT 尺寸非法：{fft_size}，必须为大于等于 2 的 2 的幂")]
    InvalidFftSize { fft_size: usize },
    #[error("频谱幅值长度不匹配：期望 {expected}，实际 {actual}")]
    SpectrumLengthMismatch { expected: usize, actual: usize },
    #[error("频段能量数组长度不匹配：期望 {expected}，实际 {actual}")]
    BandLengthMismatch { expected: usize, actual: usize },
    #[error("字段 {field} 包含非有限浮点值")]
    NonFiniteValue { field: &'static str },
    #[error("字段 {field} 数值越界：{value}，允许范围 {min}..={max}")]
    ValueOutOfRange {
        field: &'static str,
        value: String,
        min: String,
        max: String,
    },
    #[error("帧采样率不匹配：环形缓冲区为 {expected} Hz，输入帧为 {actual} Hz")]
    SampleRateMismatch { expected: u32, actual: u32 },
    #[error("帧频段数量不匹配：环形缓冲区为 {expected} 段，输入帧为 {actual} 段")]
    BandCountMismatch { expected: usize, actual: usize },
    #[error("帧时间戳必须单调不减：上一帧={previous}，当前帧={current}")]
    NonMonotonicTimestamp { previous: u64, current: u64 },
    #[error("帧序号必须严格递增：上一帧={previous}，当前帧={current}")]
    NonIncreasingSequence { previous: u64, current: u64 },
    #[error("历史缓冲区为空，无法执行查询或对齐")]
    EmptyHistory,
    #[error(
        "目标时间戳 {target_sample} 超出允许偏差 {max_skew_samples}（最近帧偏差={actual_skew_samples}）"
    )]
    AlignmentSkewExceeded {
        target_sample: u64,
        max_skew_samples: u64,
        actual_skew_samples: u64,
    },
    #[error("时间范围非法：start_sample={start_sample} 大于 end_sample={end_sample}")]
    InvalidSampleRange { start_sample: u64, end_sample: u64 },
    #[error("时间参数非法：{field} 必须为非负有限值")]
    InvalidTimeValue { field: &'static str },
    #[error("快照架构版本不兼容：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error(
        "快照计数不一致：frames={frame_count}、capacity={capacity}、total_pushed={total_pushed}、dropped_frames={dropped_frames}"
    )]
    InconsistentSnapshotCounters {
        frame_count: usize,
        capacity: usize,
        total_pushed: u64,
        dropped_frames: u64,
    },
    #[error("快照 FNV-1a 64 摘要校验失败：期望 {expected}，实际 {actual}")]
    FnvDigestMismatch { expected: String, actual: String },
    #[error("快照 SHA-256 摘要校验失败：期望 {expected}，实际 {actual}")]
    Sha256DigestMismatch { expected: String, actual: String },
    #[error("JSON 序列化失败：{detail}")]
    JsonSerializeFailed { detail: String },
    #[error("JSON 反序列化失败：{detail}")]
    JsonDeserializeFailed { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpectrumBandCount {
    Bands32 = 32,
    Bands64 = 64,
    Bands128 = 128,
}

impl SpectrumBandCount {
    pub const ALL: [Self; 3] = [Self::Bands32, Self::Bands64, Self::Bands128];

    pub const fn count(self) -> usize {
        self as usize
    }

    pub const fn from_count(count: usize) -> Result<Self, AnalyzerHistoryError> {
        match count {
            32 => Ok(Self::Bands32),
            64 => Ok(Self::Bands64),
            128 => Ok(Self::Bands128),
            _ => Err(AnalyzerHistoryError::UnsupportedBandCount { count }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LogFrequencyBand {
    pub index: usize,
    pub low_hz: f64,
    pub center_hz: f64,
    pub high_hz: f64,
}

pub fn build_log_frequency_bands(
    min_hz: f64,
    max_hz: f64,
    sample_rate_hz: u32,
    band_count: SpectrumBandCount,
) -> Result<Vec<LogFrequencyBand>, AnalyzerHistoryError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_frequency_range(min_hz, max_hz, sample_rate_hz)?;

    let count = band_count.count();
    let ratio = max_hz / min_hz;
    let denom = count as f64;
    let mut bands = Vec::with_capacity(count);
    for idx in 0..count {
        let low_hz = min_hz * ratio.powf((idx as f64) / denom);
        let high_hz = if idx + 1 == count {
            max_hz
        } else {
            min_hz * ratio.powf(((idx + 1) as f64) / denom)
        };
        let center_hz = (low_hz * high_hz).sqrt();
        bands.push(LogFrequencyBand {
            index: idx,
            low_hz: canonicalize_f64(low_hz),
            center_hz: canonicalize_f64(center_hz),
            high_hz: canonicalize_f64(high_hz),
        });
    }
    Ok(bands)
}

pub fn aggregate_linear_spectrum_to_log_bands(
    magnitudes: &[f32],
    fft_size: usize,
    sample_rate_hz: u32,
    min_hz: f64,
    max_hz: f64,
    band_count: SpectrumBandCount,
    floor_db: f32,
) -> Result<Vec<f32>, AnalyzerHistoryError> {
    if fft_size < 2 || !fft_size.is_power_of_two() {
        return Err(AnalyzerHistoryError::InvalidFftSize { fft_size });
    }
    let expected_bins = fft_size / 2 + 1;
    if magnitudes.len() != expected_bins {
        return Err(AnalyzerHistoryError::SpectrumLengthMismatch {
            expected: expected_bins,
            actual: magnitudes.len(),
        });
    }
    validate_band_db("floor_db", floor_db)?;
    for &mag in magnitudes {
        if !mag.is_finite() {
            return Err(AnalyzerHistoryError::NonFiniteValue {
                field: "magnitudes",
            });
        }
        if mag < 0.0 {
            return Err(AnalyzerHistoryError::ValueOutOfRange {
                field: "magnitudes",
                value: format!("{mag}"),
                min: "0.0".to_owned(),
                max: "有限非负值".to_owned(),
            });
        }
    }

    let bands = build_log_frequency_bands(min_hz, max_hz, sample_rate_hz, band_count)?;
    let bin_hz = f64::from(sample_rate_hz) / (fft_size as f64);
    let max_bin = magnitudes.len() - 1;
    let mut output = Vec::with_capacity(bands.len());

    for band in &bands {
        let low_pos = (band.low_hz / bin_hz).clamp(0.0, max_bin as f64);
        let high_pos = (band.high_hz / bin_hz).clamp(low_pos, max_bin as f64);
        let start_bin = low_pos.floor() as usize;
        let end_bin = (high_pos.ceil() as usize).min(max_bin);

        let mean_power = if start_bin >= end_bin {
            let base = start_bin.min(max_bin);
            let next = (base + 1).min(max_bin);
            let frac = (0.5 * (low_pos + high_pos) - (base as f64)).clamp(0.0, 1.0);
            let m0 = f64::from(magnitudes[base]);
            let m1 = f64::from(magnitudes[next]);
            let interp = m0 + (m1 - m0) * frac;
            interp * interp
        } else {
            let mut sum_sq = 0.0_f64;
            let mut weight_sum = 0.0_f64;
            for (idx, &mag) in magnitudes
                .iter()
                .enumerate()
                .skip(start_bin)
                .take(end_bin - start_bin + 1)
            {
                let bin_center = idx as f64;
                let lower = (bin_center - 0.5).max(low_pos);
                let upper = (bin_center + 0.5).min(high_pos);
                let weight = (upper - lower).max(0.0);
                if weight > 0.0 {
                    let m = f64::from(mag);
                    sum_sq += m * m * weight;
                    weight_sum += weight;
                }
            }
            if weight_sum > 0.0 {
                sum_sq / weight_sum
            } else {
                let nearest = (0.5 * (low_pos + high_pos)).round() as usize;
                let m = f64::from(magnitudes[nearest.min(max_bin)]);
                m * m
            }
        };

        let db = if mean_power <= 0.0 {
            floor_db
        } else {
            let raw_db = 10.0 * mean_power.log10();
            (raw_db as f32).clamp(floor_db, MAX_BAND_DB)
        };
        output.push(canonicalize_f32(db));
    }

    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoudnessSnapshot {
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
}

impl LoudnessSnapshot {
    pub fn validate(&self) -> Result<(), AnalyzerHistoryError> {
        validate_lufs("momentary_lufs", self.momentary_lufs)?;
        validate_lufs("short_term_lufs", self.short_term_lufs)?;
        validate_lufs("integrated_lufs", self.integrated_lufs)?;
        validate_f64_range(
            "true_peak_dbtp",
            self.true_peak_dbtp,
            MIN_TRUE_PEAK_DBTP,
            MAX_TRUE_PEAK_DBTP,
        )?;
        validate_f64_range(
            "loudness_range_lu",
            self.loudness_range_lu,
            0.0,
            MAX_LOUDNESS_RANGE_LU,
        )?;
        Ok(())
    }

    pub fn canonicalized(&self) -> Self {
        Self {
            momentary_lufs: canonicalize_f64(self.momentary_lufs),
            short_term_lufs: canonicalize_f64(self.short_term_lufs),
            integrated_lufs: canonicalize_f64(self.integrated_lufs),
            true_peak_dbtp: canonicalize_f64(self.true_peak_dbtp),
            loudness_range_lu: canonicalize_f64(self.loudness_range_lu),
        }
    }

    fn write_canonical_bytes(&self, out: &mut Vec<u8>) {
        write_f64_be(out, self.momentary_lufs);
        write_f64_be(out, self.short_term_lufs);
        write_f64_be(out, self.integrated_lufs);
        write_f64_be(out, self.true_peak_dbtp);
        write_f64_be(out, self.loudness_range_lu);
    }

    fn interpolate(&self, other: &Self, alpha: f64) -> Self {
        let lerp = |a: f64, b: f64| canonicalize_f64(a + (b - a) * alpha);
        Self {
            momentary_lufs: lerp(self.momentary_lufs, other.momentary_lufs),
            short_term_lufs: lerp(self.short_term_lufs, other.short_term_lufs),
            integrated_lufs: lerp(self.integrated_lufs, other.integrated_lufs),
            true_peak_dbtp: lerp(self.true_peak_dbtp, other.true_peak_dbtp),
            loudness_range_lu: lerp(self.loudness_range_lu, other.loudness_range_lu),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalyzerHistoryFrame {
    pub sequence: u64,
    pub timestamp_samples: u64,
    pub sample_rate_hz: u32,
    pub band_count: SpectrumBandCount,
    pub band_db: Vec<f32>,
    pub loudness: LoudnessSnapshot,
}

impl AnalyzerHistoryFrame {
    pub fn validate(&self) -> Result<(), AnalyzerHistoryError> {
        validate_sample_rate(self.sample_rate_hz)?;
        let expected = self.band_count.count();
        if self.band_db.len() != expected {
            return Err(AnalyzerHistoryError::BandLengthMismatch {
                expected,
                actual: self.band_db.len(),
            });
        }
        for &value in &self.band_db {
            validate_band_db("band_db", value)?;
        }
        self.loudness.validate()?;
        Ok(())
    }

    pub fn canonicalized(&self) -> Self {
        Self {
            sequence: self.sequence,
            timestamp_samples: self.timestamp_samples,
            sample_rate_hz: self.sample_rate_hz,
            band_count: self.band_count,
            band_db: self.band_db.iter().map(|&v| canonicalize_f32(v)).collect(),
            loudness: self.loudness.canonicalized(),
        }
    }

    pub fn timestamp_secs(&self) -> f64 {
        (self.timestamp_samples as f64) / f64::from(self.sample_rate_hz)
    }

    pub fn timestamp_ms(&self) -> f64 {
        sample_to_ms(self.timestamp_samples, self.sample_rate_hz)
    }

    pub fn peak_band(&self) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for (idx, &db) in self.band_db.iter().enumerate() {
            match best {
                None => best = Some((idx, db)),
                Some((_, best_db)) if db > best_db => best = Some((idx, db)),
                Some(_) => {}
            }
        }
        best
    }

    pub fn mean_band_power_db(&self) -> Option<f64> {
        if self.band_db.is_empty() {
            return None;
        }
        let mut sum_power = 0.0_f64;
        for &db in &self.band_db {
            sum_power += 10.0_f64.powf(f64::from(db) / 10.0);
        }
        let mean_power = sum_power / (self.band_db.len() as f64);
        if mean_power <= 0.0 {
            Some(f64::from(MIN_BAND_DB))
        } else {
            Some(canonicalize_f64(10.0 * mean_power.log10()))
        }
    }

    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 + self.band_db.len() * 4);
        self.write_canonical_bytes(&mut out);
        out
    }

    pub fn fnv1a_64(&self) -> u64 {
        fnv1a_64(&self.canonical_bytes())
    }

    pub fn fnv1a_64_hex(&self) -> String {
        format_hex_u64(self.fnv1a_64())
    }

    pub fn sha256(&self) -> [u8; 32] {
        sha256(&self.canonical_bytes())
    }

    pub fn sha256_hex(&self) -> String {
        format_hex_bytes(&self.sha256())
    }

    fn write_canonical_bytes(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.sequence.to_be_bytes());
        out.extend_from_slice(&self.timestamp_samples.to_be_bytes());
        out.extend_from_slice(&self.sample_rate_hz.to_be_bytes());
        out.extend_from_slice(&(self.band_count.count() as u32).to_be_bytes());
        out.extend_from_slice(&(self.band_db.len() as u32).to_be_bytes());
        for &db in &self.band_db {
            write_f32_be(out, db);
        }
        self.loudness.write_canonical_bytes(out);
    }

    fn interpolate(&self, other: &Self, target_sample: u64, alpha: f64) -> Self {
        let mut band_db = Vec::with_capacity(self.band_db.len());
        for (&a, &b) in self.band_db.iter().zip(other.band_db.iter()) {
            let val = f64::from(a) + (f64::from(b) - f64::from(a)) * alpha;
            band_db.push(canonicalize_f32(val as f32));
        }
        Self {
            sequence: self.sequence,
            timestamp_samples: target_sample,
            sample_rate_hz: self.sample_rate_hz,
            band_count: self.band_count,
            band_db,
            loudness: self.loudness.interpolate(&other.loudness, alpha),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimestampAlignmentMode {
    Nearest,
    Floor,
    LinearInterpolate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignedAnalyzerFrame {
    pub target_sample: u64,
    pub actual_sample: u64,
    pub skew_samples: u64,
    pub interpolated: bool,
    pub lower_sequence: u64,
    pub upper_sequence: u64,
    pub frame: AnalyzerHistoryFrame,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnalyzerHistoryConfig {
    pub capacity: usize,
    pub sample_rate_hz: u32,
    pub band_count: SpectrumBandCount,
    pub min_hz: f64,
    pub max_hz: f64,
}

impl AnalyzerHistoryConfig {
    pub fn validate(&self) -> Result<(), AnalyzerHistoryError> {
        if self.capacity == 0 || self.capacity > MAX_RING_CAPACITY {
            return Err(AnalyzerHistoryError::InvalidCapacity {
                capacity: self.capacity,
                max: MAX_RING_CAPACITY,
            });
        }
        validate_sample_rate(self.sample_rate_hz)?;
        validate_frequency_range(self.min_hz, self.max_hz, self.sample_rate_hz)?;
        Ok(())
    }

    pub fn canonicalized(&self) -> Self {
        Self {
            capacity: self.capacity,
            sample_rate_hz: self.sample_rate_hz,
            band_count: self.band_count,
            min_hz: canonicalize_f64(self.min_hz),
            max_hz: canonicalize_f64(self.max_hz),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryWindowSummary {
    pub frame_count: usize,
    pub first_sample: u64,
    pub last_sample: u64,
    pub duration_ms: f64,
    pub min_short_term_lufs: f64,
    pub max_short_term_lufs: f64,
    pub mean_short_term_lufs: f64,
    pub latest_integrated_lufs: f64,
    pub max_true_peak_dbtp: f64,
    pub peak_hold_band_db: Vec<f32>,
    pub average_band_db: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalyzerHistorySnapshot {
    pub schema_version: u32,
    pub config: AnalyzerHistoryConfig,
    pub total_pushed: u64,
    pub dropped_frames: u64,
    pub frames: Vec<AnalyzerHistoryFrame>,
    pub fnv1a_64: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalyzerHistoryRing {
    config: AnalyzerHistoryConfig,
    frames: VecDeque<AnalyzerHistoryFrame>,
    total_pushed: u64,
    dropped_frames: u64,
}

impl AnalyzerHistoryRing {
    pub fn new(config: AnalyzerHistoryConfig) -> Result<Self, AnalyzerHistoryError> {
        config.validate()?;
        Ok(Self {
            config: config.canonicalized(),
            frames: VecDeque::with_capacity(config.capacity),
            total_pushed: 0,
            dropped_frames: 0,
        })
    }

    pub fn config(&self) -> AnalyzerHistoryConfig {
        self.config
    }

    pub fn capacity(&self) -> usize {
        self.config.capacity
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.frames.len() == self.config.capacity
    }

    pub fn total_pushed(&self) -> u64 {
        self.total_pushed
    }

    pub fn dropped_frames(&self) -> u64 {
        self.dropped_frames
    }

    pub fn log_frequency_bands(&self) -> Result<Vec<LogFrequencyBand>, AnalyzerHistoryError> {
        build_log_frequency_bands(
            self.config.min_hz,
            self.config.max_hz,
            self.config.sample_rate_hz,
            self.config.band_count,
        )
    }

    pub fn clear(&mut self) {
        self.frames.clear();
        self.total_pushed = 0;
        self.dropped_frames = 0;
    }

    pub fn push_frame(
        &mut self,
        frame: AnalyzerHistoryFrame,
    ) -> Result<Option<AnalyzerHistoryFrame>, AnalyzerHistoryError> {
        frame.validate()?;
        if frame.sample_rate_hz != self.config.sample_rate_hz {
            return Err(AnalyzerHistoryError::SampleRateMismatch {
                expected: self.config.sample_rate_hz,
                actual: frame.sample_rate_hz,
            });
        }
        if frame.band_count != self.config.band_count {
            return Err(AnalyzerHistoryError::BandCountMismatch {
                expected: self.config.band_count.count(),
                actual: frame.band_count.count(),
            });
        }
        if let Some(last) = self.frames.back() {
            if frame.timestamp_samples < last.timestamp_samples {
                return Err(AnalyzerHistoryError::NonMonotonicTimestamp {
                    previous: last.timestamp_samples,
                    current: frame.timestamp_samples,
                });
            }
            if frame.sequence <= last.sequence {
                return Err(AnalyzerHistoryError::NonIncreasingSequence {
                    previous: last.sequence,
                    current: frame.sequence,
                });
            }
        }

        let evicted = if self.frames.len() == self.config.capacity {
            let popped = self.frames.pop_front();
            if popped.is_some() {
                self.dropped_frames = self.dropped_frames.saturating_add(1);
            }
            popped
        } else {
            None
        };

        self.frames.push_back(frame.canonicalized());
        self.total_pushed = self.total_pushed.saturating_add(1);
        Ok(evicted)
    }

    pub fn oldest(&self) -> Option<&AnalyzerHistoryFrame> {
        self.frames.front()
    }

    pub fn latest(&self) -> Option<&AnalyzerHistoryFrame> {
        self.frames.back()
    }

    pub fn get_chronological(&self, index: usize) -> Option<&AnalyzerHistoryFrame> {
        self.frames.get(index)
    }

    pub fn iter_chronological(&self) -> impl Iterator<Item = &AnalyzerHistoryFrame> {
        self.frames.iter()
    }

    pub fn slice_by_sample_range(
        &self,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<Vec<AnalyzerHistoryFrame>, AnalyzerHistoryError> {
        if start_sample > end_sample {
            return Err(AnalyzerHistoryError::InvalidSampleRange {
                start_sample,
                end_sample,
            });
        }
        Ok(self
            .frames
            .iter()
            .filter(|frame| {
                frame.timestamp_samples >= start_sample && frame.timestamp_samples <= end_sample
            })
            .cloned()
            .collect())
    }

    pub fn align_frame_at_sample(
        &self,
        target_sample: u64,
        max_skew_samples: u64,
        mode: TimestampAlignmentMode,
    ) -> Result<AlignedAnalyzerFrame, AnalyzerHistoryError> {
        let first = self
            .frames
            .front()
            .ok_or(AnalyzerHistoryError::EmptyHistory)?;
        let last = self
            .frames
            .back()
            .ok_or(AnalyzerHistoryError::EmptyHistory)?;

        let upper_pos = self
            .frames
            .binary_search_by_key(&target_sample, |frame| frame.timestamp_samples);

        match upper_pos {
            Ok(idx) => {
                let matched = &self.frames[idx];
                Ok(AlignedAnalyzerFrame {
                    target_sample,
                    actual_sample: matched.timestamp_samples,
                    skew_samples: 0,
                    interpolated: false,
                    lower_sequence: matched.sequence,
                    upper_sequence: matched.sequence,
                    frame: matched.clone(),
                })
            }
            Err(0) => {
                let skew = first.timestamp_samples.saturating_sub(target_sample);
                if skew > max_skew_samples {
                    return Err(AnalyzerHistoryError::AlignmentSkewExceeded {
                        target_sample,
                        max_skew_samples,
                        actual_skew_samples: skew,
                    });
                }
                Ok(AlignedAnalyzerFrame {
                    target_sample,
                    actual_sample: first.timestamp_samples,
                    skew_samples: skew,
                    interpolated: false,
                    lower_sequence: first.sequence,
                    upper_sequence: first.sequence,
                    frame: first.clone(),
                })
            }
            Err(idx) if idx >= self.frames.len() => {
                let skew = target_sample.saturating_sub(last.timestamp_samples);
                if skew > max_skew_samples {
                    return Err(AnalyzerHistoryError::AlignmentSkewExceeded {
                        target_sample,
                        max_skew_samples,
                        actual_skew_samples: skew,
                    });
                }
                Ok(AlignedAnalyzerFrame {
                    target_sample,
                    actual_sample: last.timestamp_samples,
                    skew_samples: skew,
                    interpolated: false,
                    lower_sequence: last.sequence,
                    upper_sequence: last.sequence,
                    frame: last.clone(),
                })
            }
            Err(idx) => {
                let lower = &self.frames[idx - 1];
                let upper = &self.frames[idx];
                let skew_lower = target_sample.saturating_sub(lower.timestamp_samples);
                let skew_upper = upper.timestamp_samples.saturating_sub(target_sample);

                match mode {
                    TimestampAlignmentMode::Floor => {
                        if skew_lower > max_skew_samples {
                            return Err(AnalyzerHistoryError::AlignmentSkewExceeded {
                                target_sample,
                                max_skew_samples,
                                actual_skew_samples: skew_lower,
                            });
                        }
                        Ok(AlignedAnalyzerFrame {
                            target_sample,
                            actual_sample: lower.timestamp_samples,
                            skew_samples: skew_lower,
                            interpolated: false,
                            lower_sequence: lower.sequence,
                            upper_sequence: lower.sequence,
                            frame: lower.clone(),
                        })
                    }
                    TimestampAlignmentMode::Nearest => {
                        let (chosen, skew) = if skew_lower <= skew_upper {
                            (lower, skew_lower)
                        } else {
                            (upper, skew_upper)
                        };
                        if skew > max_skew_samples {
                            return Err(AnalyzerHistoryError::AlignmentSkewExceeded {
                                target_sample,
                                max_skew_samples,
                                actual_skew_samples: skew,
                            });
                        }
                        Ok(AlignedAnalyzerFrame {
                            target_sample,
                            actual_sample: chosen.timestamp_samples,
                            skew_samples: skew,
                            interpolated: false,
                            lower_sequence: chosen.sequence,
                            upper_sequence: chosen.sequence,
                            frame: chosen.clone(),
                        })
                    }
                    TimestampAlignmentMode::LinearInterpolate => {
                        let min_skew = skew_lower.min(skew_upper);
                        if min_skew > max_skew_samples {
                            return Err(AnalyzerHistoryError::AlignmentSkewExceeded {
                                target_sample,
                                max_skew_samples,
                                actual_skew_samples: min_skew,
                            });
                        }
                        let span = upper
                            .timestamp_samples
                            .saturating_sub(lower.timestamp_samples);
                        if span == 0 {
                            return Ok(AlignedAnalyzerFrame {
                                target_sample,
                                actual_sample: upper.timestamp_samples,
                                skew_samples: 0,
                                interpolated: false,
                                lower_sequence: lower.sequence,
                                upper_sequence: upper.sequence,
                                frame: upper.clone(),
                            });
                        }
                        let alpha = (skew_lower as f64) / (span as f64);
                        let interpolated = lower.interpolate(upper, target_sample, alpha);
                        Ok(AlignedAnalyzerFrame {
                            target_sample,
                            actual_sample: target_sample,
                            skew_samples: 0,
                            interpolated: true,
                            lower_sequence: lower.sequence,
                            upper_sequence: upper.sequence,
                            frame: interpolated,
                        })
                    }
                }
            }
        }
    }

    pub fn align_frame_at_ms(
        &self,
        target_ms: f64,
        max_skew_ms: f64,
        mode: TimestampAlignmentMode,
    ) -> Result<AlignedAnalyzerFrame, AnalyzerHistoryError> {
        let target_sample = ms_to_sample(target_ms, self.config.sample_rate_hz, "target_ms")?;
        let max_skew_samples =
            ms_to_sample(max_skew_ms, self.config.sample_rate_hz, "max_skew_ms")?;
        self.align_frame_at_sample(target_sample, max_skew_samples, mode)
    }

    pub fn summary(&self) -> Result<HistoryWindowSummary, AnalyzerHistoryError> {
        let first = self
            .frames
            .front()
            .ok_or(AnalyzerHistoryError::EmptyHistory)?;
        let last = self
            .frames
            .back()
            .ok_or(AnalyzerHistoryError::EmptyHistory)?;
        let band_len = self.config.band_count.count();
        let mut min_st = f64::INFINITY;
        let mut max_st = f64::NEG_INFINITY;
        let mut sum_st = 0.0_f64;
        let mut max_tp = f64::NEG_INFINITY;
        let mut peak_hold_band_db = vec![f32::NEG_INFINITY; band_len];
        let mut sum_band_db = vec![0.0_f64; band_len];

        for frame in &self.frames {
            let st = frame.loudness.short_term_lufs;
            if st < min_st {
                min_st = st;
            }
            if st > max_st {
                max_st = st;
            }
            sum_st += st;
            if frame.loudness.true_peak_dbtp > max_tp {
                max_tp = frame.loudness.true_peak_dbtp;
            }
            for (idx, &db) in frame.band_db.iter().enumerate() {
                if db > peak_hold_band_db[idx] {
                    peak_hold_band_db[idx] = db;
                }
                sum_band_db[idx] += f64::from(db);
            }
        }

        let count_f64 = self.frames.len() as f64;
        let average_band_db = sum_band_db
            .into_iter()
            .map(|sum| canonicalize_f32((sum / count_f64) as f32))
            .collect();
        let duration_samples = last
            .timestamp_samples
            .saturating_sub(first.timestamp_samples);

        Ok(HistoryWindowSummary {
            frame_count: self.frames.len(),
            first_sample: first.timestamp_samples,
            last_sample: last.timestamp_samples,
            duration_ms: canonicalize_f64(sample_to_ms(
                duration_samples,
                self.config.sample_rate_hz,
            )),
            min_short_term_lufs: canonicalize_f64(min_st),
            max_short_term_lufs: canonicalize_f64(max_st),
            mean_short_term_lufs: canonicalize_f64(sum_st / count_f64),
            latest_integrated_lufs: canonicalize_f64(last.loudness.integrated_lufs),
            max_true_peak_dbtp: canonicalize_f64(max_tp),
            peak_hold_band_db: peak_hold_band_db
                .into_iter()
                .map(canonicalize_f32)
                .collect(),
            average_band_db,
        })
    }

    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out =
            Vec::with_capacity(96 + self.frames.len() * (48 + self.config.band_count.count() * 4));
        out.extend_from_slice(b"UDAW-AHM");
        out.extend_from_slice(&ANALYZER_HISTORY_SCHEMA_VERSION.to_be_bytes());
        out.extend_from_slice(&(self.config.capacity as u64).to_be_bytes());
        out.extend_from_slice(&self.config.sample_rate_hz.to_be_bytes());
        out.extend_from_slice(&(self.config.band_count.count() as u32).to_be_bytes());
        write_f64_be(&mut out, self.config.min_hz);
        write_f64_be(&mut out, self.config.max_hz);
        out.extend_from_slice(&self.total_pushed.to_be_bytes());
        out.extend_from_slice(&self.dropped_frames.to_be_bytes());
        out.extend_from_slice(&(self.frames.len() as u64).to_be_bytes());
        for frame in &self.frames {
            frame.write_canonical_bytes(&mut out);
        }
        out
    }

    pub fn fnv1a_64(&self) -> u64 {
        fnv1a_64(&self.canonical_bytes())
    }

    pub fn fnv1a_64_hex(&self) -> String {
        format_hex_u64(self.fnv1a_64())
    }

    pub fn sha256(&self) -> [u8; 32] {
        sha256(&self.canonical_bytes())
    }

    pub fn sha256_hex(&self) -> String {
        format_hex_bytes(&self.sha256())
    }

    pub fn to_snapshot(&self) -> AnalyzerHistorySnapshot {
        let bytes = self.canonical_bytes();
        AnalyzerHistorySnapshot {
            schema_version: ANALYZER_HISTORY_SCHEMA_VERSION,
            config: self.config,
            total_pushed: self.total_pushed,
            dropped_frames: self.dropped_frames,
            frames: self.frames.iter().cloned().collect(),
            fnv1a_64: format_hex_u64(fnv1a_64(&bytes)),
            sha256: format_hex_bytes(&sha256(&bytes)),
        }
    }

    pub fn from_snapshot(snapshot: AnalyzerHistorySnapshot) -> Result<Self, AnalyzerHistoryError> {
        if snapshot.schema_version != ANALYZER_HISTORY_SCHEMA_VERSION {
            return Err(AnalyzerHistoryError::UnsupportedSchemaVersion {
                expected: ANALYZER_HISTORY_SCHEMA_VERSION,
                actual: snapshot.schema_version,
            });
        }
        snapshot.config.validate()?;
        let frame_count = snapshot.frames.len();
        if frame_count > snapshot.config.capacity
            || snapshot.dropped_frames.saturating_add(frame_count as u64) != snapshot.total_pushed
        {
            return Err(AnalyzerHistoryError::InconsistentSnapshotCounters {
                frame_count,
                capacity: snapshot.config.capacity,
                total_pushed: snapshot.total_pushed,
                dropped_frames: snapshot.dropped_frames,
            });
        }

        let mut ring = Self::new(snapshot.config)?;
        for frame in snapshot.frames {
            ring.push_frame(frame)?;
        }
        ring.total_pushed = snapshot.total_pushed;
        ring.dropped_frames = snapshot.dropped_frames;

        let actual_fnv = ring.fnv1a_64_hex();
        if !snapshot.fnv1a_64.eq_ignore_ascii_case(&actual_fnv) {
            return Err(AnalyzerHistoryError::FnvDigestMismatch {
                expected: snapshot.fnv1a_64,
                actual: actual_fnv,
            });
        }
        let actual_sha = ring.sha256_hex();
        if !snapshot.sha256.eq_ignore_ascii_case(&actual_sha) {
            return Err(AnalyzerHistoryError::Sha256DigestMismatch {
                expected: snapshot.sha256,
                actual: actual_sha,
            });
        }
        Ok(ring)
    }

    pub fn to_json_string(&self) -> Result<String, AnalyzerHistoryError> {
        serde_json::to_string(&self.to_snapshot()).map_err(|err| {
            AnalyzerHistoryError::JsonSerializeFailed {
                detail: err.to_string(),
            }
        })
    }

    pub fn to_json_pretty(&self) -> Result<String, AnalyzerHistoryError> {
        serde_json::to_string_pretty(&self.to_snapshot()).map_err(|err| {
            AnalyzerHistoryError::JsonSerializeFailed {
                detail: err.to_string(),
            }
        })
    }

    pub fn from_json_str(json: &str) -> Result<Self, AnalyzerHistoryError> {
        let snapshot: AnalyzerHistorySnapshot = serde_json::from_str(json).map_err(|err| {
            AnalyzerHistoryError::JsonDeserializeFailed {
                detail: err.to_string(),
            }
        })?;
        Self::from_snapshot(snapshot)
    }
}

pub fn sample_to_ms(sample: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    ((sample as f64) * 1000.0) / f64::from(sample_rate_hz)
}

pub fn ms_to_sample(
    ms: f64,
    sample_rate_hz: u32,
    field: &'static str,
) -> Result<u64, AnalyzerHistoryError> {
    validate_sample_rate(sample_rate_hz)?;
    if !ms.is_finite() || ms < 0.0 {
        return Err(AnalyzerHistoryError::InvalidTimeValue { field });
    }
    let samples = (ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !samples.is_finite() || samples > (u64::MAX as f64) {
        return Err(AnalyzerHistoryError::InvalidTimeValue { field });
    }
    Ok(samples as u64)
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    format_hex_u64(fnv1a_64(bytes))
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut state = SHA256_INIT;
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((bytes.len() + 9).div_ceil(64) * 64);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for (idx, word) in w.iter_mut().take(16).enumerate() {
            let offset = idx * 4;
            *word = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for idx in 16..64 {
            let s0 =
                w[idx - 15].rotate_right(7) ^ w[idx - 15].rotate_right(18) ^ (w[idx - 15] >> 3);
            let s1 = w[idx - 2].rotate_right(17) ^ w[idx - 2].rotate_right(19) ^ (w[idx - 2] >> 10);
            w[idx] = w[idx - 16]
                .wrapping_add(s0)
                .wrapping_add(w[idx - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for idx in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[idx])
                .wrapping_add(w[idx]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut digest = [0u8; 32];
    for (idx, word) in state.iter().enumerate() {
        let bytes = word.to_be_bytes();
        let start = idx * 4;
        digest[start..start + 4].copy_from_slice(&bytes);
    }
    digest
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format_hex_bytes(&sha256(bytes))
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), AnalyzerHistoryError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(AnalyzerHistoryError::InvalidSampleRate {
            sample_rate_hz,
            min: MIN_SAMPLE_RATE_HZ,
            max: MAX_SAMPLE_RATE_HZ,
        });
    }
    Ok(())
}

fn validate_frequency_range(
    min_hz: f64,
    max_hz: f64,
    sample_rate_hz: u32,
) -> Result<(), AnalyzerHistoryError> {
    let nyquist_hz = f64::from(sample_rate_hz) * 0.5;
    if !min_hz.is_finite()
        || !max_hz.is_finite()
        || min_hz < MIN_SUPPORTED_FREQ_HZ
        || max_hz <= min_hz
        || max_hz > nyquist_hz
    {
        return Err(AnalyzerHistoryError::InvalidFrequencyRange {
            min_hz: format!("{min_hz}"),
            max_hz: format!("{max_hz}"),
            nyquist_hz: format!("{nyquist_hz}"),
        });
    }
    Ok(())
}

fn validate_band_db(field: &'static str, value: f32) -> Result<(), AnalyzerHistoryError> {
    if !value.is_finite() {
        return Err(AnalyzerHistoryError::NonFiniteValue { field });
    }
    if !(MIN_BAND_DB..=MAX_BAND_DB).contains(&value) {
        return Err(AnalyzerHistoryError::ValueOutOfRange {
            field,
            value: format!("{value}"),
            min: format!("{MIN_BAND_DB}"),
            max: format!("{MAX_BAND_DB}"),
        });
    }
    Ok(())
}

fn validate_lufs(field: &'static str, value: f64) -> Result<(), AnalyzerHistoryError> {
    validate_f64_range(field, value, MIN_LUFS, MAX_LUFS)
}

fn validate_f64_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AnalyzerHistoryError> {
    if !value.is_finite() {
        return Err(AnalyzerHistoryError::NonFiniteValue { field });
    }
    if !(min..=max).contains(&value) {
        return Err(AnalyzerHistoryError::ValueOutOfRange {
            field,
            value: format!("{value}"),
            min: format!("{min}"),
            max: format!("{max}"),
        });
    }
    Ok(())
}

fn canonicalize_f32(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn canonicalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn write_f32_be(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&canonicalize_f32(value).to_bits().to_be_bytes());
}

fn write_f64_be(out: &mut Vec<u8>, value: f64) {
    out.extend_from_slice(&canonicalize_f64(value).to_bits().to_be_bytes());
}

fn format_hex_u64(value: u64) -> String {
    format!("{value:016x}")
}

fn format_hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests;
