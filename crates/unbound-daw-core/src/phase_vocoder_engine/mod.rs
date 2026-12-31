use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fmt;

pub const MIN_WINDOW_SIZE: usize = 64;
pub const MAX_WINDOW_SIZE: usize = 16_384;
pub const MIN_HOP_SIZE: usize = 16;
pub const MAX_HOP_SIZE: usize = 8_192;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_STRETCH_RATIO: f64 = 0.25;
pub const MAX_STRETCH_RATIO: f64 = 4.0;
pub const DEFAULT_STRETCH_RATIO: f64 = 1.0;
pub const DEFAULT_HISTORY_DEPTH: usize = 64;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

const SHA256_INITIAL: [u32; 8] = [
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

#[derive(Debug, Clone, PartialEq)]
pub enum PhaseVocoderError {
    InvalidWindowSize {
        size: usize,
    },
    WindowSizeNotPowerOfTwo {
        size: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidAnalysisHop {
        hop: usize,
        window_size: usize,
    },
    InvalidStretchRatio {
        ratio: f64,
    },
    InvalidColaGain {
        min_gain: f64,
        max_gain: f64,
    },
    SpectrumLengthMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteValue {
        context: &'static str,
        index: usize,
    },
    NegativeMagnitude {
        index: usize,
        value: f64,
    },
    InvalidPeakThreshold {
        threshold: f64,
    },
    InvalidStateTransition {
        from: EngineState,
        action: &'static str,
    },
    EmptyUndoStack,
    EmptyRedoStack,
    InvalidHistoryDepth {
        depth: usize,
    },
    Overflow {
        context: &'static str,
    },
}

impl fmt::Display for PhaseVocoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWindowSize { size } => {
                write!(
                    f,
                    "窗长度 {size} 超出允许范围 [{MIN_WINDOW_SIZE}, {MAX_WINDOW_SIZE}]"
                )
            }
            Self::WindowSizeNotPowerOfTwo { size } => {
                write!(f, "窗长度 {size} 必须为 2 的整数次幂")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出允许范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::InvalidAnalysisHop { hop, window_size } => {
                write!(
                    f,
                    "分析帧步长 {hop} 无效，必须满足范围 [{MIN_HOP_SIZE}, {}] 且不超过窗长度 {window_size} 的一半",
                    MAX_HOP_SIZE
                )
            }
            Self::InvalidStretchRatio { ratio } => {
                write!(
                    f,
                    "时间伸缩比 {ratio} 无效，必须为有限数值且位于 [{MIN_STRETCH_RATIO}, {MAX_STRETCH_RATIO}]"
                )
            }
            Self::InvalidColaGain { min_gain, max_gain } => {
                write!(
                    f,
                    "窗函数叠加增益校验失败，最小增益 {min_gain}，最大增益 {max_gain}"
                )
            }
            Self::SpectrumLengthMismatch { expected, actual } => {
                write!(f, "频谱 bin 数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteValue { context, index } => {
                write!(f, "{context} 在索引 {index} 处包含非有限数值")
            }
            Self::NegativeMagnitude { index, value } => {
                write!(f, "幅度谱在索引 {index} 处出现负值 {value}")
            }
            Self::InvalidPeakThreshold { threshold } => {
                write!(f, "峰值检测阈值 {threshold} 无效，必须为有限非负值")
            }
            Self::InvalidStateTransition { from, action } => {
                write!(
                    f,
                    "引擎当前处于状态 {}，无法执行操作：{action}",
                    from.label()
                )
            }
            Self::EmptyUndoStack => write!(f, "撤销栈为空，无法执行撤销"),
            Self::EmptyRedoStack => write!(f, "重做栈为空，无法执行重做"),
            Self::InvalidHistoryDepth { depth } => {
                write!(f, "命令历史最大深度 {depth} 无效，必须大于 0")
            }
            Self::Overflow { context } => {
                write!(f, "{context} 计算发生数值溢出")
            }
        }
    }
}

impl std::error::Error for PhaseVocoderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindowFunction {
    Hann,
    Hamming,
    Blackman,
}

impl WindowFunction {
    pub fn code(self) -> u8 {
        match self {
            Self::Hann => 1,
            Self::Hamming => 2,
            Self::Blackman => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hann => "汉宁窗",
            Self::Hamming => "汉明窗",
            Self::Blackman => "布莱克曼窗",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowConfig {
    pub window_type: WindowFunction,
    pub window_size: usize,
    pub periodic: bool,
    pub normalize_cola: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            window_type: WindowFunction::Hann,
            window_size: 2_048,
            periodic: true,
            normalize_cola: true,
        }
    }
}

impl WindowConfig {
    pub fn validate(&self) -> Result<(), PhaseVocoderError> {
        if self.window_size < MIN_WINDOW_SIZE || self.window_size > MAX_WINDOW_SIZE {
            return Err(PhaseVocoderError::InvalidWindowSize {
                size: self.window_size,
            });
        }
        if !self.window_size.is_power_of_two() {
            return Err(PhaseVocoderError::WindowSizeNotPowerOfTwo {
                size: self.window_size,
            });
        }
        Ok(())
    }

    pub fn num_bins(&self) -> Result<usize, PhaseVocoderError> {
        self.validate()?;
        Ok(self.window_size / 2 + 1)
    }
}

pub fn compute_window_weights(config: &WindowConfig) -> Result<Vec<f64>, PhaseVocoderError> {
    config.validate()?;
    let n = config.window_size;
    let denom = if config.periodic {
        n as f64
    } else {
        (n - 1) as f64
    };
    let mut weights = Vec::with_capacity(n);
    for i in 0..n {
        let phase = 2.0 * PI * (i as f64) / denom;
        let w = match config.window_type {
            WindowFunction::Hann => 0.5 - 0.5 * phase.cos(),
            WindowFunction::Hamming => 0.54 - 0.46 * phase.cos(),
            WindowFunction::Blackman => 0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos(),
        };
        if !w.is_finite() {
            return Err(PhaseVocoderError::NonFiniteValue {
                context: "窗函数权重",
                index: i,
            });
        }
        weights.push(w);
    }
    Ok(weights)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColaReport {
    pub min_gain: f64,
    pub max_gain: f64,
    pub mean_gain: f64,
    pub ripple_db: f64,
    pub is_uniform: bool,
}

pub fn validate_cola_gain(
    config: &WindowConfig,
    analysis_hop: usize,
) -> Result<ColaReport, PhaseVocoderError> {
    config.validate()?;
    validate_analysis_hop(analysis_hop, config.window_size)?;
    let weights = compute_window_weights(config)?;
    let mut sum = vec![0.0_f64; analysis_hop];
    for (idx, w) in weights.iter().enumerate() {
        let slot = idx % analysis_hop;
        sum[slot] += w * w;
    }
    let mut min_gain = f64::INFINITY;
    let mut max_gain = f64::NEG_INFINITY;
    let mut total = 0.0_f64;
    for (slot, val) in sum.iter().enumerate() {
        if !val.is_finite() {
            return Err(PhaseVocoderError::NonFiniteValue {
                context: "叠加增益",
                index: slot,
            });
        }
        if *val < min_gain {
            min_gain = *val;
        }
        if *val > max_gain {
            max_gain = *val;
        }
        total += *val;
    }
    if min_gain <= 1.0e-12 || !max_gain.is_finite() {
        return Err(PhaseVocoderError::InvalidColaGain { min_gain, max_gain });
    }
    let mean_gain = total / (analysis_hop as f64);
    let ripple_db = 20.0 * (max_gain / min_gain).log10();
    let is_uniform = ripple_db <= 0.5;
    Ok(ColaReport {
        min_gain,
        max_gain,
        mean_gain,
        ripple_db,
        is_uniform,
    })
}

pub fn compute_normalized_window_weights(
    config: &WindowConfig,
    analysis_hop: usize,
) -> Result<Vec<f64>, PhaseVocoderError> {
    let mut weights = compute_window_weights(config)?;
    if config.normalize_cola {
        let report = validate_cola_gain(config, analysis_hop)?;
        let scale = 1.0 / report.mean_gain.sqrt();
        if !scale.is_finite() {
            return Err(PhaseVocoderError::InvalidColaGain {
                min_gain: report.min_gain,
                max_gain: report.max_gain,
            });
        }
        for w in &mut weights {
            *w *= scale;
        }
    }
    Ok(weights)
}

pub fn validate_analysis_hop(hop: usize, window_size: usize) -> Result<(), PhaseVocoderError> {
    let max_allowed = (window_size / 2).min(MAX_HOP_SIZE);
    if hop < MIN_HOP_SIZE || hop > max_allowed {
        return Err(PhaseVocoderError::InvalidAnalysisHop { hop, window_size });
    }
    Ok(())
}

pub fn validate_stretch_ratio(ratio: f64) -> Result<(), PhaseVocoderError> {
    if !ratio.is_finite() || ratio < MIN_STRETCH_RATIO || ratio > MAX_STRETCH_RATIO {
        return Err(PhaseVocoderError::InvalidStretchRatio { ratio });
    }
    Ok(())
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), PhaseVocoderError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PhaseVocoderError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseLockMode {
    Disabled,
    IdentityLock,
    ScaledIdentityLock,
}

impl PhaseLockMode {
    pub fn code(self) -> u8 {
        match self {
            Self::Disabled => 0,
            Self::IdentityLock => 1,
            Self::ScaledIdentityLock => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Disabled => "关闭相位锁定",
            Self::IdentityLock => "恒等相位锁定",
            Self::ScaledIdentityLock => "缩放恒等相位锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    Idle,
    Configured,
    Processing,
    Flushed,
    Faulted,
}

impl EngineState {
    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Configured => 1,
            Self::Processing => 2,
            Self::Flushed => 3,
            Self::Faulted => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Configured => "已配置",
            Self::Processing => "处理中",
            Self::Flushed => "已冲刷",
            Self::Faulted => "故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseVocoderConfig {
    pub sample_rate_hz: u32,
    pub window: WindowConfig,
    pub analysis_hop: usize,
    pub stretch_ratio: f64,
    pub phase_lock_mode: PhaseLockMode,
    pub peak_threshold_ratio: f64,
}

impl Default for PhaseVocoderConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            window: WindowConfig::default(),
            analysis_hop: 512,
            stretch_ratio: DEFAULT_STRETCH_RATIO,
            phase_lock_mode: PhaseLockMode::IdentityLock,
            peak_threshold_ratio: 0.01,
        }
    }
}

impl PhaseVocoderConfig {
    pub fn validate(&self) -> Result<(), PhaseVocoderError> {
        validate_sample_rate(self.sample_rate_hz)?;
        self.window.validate()?;
        validate_analysis_hop(self.analysis_hop, self.window.window_size)?;
        validate_stretch_ratio(self.stretch_ratio)?;
        if !self.peak_threshold_ratio.is_finite() || self.peak_threshold_ratio < 0.0 {
            return Err(PhaseVocoderError::InvalidPeakThreshold {
                threshold: self.peak_threshold_ratio,
            });
        }
        Ok(())
    }

    pub fn num_bins(&self) -> Result<usize, PhaseVocoderError> {
        self.window.num_bins()
    }

    pub fn hop_mapping(&self) -> Result<HopMapping, PhaseVocoderError> {
        self.validate()?;
        let synthesis_hop_f64 = (self.analysis_hop as f64) * self.stretch_ratio;
        let synthesis_hop = synthesis_hop_f64.round().max(1.0) as usize;
        let overlap_percent =
            (1.0 - (self.analysis_hop as f64) / (self.window.window_size as f64)) * 100.0;
        let effective_ratio = (synthesis_hop as f64) / (self.analysis_hop as f64);
        let hop_residual = synthesis_hop_f64 - (synthesis_hop as f64);
        Ok(HopMapping {
            window_size: self.window.window_size,
            analysis_hop: self.analysis_hop,
            stretch_ratio: self.stretch_ratio,
            synthesis_hop_f64,
            synthesis_hop,
            hop_residual,
            effective_ratio,
            overlap_percent,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HopMapping {
    pub window_size: usize,
    pub analysis_hop: usize,
    pub stretch_ratio: f64,
    pub synthesis_hop_f64: f64,
    pub synthesis_hop: usize,
    pub hop_residual: f64,
    pub effective_ratio: f64,
    pub overlap_percent: f64,
}

impl HopMapping {
    pub fn estimate_output_samples(&self, input_samples: usize) -> usize {
        ((input_samples as f64) * self.stretch_ratio).round() as usize
    }

    pub fn estimate_frame_count(&self, input_samples: usize) -> usize {
        if input_samples < self.window_size {
            return 0;
        }
        (input_samples - self.window_size) / self.analysis_hop + 1
    }

    pub fn map_input_to_output_sample(&self, input_sample: usize) -> f64 {
        (input_sample as f64) * self.stretch_ratio
    }

    pub fn map_output_to_input_sample(&self, output_sample: usize) -> f64 {
        (output_sample as f64) / self.stretch_ratio
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameScheduleEntry {
    pub frame_index: usize,
    pub analysis_start_sample: usize,
    pub synthesis_start_f64: f64,
    pub synthesis_start_rounded: usize,
    pub fractional_residual: f64,
    pub effective_synthesis_hop: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameScheduler {
    mapping: HopMapping,
    next_frame_index: usize,
    next_analysis_start: usize,
    next_synthesis_start_f64: f64,
    last_synthesis_start_rounded: usize,
}

impl FrameScheduler {
    pub fn new(config: &PhaseVocoderConfig) -> Result<Self, PhaseVocoderError> {
        let mapping = config.hop_mapping()?;
        Ok(Self {
            mapping,
            next_frame_index: 0,
            next_analysis_start: 0,
            next_synthesis_start_f64: 0.0,
            last_synthesis_start_rounded: 0,
        })
    }

    pub fn mapping(&self) -> HopMapping {
        self.mapping
    }

    pub fn reset(&mut self) {
        self.next_frame_index = 0;
        self.next_analysis_start = 0;
        self.next_synthesis_start_f64 = 0.0;
        self.last_synthesis_start_rounded = 0;
    }

    pub fn update_mapping(&mut self, mapping: HopMapping) {
        self.mapping = mapping;
    }

    pub fn frames_scheduled(&self) -> usize {
        self.next_frame_index
    }

    pub fn next_frame(&mut self) -> Result<FrameScheduleEntry, PhaseVocoderError> {
        let rounded = self.next_synthesis_start_f64.round().max(0.0) as usize;
        let effective_hop = if self.next_frame_index == 0 {
            0
        } else {
            rounded.saturating_sub(self.last_synthesis_start_rounded)
        };
        let entry = FrameScheduleEntry {
            frame_index: self.next_frame_index,
            analysis_start_sample: self.next_analysis_start,
            synthesis_start_f64: self.next_synthesis_start_f64,
            synthesis_start_rounded: rounded,
            fractional_residual: self.next_synthesis_start_f64 - (rounded as f64),
            effective_synthesis_hop: effective_hop,
        };
        self.next_frame_index =
            self.next_frame_index
                .checked_add(1)
                .ok_or(PhaseVocoderError::Overflow {
                    context: "帧序号递增",
                })?;
        self.next_analysis_start = self
            .next_analysis_start
            .checked_add(self.mapping.analysis_hop)
            .ok_or(PhaseVocoderError::Overflow {
                context: "分析采样游标递增",
            })?;
        self.next_synthesis_start_f64 += self.mapping.synthesis_hop_f64;
        self.last_synthesis_start_rounded = rounded;
        Ok(entry)
    }

    pub fn schedule_for_input_length(
        &mut self,
        input_samples: usize,
    ) -> Result<Vec<FrameScheduleEntry>, PhaseVocoderError> {
        let count = self.mapping.estimate_frame_count(input_samples);
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            entries.push(self.next_frame()?);
        }
        Ok(entries)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinPhaseState {
    pub bin_index: usize,
    pub last_analysis_phase: f64,
    pub last_synthesis_phase: f64,
    pub instantaneous_freq_rad: f64,
    pub locked_to_peak: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessedSpectrumFrame {
    pub frame_index: usize,
    pub schedule: FrameScheduleEntry,
    pub magnitudes: Vec<f64>,
    pub synthesis_phases: Vec<f64>,
    pub instantaneous_freqs: Vec<f64>,
    pub peak_bins: Vec<usize>,
    pub locked_peak_map: BTreeMap<usize, usize>,
    pub frame_fnv1a_64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineChecksum {
    pub fnv1a_64: u64,
    pub sha256: [u8; 32],
    pub frames_processed: usize,
}

impl EngineChecksum {
    pub fn sha256_hex(&self) -> String {
        bytes_to_hex(&self.sha256)
    }
}

pub fn wrap_phase(phase_rad: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut wrapped = (phase_rad + PI).rem_euclid(two_pi) - PI;
    if wrapped == -PI && phase_rad > 0.0 {
        wrapped = PI;
    }
    wrapped
}

pub fn find_spectral_peaks(magnitudes: &[f64], threshold_ratio: f64) -> Vec<usize> {
    if magnitudes.len() < 3 {
        return Vec::new();
    }
    let mut max_mag = 0.0_f64;
    for mag in magnitudes {
        if *mag > max_mag {
            max_mag = *mag;
        }
    }
    if max_mag <= 0.0 {
        return Vec::new();
    }
    let threshold = max_mag * threshold_ratio;
    let mut peaks = Vec::new();
    for k in 1..(magnitudes.len() - 1) {
        let cur = magnitudes[k];
        if cur >= threshold && cur >= magnitudes[k - 1] && cur > magnitudes[k + 1] {
            peaks.push(k);
        }
    }
    peaks
}

fn assign_nearest_peak(bin_index: usize, peaks: &[usize]) -> Option<usize> {
    let mut best_peak: Option<usize> = None;
    let mut best_dist = usize::MAX;
    for peak in peaks {
        let dist = bin_index.abs_diff(*peak);
        if dist < best_dist {
            best_dist = dist;
            best_peak = Some(*peak);
        }
    }
    best_peak
}

pub fn canonicalize_f64_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0_f64.to_bits()
    } else if value.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        value.to_bits()
    }
}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= *byte as u64;
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

#[derive(Debug, Clone)]
pub struct Sha256Hasher {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

impl Default for Sha256Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256Hasher {
    pub fn new() -> Self {
        Self {
            state: SHA256_INITIAL,
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        let mut offset = 0usize;
        if self.buffer_len > 0 {
            let need = 64 - self.buffer_len;
            let take = need.min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            offset += take;
            if self.buffer_len == 64 {
                let block = self.buffer;
                self.compress_block(&block);
                self.buffer_len = 0;
            }
        }
        while offset + 64 <= data.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[offset..offset + 64]);
            self.compress_block(&block);
            offset += 64;
        }
        if offset < data.len() {
            let remain = data.len() - offset;
            self.buffer[..remain].copy_from_slice(&data[offset..]);
            self.buffer_len = remain;
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;
        if self.buffer_len > 56 {
            for b in &mut self.buffer[self.buffer_len..64] {
                *b = 0;
            }
            let block = self.buffer;
            self.compress_block(&block);
            self.buffer_len = 0;
        }
        for b in &mut self.buffer[self.buffer_len..56] {
            *b = 0;
        }
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let final_block = self.buffer;
        self.compress_block(&final_block);
        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress_block(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let start = i * 4;
            w[i] = u32::from_be_bytes([
                block[start],
                block[start + 1],
                block[start + 2],
                block[start + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];
        let mut e = self.state[4];
        let mut f = self.state[5];
        let mut g = self.state[6];
        let mut h = self.state[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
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
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256Hasher::new();
    hasher.update(data);
    hasher.finalize()
}

pub fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    bytes_to_hex(&sha256_bytes(data))
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseVocoderEngine {
    config: PhaseVocoderConfig,
    state: EngineState,
    scheduler: FrameScheduler,
    bins: BTreeMap<usize, BinPhaseState>,
    frames_processed: usize,
    last_frame_fnv1a: u64,
}

impl PhaseVocoderEngine {
    pub fn new(config: PhaseVocoderConfig) -> Result<Self, PhaseVocoderError> {
        config.validate()?;
        let scheduler = FrameScheduler::new(&config)?;
        let bins = Self::init_bins(config.num_bins()?);
        Ok(Self {
            config,
            state: EngineState::Configured,
            scheduler,
            bins,
            frames_processed: 0,
            last_frame_fnv1a: FNV1A_OFFSET_BASIS,
        })
    }

    pub fn idle() -> Self {
        let config = PhaseVocoderConfig::default();
        let mapping = HopMapping {
            window_size: config.window.window_size,
            analysis_hop: config.analysis_hop,
            stretch_ratio: config.stretch_ratio,
            synthesis_hop_f64: (config.analysis_hop as f64) * config.stretch_ratio,
            synthesis_hop: config.analysis_hop,
            hop_residual: 0.0,
            effective_ratio: config.stretch_ratio,
            overlap_percent: 75.0,
        };
        let scheduler = FrameScheduler {
            mapping,
            next_frame_index: 0,
            next_analysis_start: 0,
            next_synthesis_start_f64: 0.0,
            last_synthesis_start_rounded: 0,
        };
        Self {
            config,
            state: EngineState::Idle,
            scheduler,
            bins: BTreeMap::new(),
            frames_processed: 0,
            last_frame_fnv1a: FNV1A_OFFSET_BASIS,
        }
    }

    fn init_bins(num_bins: usize) -> BTreeMap<usize, BinPhaseState> {
        let mut bins = BTreeMap::new();
        for k in 0..num_bins {
            bins.insert(
                k,
                BinPhaseState {
                    bin_index: k,
                    last_analysis_phase: 0.0,
                    last_synthesis_phase: 0.0,
                    instantaneous_freq_rad: 0.0,
                    locked_to_peak: None,
                },
            );
        }
        bins
    }

    pub fn config(&self) -> PhaseVocoderConfig {
        self.config
    }

    pub fn state(&self) -> EngineState {
        self.state
    }

    pub fn scheduler(&self) -> &FrameScheduler {
        &self.scheduler
    }

    pub fn bins(&self) -> &BTreeMap<usize, BinPhaseState> {
        &self.bins
    }

    pub fn frames_processed(&self) -> usize {
        self.frames_processed
    }

    pub fn last_frame_fnv1a(&self) -> u64 {
        self.last_frame_fnv1a
    }

    pub fn configure(&mut self, config: PhaseVocoderConfig) -> Result<(), PhaseVocoderError> {
        config.validate()?;
        let mapping = config.hop_mapping()?;
        let window_changed = config.window.window_size != self.config.window.window_size;
        self.config = config;
        self.scheduler.update_mapping(mapping);
        if window_changed || self.bins.is_empty() {
            self.bins = Self::init_bins(config.num_bins()?);
            self.scheduler.reset();
            self.frames_processed = 0;
            self.last_frame_fnv1a = FNV1A_OFFSET_BASIS;
        }
        self.state = EngineState::Configured;
        Ok(())
    }

    pub fn reset_phase_state(&mut self) -> Result<(), PhaseVocoderError> {
        let num_bins = self.config.num_bins()?;
        self.bins = Self::init_bins(num_bins);
        self.scheduler.reset();
        self.frames_processed = 0;
        self.last_frame_fnv1a = FNV1A_OFFSET_BASIS;
        self.state = EngineState::Configured;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<EngineChecksum, PhaseVocoderError> {
        if self.state == EngineState::Idle || self.state == EngineState::Faulted {
            return Err(PhaseVocoderError::InvalidStateTransition {
                from: self.state,
                action: "冲刷引擎状态",
            });
        }
        self.state = EngineState::Flushed;
        Ok(self.compute_checksum())
    }

    pub fn expected_bin_advance(&self, bin_index: usize) -> f64 {
        let n = self.config.window.window_size as f64;
        let ha = self.config.analysis_hop as f64;
        2.0 * PI * (bin_index as f64) * ha / n
    }

    pub fn process_frame(
        &mut self,
        magnitudes: &[f64],
        phases: &[f64],
    ) -> Result<ProcessedSpectrumFrame, PhaseVocoderError> {
        if self.state == EngineState::Idle || self.state == EngineState::Faulted {
            return Err(PhaseVocoderError::InvalidStateTransition {
                from: self.state,
                action: "处理频谱帧",
            });
        }
        let expected_bins = self.config.num_bins()?;
        if magnitudes.len() != expected_bins {
            return Err(PhaseVocoderError::SpectrumLengthMismatch {
                expected: expected_bins,
                actual: magnitudes.len(),
            });
        }
        if phases.len() != expected_bins {
            return Err(PhaseVocoderError::SpectrumLengthMismatch {
                expected: expected_bins,
                actual: phases.len(),
            });
        }
        for (idx, mag) in magnitudes.iter().enumerate() {
            if !mag.is_finite() {
                return Err(PhaseVocoderError::NonFiniteValue {
                    context: "幅度谱",
                    index: idx,
                });
            }
            if *mag < 0.0 {
                return Err(PhaseVocoderError::NegativeMagnitude {
                    index: idx,
                    value: *mag,
                });
            }
        }
        for (idx, phase) in phases.iter().enumerate() {
            if !phase.is_finite() {
                return Err(PhaseVocoderError::NonFiniteValue {
                    context: "相位谱",
                    index: idx,
                });
            }
        }

        let schedule = self.scheduler.next_frame()?;
        let ha = self.config.analysis_hop as f64;
        let hs = self.scheduler.mapping().synthesis_hop_f64;
        let peaks = find_spectral_peaks(magnitudes, self.config.peak_threshold_ratio);
        let is_first_frame = self.frames_processed == 0;

        let mut synthesis_phases = vec![0.0_f64; expected_bins];
        let mut instantaneous_freqs = vec![0.0_f64; expected_bins];
        let mut locked_peak_map = BTreeMap::new();
        let mut prev_analysis = vec![0.0_f64; expected_bins];
        let mut prev_synthesis = vec![0.0_f64; expected_bins];

        for k in 0..expected_bins {
            if let Some(bin_state) = self.bins.get(&k) {
                prev_analysis[k] = bin_state.last_analysis_phase;
                prev_synthesis[k] = bin_state.last_synthesis_phase;
            }
        }

        for k in 0..expected_bins {
            let expected_adv = self.expected_bin_advance(k);
            let omega_bin = expected_adv / ha;
            let inst_freq = if is_first_frame {
                omega_bin
            } else {
                let delta = wrap_phase(phases[k] - prev_analysis[k] - expected_adv);
                omega_bin + delta / ha
            };
            instantaneous_freqs[k] = inst_freq;
            synthesis_phases[k] = if is_first_frame {
                wrap_phase(phases[k])
            } else {
                wrap_phase(prev_synthesis[k] + inst_freq * hs)
            };
        }

        match self.config.phase_lock_mode {
            PhaseLockMode::Disabled => {}
            PhaseLockMode::IdentityLock => {
                for k in 0..expected_bins {
                    if let Some(peak_bin) = assign_nearest_peak(k, &peaks) {
                        locked_peak_map.insert(k, peak_bin);
                        if k != peak_bin {
                            let rot = wrap_phase(synthesis_phases[peak_bin] - phases[peak_bin]);
                            synthesis_phases[k] = wrap_phase(phases[k] + rot);
                        }
                    }
                }
            }
            PhaseLockMode::ScaledIdentityLock => {
                let ratio = self.config.stretch_ratio;
                for k in 0..expected_bins {
                    if let Some(peak_bin) = assign_nearest_peak(k, &peaks) {
                        locked_peak_map.insert(k, peak_bin);
                        if k != peak_bin {
                            let diff = wrap_phase(phases[k] - phases[peak_bin]);
                            synthesis_phases[k] =
                                wrap_phase(synthesis_phases[peak_bin] + diff * ratio);
                        }
                    }
                }
            }
        }

        let mut frame_fnv = FNV1A_OFFSET_BASIS;
        fnv1a_update(&mut frame_fnv, &schedule.frame_index.to_le_bytes());
        fnv1a_update(
            &mut frame_fnv,
            &schedule.analysis_start_sample.to_le_bytes(),
        );
        fnv1a_update(
            &mut frame_fnv,
            &canonicalize_f64_bits(schedule.synthesis_start_f64).to_le_bytes(),
        );
        for k in 0..expected_bins {
            let locked = locked_peak_map.get(&k).copied();
            self.bins.insert(
                k,
                BinPhaseState {
                    bin_index: k,
                    last_analysis_phase: phases[k],
                    last_synthesis_phase: synthesis_phases[k],
                    instantaneous_freq_rad: instantaneous_freqs[k],
                    locked_to_peak: locked,
                },
            );
            fnv1a_update(
                &mut frame_fnv,
                &canonicalize_f64_bits(magnitudes[k]).to_le_bytes(),
            );
            fnv1a_update(
                &mut frame_fnv,
                &canonicalize_f64_bits(synthesis_phases[k]).to_le_bytes(),
            );
            fnv1a_update(
                &mut frame_fnv,
                &canonicalize_f64_bits(instantaneous_freqs[k]).to_le_bytes(),
            );
        }

        self.frames_processed =
            self.frames_processed
                .checked_add(1)
                .ok_or(PhaseVocoderError::Overflow {
                    context: "已处理帧计数递增",
                })?;
        self.last_frame_fnv1a = frame_fnv;
        self.state = EngineState::Processing;

        Ok(ProcessedSpectrumFrame {
            frame_index: schedule.frame_index,
            schedule,
            magnitudes: magnitudes.to_vec(),
            synthesis_phases,
            instantaneous_freqs,
            peak_bins: peaks,
            locked_peak_map,
            frame_fnv1a_64: frame_fnv,
        })
    }

    pub fn compute_checksum(&self) -> EngineChecksum {
        let mut fnv = FNV1A_OFFSET_BASIS;
        let mut sha = Sha256Hasher::new();

        let feed = |bytes: &[u8], f: &mut u64, s: &mut Sha256Hasher| {
            fnv1a_update(f, bytes);
            s.update(bytes);
        };

        feed(
            &self.config.sample_rate_hz.to_le_bytes(),
            &mut fnv,
            &mut sha,
        );
        feed(&[self.config.window.window_type.code()], &mut fnv, &mut sha);
        feed(
            &self.config.window.window_size.to_le_bytes(),
            &mut fnv,
            &mut sha,
        );
        feed(&[u8::from(self.config.window.periodic)], &mut fnv, &mut sha);
        feed(
            &[u8::from(self.config.window.normalize_cola)],
            &mut fnv,
            &mut sha,
        );
        feed(&self.config.analysis_hop.to_le_bytes(), &mut fnv, &mut sha);
        feed(
            &canonicalize_f64_bits(self.config.stretch_ratio).to_le_bytes(),
            &mut fnv,
            &mut sha,
        );
        feed(&[self.config.phase_lock_mode.code()], &mut fnv, &mut sha);
        feed(
            &canonicalize_f64_bits(self.config.peak_threshold_ratio).to_le_bytes(),
            &mut fnv,
            &mut sha,
        );
        feed(&[self.state.code()], &mut fnv, &mut sha);
        feed(&self.frames_processed.to_le_bytes(), &mut fnv, &mut sha);
        feed(&self.last_frame_fnv1a.to_le_bytes(), &mut fnv, &mut sha);
        feed(&self.bins.len().to_le_bytes(), &mut fnv, &mut sha);

        for (bin_idx, bin_state) in &self.bins {
            feed(&bin_idx.to_le_bytes(), &mut fnv, &mut sha);
            feed(
                &canonicalize_f64_bits(bin_state.last_analysis_phase).to_le_bytes(),
                &mut fnv,
                &mut sha,
            );
            feed(
                &canonicalize_f64_bits(bin_state.last_synthesis_phase).to_le_bytes(),
                &mut fnv,
                &mut sha,
            );
            feed(
                &canonicalize_f64_bits(bin_state.instantaneous_freq_rad).to_le_bytes(),
                &mut fnv,
                &mut sha,
            );
            match bin_state.locked_to_peak {
                Some(peak) => {
                    feed(&[1], &mut fnv, &mut sha);
                    feed(&peak.to_le_bytes(), &mut fnv, &mut sha);
                }
                None => feed(&[0], &mut fnv, &mut sha),
            }
        }

        EngineChecksum {
            fnv1a_64: fnv,
            sha256: sha.finalize(),
            frames_processed: self.frames_processed,
        }
    }

    pub fn apply_raw_command(
        &mut self,
        command: &EngineCommand,
    ) -> Result<(EngineCommand, &'static str), PhaseVocoderError> {
        let prev = self.config;
        match command {
            EngineCommand::SetWindowConfig(window) => {
                let mut next = prev;
                next.window = *window;
                self.configure(next)?;
                Ok((
                    EngineCommand::SetWindowConfig(prev.window),
                    "更新窗函数配置",
                ))
            }
            EngineCommand::SetStretchRatio(ratio) => {
                let mut next = prev;
                next.stretch_ratio = *ratio;
                self.configure(next)?;
                Ok((
                    EngineCommand::SetStretchRatio(prev.stretch_ratio),
                    "更新时间伸缩比",
                ))
            }
            EngineCommand::SetAnalysisHop(hop) => {
                let mut next = prev;
                next.analysis_hop = *hop;
                self.configure(next)?;
                Ok((
                    EngineCommand::SetAnalysisHop(prev.analysis_hop),
                    "更新分析帧步长",
                ))
            }
            EngineCommand::SetPhaseLockMode(mode) => {
                let mut next = prev;
                next.phase_lock_mode = *mode;
                self.configure(next)?;
                Ok((
                    EngineCommand::SetPhaseLockMode(prev.phase_lock_mode),
                    "更新相位锁定模式",
                ))
            }
            EngineCommand::SetFullConfig(config) => {
                self.configure(*config)?;
                Ok((EngineCommand::SetFullConfig(prev), "应用完整引擎配置"))
            }
            EngineCommand::ResetPhaseState => {
                self.reset_phase_state()?;
                Ok((EngineCommand::SetFullConfig(prev), "重置相位状态机"))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngineCommand {
    SetWindowConfig(WindowConfig),
    SetStretchRatio(f64),
    SetAnalysisHop(usize),
    SetPhaseLockMode(PhaseLockMode),
    SetFullConfig(PhaseVocoderConfig),
    ResetPhaseState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandRecord {
    pub command_id: u64,
    pub description: &'static str,
    pub forward: EngineCommand,
    pub inverse: EngineCommand,
    pub before_fnv1a: u64,
    pub after_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandHistory {
    undo_stack: Vec<CommandRecord>,
    redo_stack: Vec<CommandRecord>,
    max_depth: usize,
    next_command_id: u64,
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: DEFAULT_HISTORY_DEPTH,
            next_command_id: 1,
        }
    }
}

impl CommandHistory {
    pub fn with_max_depth(max_depth: usize) -> Result<Self, PhaseVocoderError> {
        if max_depth == 0 {
            return Err(PhaseVocoderError::InvalidHistoryDepth { depth: max_depth });
        }
        Ok(Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth,
            next_command_id: 1,
        })
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn apply(
        &mut self,
        engine: &mut PhaseVocoderEngine,
        command: EngineCommand,
    ) -> Result<CommandRecord, PhaseVocoderError> {
        let before = engine.compute_checksum().fnv1a_64;
        let (inverse, description) = engine.apply_raw_command(&command)?;
        let after = engine.compute_checksum().fnv1a_64;
        let record = CommandRecord {
            command_id: self.next_command_id,
            description,
            forward: command,
            inverse,
            before_fnv1a: before,
            after_fnv1a: after,
        };
        self.next_command_id = self.next_command_id.wrapping_add(1);
        if self.undo_stack.len() == self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        engine: &mut PhaseVocoderEngine,
    ) -> Result<CommandRecord, PhaseVocoderError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(PhaseVocoderError::EmptyUndoStack)?;
        engine.apply_raw_command(&record.inverse)?;
        self.redo_stack.push(record.clone());
        Ok(record)
    }

    pub fn redo(
        &mut self,
        engine: &mut PhaseVocoderEngine,
    ) -> Result<CommandRecord, PhaseVocoderError> {
        let record = self
            .redo_stack
            .pop()
            .ok_or(PhaseVocoderError::EmptyRedoStack)?;
        engine.apply_raw_command(&record.forward)?;
        self.undo_stack.push(record.clone());
        Ok(record)
    }
}

#[cfg(test)]
mod tests;
