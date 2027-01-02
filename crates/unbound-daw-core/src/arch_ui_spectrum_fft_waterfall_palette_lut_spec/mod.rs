use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_LUT_SIZE: usize = 256;
const MIN_LUT_SIZE: usize = 2;
const MAX_LUT_SIZE: usize = 4096;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FFT_SIZE: usize = 64;
const MAX_FFT_SIZE: usize = 65_536;
const MAX_DISPLAY_BINS: usize = 8_192;
const MIN_TILT_DB_PER_OCT: f64 = -12.0;
const MAX_TILT_DB_PER_OCT: f64 = 12.0;
const DEFAULT_TILT_PIVOT_HZ: f64 = 1_000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum WaterfallLutError {
    InvalidLutSize {
        size: usize,
    },
    InsufficientColorStops {
        count: usize,
    },
    InvalidStopPosition {
        index: usize,
        position: f64,
    },
    UnsortedColorStops {
        index: usize,
        prev: f64,
        current: f64,
    },
    InvalidGamma {
        gamma: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidFftSize {
        fft_size: usize,
    },
    InvalidFrequencyRange {
        min_hz: f64,
        max_hz: f64,
        nyquist_hz: f64,
    },
    InvalidDisplayBins {
        display_bins: usize,
    },
    InvalidDbRange {
        floor_db: f64,
        ceiling_db: f64,
    },
    InvalidTilt {
        tilt_db_per_oct: f64,
    },
    NonFiniteValue {
        field: String,
        value: f64,
    },
    NormalizedValueOutOfRange {
        value: f64,
    },
    LutIndexOutOfRange {
        index: usize,
        len: usize,
    },
    FftBufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    RowLengthMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidRingCapacity {
        max_rows: usize,
    },
    EmptyFrequencyBandSet,
    FrequencyOutOfRange {
        freq_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
}

impl fmt::Display for WaterfallLutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLutSize { size } => write!(
                f,
                "色表查找表长度无效：{size}，必须在 {MIN_LUT_SIZE}..={MAX_LUT_SIZE} 范围内"
            ),
            Self::InsufficientColorStops { count } => {
                write!(f, "自定义色标控制点数量不足：{count}，至少需要 2 个控制点")
            }
            Self::InvalidStopPosition { index, position } => {
                write!(
                    f,
                    "第 {index} 个色标控制点位置无效：{position}，必须为 0.0..=1.0 内的有限数值"
                )
            }
            Self::UnsortedColorStops {
                index,
                prev,
                current,
            } => {
                write!(
                    f,
                    "色标控制点未按严格升序排列：索引 {index} 的位置 {current} 不大于前一项 {prev}"
                )
            }
            Self::InvalidGamma { gamma } => {
                write!(f, "伽马校正系数无效：{gamma}，必须为大于 0 的有限数值")
            }
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{sample_rate_hz} Hz，必须在 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} 范围内"
            ),
            Self::InvalidFftSize { fft_size } => write!(
                f,
                "FFT 点数无效：{fft_size}，必须为 {MIN_FFT_SIZE}..={MAX_FFT_SIZE} 范围内的 2 的幂"
            ),
            Self::InvalidFrequencyRange {
                min_hz,
                max_hz,
                nyquist_hz,
            } => write!(
                f,
                "频率范围无效：下限 {min_hz} Hz，上限 {max_hz} Hz，奈奎斯特频率 {nyquist_hz} Hz"
            ),
            Self::InvalidDisplayBins { display_bins } => write!(
                f,
                "对数分箱显示列数无效：{display_bins}，必须在 1..={MAX_DISPLAY_BINS} 范围内"
            ),
            Self::InvalidDbRange {
                floor_db,
                ceiling_db,
            } => {
                write!(
                    f,
                    "分贝范围无效：下限 {floor_db} dB 必须小于上限 {ceiling_db} dB 且均为有限数值"
                )
            }
            Self::InvalidTilt { tilt_db_per_oct } => write!(
                f,
                "频谱倾斜补偿无效：{tilt_db_per_oct} dB/八度，必须在 {MIN_TILT_DB_PER_OCT}..={MAX_TILT_DB_PER_OCT} 范围内"
            ),
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段 {field} 包含非有限数值：{value}")
            }
            Self::NormalizedValueOutOfRange { value } => {
                write!(
                    f,
                    "归一化幅值超出范围：{value}，必须为 0.0..=1.0 内的有限数值"
                )
            }
            Self::LutIndexOutOfRange { index, len } => {
                write!(f, "色表索引越界：{index}，当前色表长度为 {len}")
            }
            Self::FftBufferLengthMismatch { expected, actual } => {
                write!(f, "FFT 幅度谱长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::RowLengthMismatch { expected, actual } => {
                write!(f, "瀑布图行数据长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidRingCapacity { max_rows } => {
                write!(f, "瀑布图环形缓冲区最大行数无效：{max_rows}，必须大于 0")
            }
            Self::EmptyFrequencyBandSet => write!(f, "频段集合不能为空"),
            Self::FrequencyOutOfRange {
                freq_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "频率超出分箱范围：{freq_hz} Hz，有效范围为 {min_hz}..={max_hz} Hz"
                )
            }
        }
    }
}

impl Error for WaterfallLutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn to_packed_u32(self) -> u32 {
        ((self.r as u32) << 24) | ((self.g as u32) << 16) | ((self.b as u32) << 8) | (self.a as u32)
    }

    pub fn from_packed_u32(packed: u32) -> Self {
        Self {
            r: ((packed >> 24) & 0xFF) as u8,
            g: ((packed >> 16) & 0xFF) as u8,
            b: ((packed >> 8) & 0xFF) as u8,
            a: (packed & 0xFF) as u8,
        }
    }

    pub fn to_normalized_f32(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    pub fn luminance_bt709(self) -> f64 {
        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        let k = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 {
            let v = a as f64 + (b as f64 - a as f64) * k;
            v.round().clamp(0.0, 255.0) as u8
        };
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PalettePreset {
    Magma,
    Viridis,
    Inferno,
    Plasma,
    Grayscale,
    DawAmber,
    Custom,
}

impl PalettePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Magma => "岩浆高对比",
            Self::Viridis => "翠蓝感知均匀",
            Self::Inferno => "烈焰热力",
            Self::Plasma => "等离子紫黄",
            Self::Grayscale => "灰度单色",
            Self::DawAmber => "工作站琥珀",
            Self::Custom => "自定义色标",
        }
    }

    pub fn default_stops(self) -> Vec<ColorStop> {
        match self {
            Self::Magma => vec![
                ColorStop::new(0.0, Rgba8::rgb(0, 0, 4)),
                ColorStop::new(0.25, Rgba8::rgb(81, 18, 124)),
                ColorStop::new(0.5, Rgba8::rgb(183, 55, 121)),
                ColorStop::new(0.75, Rgba8::rgb(252, 137, 97)),
                ColorStop::new(1.0, Rgba8::rgb(252, 253, 191)),
            ],
            Self::Viridis => vec![
                ColorStop::new(0.0, Rgba8::rgb(68, 1, 84)),
                ColorStop::new(0.25, Rgba8::rgb(59, 82, 139)),
                ColorStop::new(0.5, Rgba8::rgb(33, 145, 140)),
                ColorStop::new(0.75, Rgba8::rgb(94, 201, 98)),
                ColorStop::new(1.0, Rgba8::rgb(253, 231, 37)),
            ],
            Self::Inferno => vec![
                ColorStop::new(0.0, Rgba8::rgb(0, 0, 4)),
                ColorStop::new(0.25, Rgba8::rgb(87, 16, 110)),
                ColorStop::new(0.5, Rgba8::rgb(188, 55, 84)),
                ColorStop::new(0.75, Rgba8::rgb(249, 142, 9)),
                ColorStop::new(1.0, Rgba8::rgb(252, 255, 164)),
            ],
            Self::Plasma => vec![
                ColorStop::new(0.0, Rgba8::rgb(13, 8, 135)),
                ColorStop::new(0.25, Rgba8::rgb(126, 3, 168)),
                ColorStop::new(0.5, Rgba8::rgb(204, 71, 120)),
                ColorStop::new(0.75, Rgba8::rgb(248, 149, 64)),
                ColorStop::new(1.0, Rgba8::rgb(240, 249, 33)),
            ],
            Self::Grayscale => vec![
                ColorStop::new(0.0, Rgba8::rgb(0, 0, 0)),
                ColorStop::new(1.0, Rgba8::rgb(255, 255, 255)),
            ],
            Self::DawAmber | Self::Custom => vec![
                ColorStop::new(0.0, Rgba8::rgb(8, 10, 16)),
                ColorStop::new(0.3, Rgba8::rgb(28, 62, 110)),
                ColorStop::new(0.6, Rgba8::rgb(214, 112, 34)),
                ColorStop::new(0.85, Rgba8::rgb(248, 196, 68)),
                ColorStop::new(1.0, Rgba8::rgb(255, 248, 224)),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorStop {
    pub position: f64,
    pub color: Rgba8,
}

impl ColorStop {
    pub fn new(position: f64, color: Rgba8) -> Self {
        Self { position, color }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaletteLut {
    preset: PalettePreset,
    gamma: f64,
    entries: Vec<Rgba8>,
}

impl PaletteLut {
    pub fn from_preset(preset: PalettePreset) -> Result<Self, WaterfallLutError> {
        Self::from_preset_with_options(preset, DEFAULT_LUT_SIZE, 1.0)
    }

    pub fn from_preset_with_options(
        preset: PalettePreset,
        lut_size: usize,
        gamma: f64,
    ) -> Result<Self, WaterfallLutError> {
        let stops = preset.default_stops();
        Self::build(preset, &stops, lut_size, gamma)
    }

    pub fn from_custom_stops(
        stops: &[ColorStop],
        lut_size: usize,
        gamma: f64,
    ) -> Result<Self, WaterfallLutError> {
        Self::build(PalettePreset::Custom, stops, lut_size, gamma)
    }

    fn build(
        preset: PalettePreset,
        stops: &[ColorStop],
        lut_size: usize,
        gamma: f64,
    ) -> Result<Self, WaterfallLutError> {
        if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&lut_size) {
            return Err(WaterfallLutError::InvalidLutSize { size: lut_size });
        }
        if !gamma.is_finite() || gamma <= 0.0 {
            return Err(WaterfallLutError::InvalidGamma { gamma });
        }
        if stops.len() < 2 {
            return Err(WaterfallLutError::InsufficientColorStops { count: stops.len() });
        }

        let mut prev_pos: Option<f64> = None;
        for (idx, stop) in stops.iter().enumerate() {
            if !stop.position.is_finite() || !(0.0..=1.0).contains(&stop.position) {
                return Err(WaterfallLutError::InvalidStopPosition {
                    index: idx,
                    position: stop.position,
                });
            }
            if let Some(prev) = prev_pos
                && stop.position <= prev
            {
                return Err(WaterfallLutError::UnsortedColorStops {
                    index: idx,
                    prev,
                    current: stop.position,
                });
            }
            prev_pos = Some(stop.position);
        }

        let mut entries = Vec::with_capacity(lut_size);
        let denom = (lut_size - 1) as f64;
        for i in 0..lut_size {
            let linear_t = i as f64 / denom;
            let t = linear_t.powf(gamma).clamp(0.0, 1.0);
            let color = interpolate_stops(stops, t);
            entries.push(color);
        }

        Ok(Self {
            preset,
            gamma,
            entries,
        })
    }

    pub fn preset(&self) -> PalettePreset {
        self.preset
    }

    pub fn gamma(&self) -> f64 {
        self.gamma
    }

    pub fn lut_size(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[Rgba8] {
        &self.entries
    }

    pub fn normalized_to_index(&self, value: f64) -> Result<usize, WaterfallLutError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(WaterfallLutError::NormalizedValueOutOfRange { value });
        }
        let max_idx = self.entries.len() - 1;
        Ok((value * max_idx as f64).round().clamp(0.0, max_idx as f64) as usize)
    }

    pub fn normalized_to_index_clamped(&self, value: f64) -> Result<usize, WaterfallLutError> {
        if !value.is_finite() {
            return Err(WaterfallLutError::NonFiniteValue {
                field: "normalized_value".to_string(),
                value,
            });
        }
        let max_idx = self.entries.len() - 1;
        let clamped = value.clamp(0.0, 1.0);
        Ok((clamped * max_idx as f64)
            .round()
            .clamp(0.0, max_idx as f64) as usize)
    }

    pub fn sample_index(&self, index: usize) -> Result<Rgba8, WaterfallLutError> {
        self.entries
            .get(index)
            .copied()
            .ok_or(WaterfallLutError::LutIndexOutOfRange {
                index,
                len: self.entries.len(),
            })
    }

    pub fn sample_normalized(&self, value: f64) -> Result<Rgba8, WaterfallLutError> {
        let idx = self.normalized_to_index(value)?;
        self.sample_index(idx)
    }

    pub fn sample_normalized_clamped(&self, value: f64) -> Result<Rgba8, WaterfallLutError> {
        let idx = self.normalized_to_index_clamped(value)?;
        self.sample_index(idx)
    }

    pub fn checksum_fnv1a(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0000_0100_0000_01b3;
        for color in &self.entries {
            for byte in [color.r, color.g, color.b, color.a] {
                hash ^= byte as u64;
                hash = hash.wrapping_mul(prime);
            }
        }
        hash
    }
}

fn interpolate_stops(stops: &[ColorStop], t: f64) -> Rgba8 {
    let first = stops[0];
    if t <= first.position {
        return first.color;
    }
    let last = stops[stops.len() - 1];
    if t >= last.position {
        return last.color;
    }
    for pair in stops.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if t >= a.position && t <= b.position {
            let span = b.position - a.position;
            let local_t = if span > 0.0 {
                (t - a.position) / span
            } else {
                0.0
            };
            return a.color.lerp(b.color, local_t);
        }
    }
    last.color
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinAggregationMode {
    MaxPeak,
    RmsEnergy,
    LinearAverage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FftLogBinConfig {
    pub sample_rate_hz: f64,
    pub fft_size: usize,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub display_bins: usize,
    pub aggregation: BinAggregationMode,
    pub db_floor: f64,
    pub db_ceiling: f64,
    pub tilt_db_per_octave: f64,
}

impl FftLogBinConfig {
    pub fn standard_daw(sample_rate_hz: f64, fft_size: usize, display_bins: usize) -> Self {
        let nyquist = (sample_rate_hz * 0.5).max(20.0);
        Self {
            sample_rate_hz,
            fft_size,
            min_freq_hz: 20.0,
            max_freq_hz: 20_000.0_f64.min(nyquist),
            display_bins,
            aggregation: BinAggregationMode::MaxPeak,
            db_floor: -96.0,
            db_ceiling: 0.0,
            tilt_db_per_octave: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), WaterfallLutError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(WaterfallLutError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.fft_size.is_power_of_two()
            || !(MIN_FFT_SIZE..=MAX_FFT_SIZE).contains(&self.fft_size)
        {
            return Err(WaterfallLutError::InvalidFftSize {
                fft_size: self.fft_size,
            });
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz <= 0.0
            || self.min_freq_hz >= self.max_freq_hz
            || self.max_freq_hz > nyquist
        {
            return Err(WaterfallLutError::InvalidFrequencyRange {
                min_hz: self.min_freq_hz,
                max_hz: self.max_freq_hz,
                nyquist_hz: nyquist,
            });
        }
        if self.display_bins == 0 || self.display_bins > MAX_DISPLAY_BINS {
            return Err(WaterfallLutError::InvalidDisplayBins {
                display_bins: self.display_bins,
            });
        }
        if !self.db_floor.is_finite()
            || !self.db_ceiling.is_finite()
            || self.db_floor >= self.db_ceiling
        {
            return Err(WaterfallLutError::InvalidDbRange {
                floor_db: self.db_floor,
                ceiling_db: self.db_ceiling,
            });
        }
        if !self.tilt_db_per_octave.is_finite()
            || !(MIN_TILT_DB_PER_OCT..=MAX_TILT_DB_PER_OCT).contains(&self.tilt_db_per_octave)
        {
            return Err(WaterfallLutError::InvalidTilt {
                tilt_db_per_oct: self.tilt_db_per_octave,
            });
        }
        Ok(())
    }

    pub fn spectrum_len(&self) -> usize {
        self.fft_size / 2 + 1
    }

    pub fn bin_resolution_hz(&self) -> f64 {
        self.sample_rate_hz / self.fft_size as f64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogBinMapping {
    pub display_index: usize,
    pub freq_low_hz: f64,
    pub freq_center_hz: f64,
    pub freq_high_hz: f64,
    pub fft_bin_start: usize,
    pub fft_bin_end: usize,
    pub tilt_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogBinTable {
    config: FftLogBinConfig,
    mappings: Vec<LogBinMapping>,
}

impl LogBinTable {
    pub fn build(config: FftLogBinConfig) -> Result<Self, WaterfallLutError> {
        config.validate()?;
        let log_min = config.min_freq_hz.ln();
        let log_max = config.max_freq_hz.ln();
        let log_span = log_max - log_min;
        let max_bin_idx = config.spectrum_len() - 1;
        let bin_res = config.bin_resolution_hz();
        let mut mappings = Vec::with_capacity(config.display_bins);

        for i in 0..config.display_bins {
            let t0 = i as f64 / config.display_bins as f64;
            let t1 = (i + 1) as f64 / config.display_bins as f64;
            let freq_low_hz = (log_min + log_span * t0).exp();
            let freq_high_hz = (log_min + log_span * t1).exp();
            let freq_center_hz = (freq_low_hz * freq_high_hz).sqrt();

            let raw_start = (freq_low_hz / bin_res).floor() as usize;
            let raw_end = (freq_high_hz / bin_res).ceil() as usize;
            let fft_bin_start = raw_start.min(max_bin_idx);
            let fft_bin_end = raw_end.max(fft_bin_start + 1).min(max_bin_idx + 1);

            let tilt_gain_db = if config.tilt_db_per_octave == 0.0 {
                0.0
            } else {
                config.tilt_db_per_octave * (freq_center_hz / DEFAULT_TILT_PIVOT_HZ).log2()
            };

            mappings.push(LogBinMapping {
                display_index: i,
                freq_low_hz,
                freq_center_hz,
                freq_high_hz,
                fft_bin_start,
                fft_bin_end,
                tilt_gain_db,
            });
        }

        Ok(Self { config, mappings })
    }

    pub fn config(&self) -> &FftLogBinConfig {
        &self.config
    }

    pub fn mappings(&self) -> &[LogBinMapping] {
        &self.mappings
    }

    pub fn freq_to_display_bin(&self, freq_hz: f64) -> Result<usize, WaterfallLutError> {
        if !freq_hz.is_finite() {
            return Err(WaterfallLutError::NonFiniteValue {
                field: "freq_hz".to_string(),
                value: freq_hz,
            });
        }
        if freq_hz < self.config.min_freq_hz || freq_hz > self.config.max_freq_hz {
            return Err(WaterfallLutError::FrequencyOutOfRange {
                freq_hz,
                min_hz: self.config.min_freq_hz,
                max_hz: self.config.max_freq_hz,
            });
        }
        let log_min = self.config.min_freq_hz.ln();
        let log_max = self.config.max_freq_hz.ln();
        let ratio = (freq_hz.ln() - log_min) / (log_max - log_min);
        let idx = (ratio * self.config.display_bins as f64).floor() as isize;
        Ok(idx.clamp(0, (self.config.display_bins - 1) as isize) as usize)
    }

    pub fn project_magnitudes_to_db(
        &self,
        fft_magnitudes: &[f64],
    ) -> Result<Vec<f64>, WaterfallLutError> {
        let expected = self.config.spectrum_len();
        if fft_magnitudes.len() != expected {
            return Err(WaterfallLutError::FftBufferLengthMismatch {
                expected,
                actual: fft_magnitudes.len(),
            });
        }
        for (idx, &val) in fft_magnitudes.iter().enumerate() {
            if !val.is_finite() {
                return Err(WaterfallLutError::NonFiniteValue {
                    field: format!("fft_magnitudes[{idx}]"),
                    value: val,
                });
            }
        }

        let mut db_out = Vec::with_capacity(self.mappings.len());
        for mapping in &self.mappings {
            let slice = &fft_magnitudes[mapping.fft_bin_start..mapping.fft_bin_end];
            let linear_val = aggregate_slice(slice, self.config.aggregation);
            let raw_db = amplitude_to_db(linear_val, self.config.db_floor);
            let tilted_db =
                (raw_db + mapping.tilt_gain_db).clamp(self.config.db_floor, self.config.db_ceiling);
            db_out.push(tilted_db);
        }
        Ok(db_out)
    }

    pub fn project_to_normalized(
        &self,
        fft_magnitudes: &[f64],
    ) -> Result<Vec<f64>, WaterfallLutError> {
        let db_bins = self.project_magnitudes_to_db(fft_magnitudes)?;
        let span = self.config.db_ceiling - self.config.db_floor;
        Ok(db_bins
            .into_iter()
            .map(|db| ((db - self.config.db_floor) / span).clamp(0.0, 1.0))
            .collect())
    }

    pub fn project_to_row(
        &self,
        frame_index: u64,
        fft_magnitudes: &[f64],
        lut: &PaletteLut,
        active_threshold_db: f64,
    ) -> Result<WaterfallFrameRow, WaterfallLutError> {
        if !active_threshold_db.is_finite() {
            return Err(WaterfallLutError::NonFiniteValue {
                field: "active_threshold_db".to_string(),
                value: active_threshold_db,
            });
        }
        let db_bins = self.project_magnitudes_to_db(fft_magnitudes)?;
        let span = self.config.db_ceiling - self.config.db_floor;
        let mut color_indices = Vec::with_capacity(db_bins.len());
        let mut rgba_row = Vec::with_capacity(db_bins.len());
        let mut peak_db = self.config.db_floor;
        let mut peak_bin = 0usize;
        let mut active_bin_count = 0usize;

        for (idx, &db) in db_bins.iter().enumerate() {
            let norm = ((db - self.config.db_floor) / span).clamp(0.0, 1.0);
            let color_idx = lut.normalized_to_index_clamped(norm)?;
            let rgba = lut.sample_index(color_idx)?;
            color_indices.push(color_idx);
            rgba_row.push(rgba);
            if db >= active_threshold_db {
                active_bin_count += 1;
            }
            if idx == 0 || db > peak_db {
                peak_db = db;
                peak_bin = idx;
            }
        }

        let peak_freq_hz = self
            .mappings
            .get(peak_bin)
            .map(|m| m.freq_center_hz)
            .unwrap_or(self.config.min_freq_hz);

        Ok(WaterfallFrameRow {
            frame_index,
            db_bins,
            color_indices,
            rgba_row,
            peak_freq_hz,
            peak_db,
            active_bin_count,
        })
    }

    pub fn summarize_bands(
        &self,
        db_bins: &[f64],
        active_threshold_db: f64,
    ) -> Result<BandEnergyReport, WaterfallLutError> {
        if db_bins.len() != self.mappings.len() {
            return Err(WaterfallLutError::RowLengthMismatch {
                expected: self.mappings.len(),
                actual: db_bins.len(),
            });
        }
        if !active_threshold_db.is_finite() {
            return Err(WaterfallLutError::NonFiniteValue {
                field: "active_threshold_db".to_string(),
                value: active_threshold_db,
            });
        }

        let mut sums: BTreeMap<FrequencyBandId, (f64, usize, f64)> = BTreeMap::new();
        for (idx, &db) in db_bins.iter().enumerate() {
            if !db.is_finite() {
                return Err(WaterfallLutError::NonFiniteValue {
                    field: format!("db_bins[{idx}]"),
                    value: db,
                });
            }
            let freq = self.mappings[idx].freq_center_hz;
            let band = FrequencyBandId::classify(freq);
            let entry = sums.entry(band).or_insert((0.0, 0, self.config.db_floor));
            entry.0 += db;
            entry.1 += 1;
            if entry.1 == 1 || db > entry.2 {
                entry.2 = db;
            }
        }

        let mut summaries = BTreeMap::new();
        let mut active_bands = BTreeSet::new();
        for (band, (sum_db, count, peak_db)) in sums {
            let mean_db = if count > 0 {
                sum_db / count as f64
            } else {
                self.config.db_floor
            };
            let is_active = peak_db >= active_threshold_db;
            if is_active {
                active_bands.insert(band);
            }
            summaries.insert(
                band,
                BandEnergySummary {
                    band,
                    bin_count: count,
                    mean_db,
                    peak_db,
                    is_active,
                },
            );
        }

        if summaries.is_empty() {
            return Err(WaterfallLutError::EmptyFrequencyBandSet);
        }

        Ok(BandEnergyReport {
            summaries,
            active_bands,
        })
    }
}

fn aggregate_slice(slice: &[f64], mode: BinAggregationMode) -> f64 {
    if slice.is_empty() {
        return 0.0;
    }
    match mode {
        BinAggregationMode::MaxPeak => {
            let mut max_val = 0.0_f64;
            for &v in slice {
                let abs_v = v.abs();
                if abs_v > max_val {
                    max_val = abs_v;
                }
            }
            max_val
        }
        BinAggregationMode::RmsEnergy => {
            let mut sum_sq = 0.0_f64;
            for &v in slice {
                sum_sq += v * v;
            }
            (sum_sq / slice.len() as f64).sqrt()
        }
        BinAggregationMode::LinearAverage => {
            let mut sum = 0.0_f64;
            for &v in slice {
                sum += v.abs();
            }
            sum / slice.len() as f64
        }
    }
}

pub fn amplitude_to_db(amplitude: f64, floor_db: f64) -> f64 {
    let abs_amp = amplitude.abs();
    if abs_amp <= 0.0 || !abs_amp.is_finite() {
        return floor_db;
    }
    (20.0 * abs_amp.log10()).max(floor_db)
}

pub fn normalize_db(db: f64, floor_db: f64, ceiling_db: f64) -> Result<f64, WaterfallLutError> {
    if !floor_db.is_finite() || !ceiling_db.is_finite() || floor_db >= ceiling_db {
        return Err(WaterfallLutError::InvalidDbRange {
            floor_db,
            ceiling_db,
        });
    }
    if !db.is_finite() {
        return Err(WaterfallLutError::NonFiniteValue {
            field: "db".to_string(),
            value: db,
        });
    }
    Ok(((db - floor_db) / (ceiling_db - floor_db)).clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrequencyBandId {
    SubBass,
    Bass,
    LowMid,
    Mid,
    HighMid,
    Presence,
    Brilliance,
}

impl FrequencyBandId {
    pub fn classify(freq_hz: f64) -> Self {
        if freq_hz < 60.0 {
            Self::SubBass
        } else if freq_hz < 250.0 {
            Self::Bass
        } else if freq_hz < 500.0 {
            Self::LowMid
        } else if freq_hz < 2_000.0 {
            Self::Mid
        } else if freq_hz < 4_000.0 {
            Self::HighMid
        } else if freq_hz < 6_000.0 {
            Self::Presence
        } else {
            Self::Brilliance
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SubBass => "超低频",
            Self::Bass => "低频",
            Self::LowMid => "中低频",
            Self::Mid => "中频",
            Self::HighMid => "中高频",
            Self::Presence => "临场频",
            Self::Brilliance => "明亮度",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandEnergySummary {
    pub band: FrequencyBandId,
    pub bin_count: usize,
    pub mean_db: f64,
    pub peak_db: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandEnergyReport {
    pub summaries: BTreeMap<FrequencyBandId, BandEnergySummary>,
    pub active_bands: BTreeSet<FrequencyBandId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaterfallFrameRow {
    pub frame_index: u64,
    pub db_bins: Vec<f64>,
    pub color_indices: Vec<usize>,
    pub rgba_row: Vec<Rgba8>,
    pub peak_freq_hz: f64,
    pub peak_db: f64,
    pub active_bin_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaterfallRingSpec {
    max_rows: usize,
    display_bins: usize,
    rows: Vec<WaterfallFrameRow>,
    write_cursor: usize,
    total_pushed: u64,
}

impl WaterfallRingSpec {
    pub fn new(max_rows: usize, display_bins: usize) -> Result<Self, WaterfallLutError> {
        if max_rows == 0 {
            return Err(WaterfallLutError::InvalidRingCapacity { max_rows });
        }
        if display_bins == 0 || display_bins > MAX_DISPLAY_BINS {
            return Err(WaterfallLutError::InvalidDisplayBins { display_bins });
        }
        Ok(Self {
            max_rows,
            display_bins,
            rows: Vec::with_capacity(max_rows),
            write_cursor: 0,
            total_pushed: 0,
        })
    }

    pub fn max_rows(&self) -> usize {
        self.max_rows
    }

    pub fn display_bins(&self) -> usize {
        self.display_bins
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn total_pushed(&self) -> u64 {
        self.total_pushed
    }

    pub fn push_row(&mut self, row: WaterfallFrameRow) -> Result<(), WaterfallLutError> {
        if row.db_bins.len() != self.display_bins
            || row.color_indices.len() != self.display_bins
            || row.rgba_row.len() != self.display_bins
        {
            return Err(WaterfallLutError::RowLengthMismatch {
                expected: self.display_bins,
                actual: row.db_bins.len(),
            });
        }
        if self.rows.len() < self.max_rows {
            self.rows.push(row);
        } else {
            self.rows[self.write_cursor] = row;
            self.write_cursor = (self.write_cursor + 1) % self.max_rows;
        }
        self.total_pushed = self.total_pushed.saturating_add(1);
        Ok(())
    }

    pub fn rows_oldest_first(&self) -> Vec<&WaterfallFrameRow> {
        if self.rows.len() < self.max_rows {
            self.rows.iter().collect()
        } else {
            let mut out = Vec::with_capacity(self.rows.len());
            for offset in 0..self.max_rows {
                let idx = (self.write_cursor + offset) % self.max_rows;
                out.push(&self.rows[idx]);
            }
            out
        }
    }

    pub fn rows_newest_first(&self) -> Vec<&WaterfallFrameRow> {
        let mut out = self.rows_oldest_first();
        out.reverse();
        out
    }

    pub fn color_index_histogram(&self) -> BTreeMap<usize, u64> {
        let mut hist = BTreeMap::new();
        for row in &self.rows {
            for &idx in &row.color_indices {
                *hist.entry(idx).or_insert(0) += 1;
            }
        }
        hist
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.write_cursor = 0;
    }
}

#[cfg(test)]
mod tests;
