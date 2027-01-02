use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_DURATION_MS: f64 = 2_000.0;
const MAX_CHANNELS: usize = 16;
const MAX_ALLPASS_STAGES: usize = 16;
const MAX_ENERGY_TOLERANCE_DB: f64 = 12.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const EPSILON_ENERGY: f64 = 1.0e-18;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum VelvetDecorrelationError {
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidKernelDurationMs { duration_ms: f64 },
    InvalidPulseDensity { pulses_per_sec: f64 },
    InvalidGridInterval { grid_samples: usize },
    InvalidChannelCount { channel_count: usize },
    InvalidCoherenceTarget { coherence: f64 },
    InvalidBlendFactor { blend: f64 },
    InvalidAllpassGain { gain: f64 },
    InvalidAllpassDelay { delay_samples: usize },
    InvalidAllpassStageCount { stage_count: usize },
    InvalidEnergyTolerance { tolerance_db: f64 },
    NonFiniteSampleInput { field: &'static str },
    EmptyKernel,
    MismatchedKernelChannels { required: usize, actual: usize },
    MismatchedSignalLength { left_len: usize, right_len: usize },
    ZeroSignalEnergy,
    EmptyStageList,
    DuplicateStageIndex { stage_index: usize },
    DuplicateChannelIndex { channel_index: usize },
    EmptyKernelList,
}

impl VelvetDecorrelationError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "采样率超出有效范围，需在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidKernelDurationMs { .. } => {
                "丝绒噪声卷积核时长非法，需为有限正数且不超过 2000 毫秒"
            }
            Self::InvalidPulseDensity { .. } => "脉冲密度非法，需为有限正数且不超过采样率的一半",
            Self::InvalidGridInterval { .. } => "网格采样间隔必须大于或等于 1",
            Self::InvalidChannelCount { .. } => "通道数量超出有效范围，需在 1 至 16 之间",
            Self::InvalidCoherenceTarget { .. } => "目标双耳相干度非法，需在 -1.0 至 1.0 之间",
            Self::InvalidBlendFactor { .. } => "去相关干湿混合系数非法，需在 0.0 至 1.0 之间",
            Self::InvalidAllpassGain { .. } => "全通扩散器反馈增益非法，绝对值必须严格小于 1.0",
            Self::InvalidAllpassDelay { .. } => "全通扩散器延迟采样数必须大于或等于 1",
            Self::InvalidAllpassStageCount { .. } => {
                "全通扩散器级联阶数超出有效范围，需在 1 至 16 之间"
            }
            Self::InvalidEnergyTolerance { .. } => {
                "能量守恒容差非法，需为有限正数且不超过 12.0 分贝"
            }
            Self::NonFiniteSampleInput { .. } => "输入数值包含非法非有限值（NaN 或无穷大）",
            Self::EmptyKernel => "丝绒噪声稀疏卷积核不包含任何有效脉冲",
            Self::MismatchedKernelChannels { .. } => "卷积核通道数与预期配置不一致",
            Self::MismatchedSignalLength { .. } => "左右声道信号长度不一致，无法计算双耳相干度",
            Self::ZeroSignalEnergy => "信号能量为零，无法执行归一化或相干度评估",
            Self::EmptyStageList => "全通扩散器级联阶段列表不能为空",
            Self::DuplicateStageIndex { .. } => "全通扩散器级联阶段索引重复",
            Self::DuplicateChannelIndex { .. } => "通道索引重复",
            Self::EmptyKernelList => "待评估的卷积核集合为空",
        }
    }
}

impl core::fmt::Display for VelvetDecorrelationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for VelvetDecorrelationError {}

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD || value == 0.0 {
        0.0
    } else {
        value
    }
}

fn require_finite(value: f64, field: &'static str) -> Result<f64, VelvetDecorrelationError> {
    if !value.is_finite() {
        return Err(VelvetDecorrelationError::NonFiniteSampleInput { field });
    }
    Ok(sanitize_f64(value))
}

#[derive(Debug, Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) / ((1u64 << 53) as f64)
    }

    fn next_sign(&mut self) -> f64 {
        if (self.next_u64() & 1) == 0 {
            1.0
        } else {
            -1.0
        }
    }
}

pub fn fnv1a_hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn derive_channel_seed(base_seed: u64, channel_index: usize) -> u64 {
    let mut mix =
        SplitMix64::new(base_seed ^ (channel_index as u64).wrapping_mul(0x517c_c1b7_2722_0a95));
    mix.next_u64()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelvetSequenceKind {
    Original,
    AdditiveRandom,
    Extended,
    DarkVelvet,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelvetPulse {
    pub sample_index: usize,
    pub amplitude: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelvetNoiseConfig {
    pub sample_rate_hz: u32,
    pub duration_ms: f64,
    pub pulses_per_sec: f64,
    pub sequence_kind: VelvetSequenceKind,
    pub seed: u64,
    pub normalize_unit_energy: bool,
}

impl VelvetNoiseConfig {
    pub fn validate(&self) -> Result<(), VelvetDecorrelationError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(VelvetDecorrelationError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.duration_ms.is_finite()
            || self.duration_ms <= 0.0
            || self.duration_ms > MAX_DURATION_MS
        {
            return Err(VelvetDecorrelationError::InvalidKernelDurationMs {
                duration_ms: self.duration_ms,
            });
        }
        let max_density = (self.sample_rate_hz as f64) * 0.5;
        if !self.pulses_per_sec.is_finite()
            || self.pulses_per_sec <= 0.0
            || self.pulses_per_sec > max_density
        {
            return Err(VelvetDecorrelationError::InvalidPulseDensity {
                pulses_per_sec: self.pulses_per_sec,
            });
        }
        Ok(())
    }

    pub fn total_samples(&self) -> Result<usize, VelvetDecorrelationError> {
        self.validate()?;
        let count = ((self.sample_rate_hz as f64) * self.duration_ms / 1_000.0).round();
        Ok(count.max(1.0) as usize)
    }

    pub fn grid_interval_samples(&self) -> Result<f64, VelvetDecorrelationError> {
        self.validate()?;
        let grid = (self.sample_rate_hz as f64) / self.pulses_per_sec;
        if grid < 1.0 {
            return Err(VelvetDecorrelationError::InvalidGridInterval {
                grid_samples: grid as usize,
            });
        }
        Ok(grid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyConservationReport {
    pub measured_energy: f64,
    pub reference_energy: f64,
    pub deviation_db: f64,
    pub tolerance_db: f64,
    pub conserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelvetSparseKernel {
    pub channel_index: usize,
    pub sample_rate_hz: u32,
    pub total_samples: usize,
    pub grid_interval_samples: f64,
    pub pulses: Vec<VelvetPulse>,
    pub energy_l2_sq: f64,
    pub fingerprint: u64,
}

impl VelvetSparseKernel {
    pub fn pulse_count(&self) -> usize {
        self.pulses.len()
    }

    pub fn sparsity_ratio(&self) -> f64 {
        if self.total_samples == 0 {
            return 0.0;
        }
        let zeros = self.total_samples.saturating_sub(self.pulses.len());
        (zeros as f64) / (self.total_samples as f64)
    }

    pub fn recompute_energy_l2_sq(&self) -> f64 {
        let mut sum = 0.0;
        for pulse in &self.pulses {
            sum += pulse.amplitude * pulse.amplitude;
        }
        sanitize_f64(sum)
    }

    pub fn normalize_to_unit_energy(&mut self) -> Result<(), VelvetDecorrelationError> {
        if self.pulses.is_empty() {
            return Err(VelvetDecorrelationError::EmptyKernel);
        }
        let energy = self.recompute_energy_l2_sq();
        if energy <= EPSILON_ENERGY {
            return Err(VelvetDecorrelationError::ZeroSignalEnergy);
        }
        let scale = 1.0 / energy.sqrt();
        for pulse in &mut self.pulses {
            pulse.amplitude = sanitize_f64(pulse.amplitude * scale);
        }
        self.energy_l2_sq = self.recompute_energy_l2_sq();
        self.fingerprint = compute_kernel_fingerprint(self);
        Ok(())
    }

    pub fn to_dense_ir(&self) -> Vec<f64> {
        let mut ir = vec![0.0; self.total_samples];
        for pulse in &self.pulses {
            if let Some(slot) = ir.get_mut(pulse.sample_index) {
                *slot = sanitize_f64(*slot + pulse.amplitude);
            }
        }
        ir
    }

    pub fn convolve_signal(&self, input: &[f64]) -> Result<Vec<f64>, VelvetDecorrelationError> {
        if self.pulses.is_empty() {
            return Err(VelvetDecorrelationError::EmptyKernel);
        }
        for sample in input {
            let _ = require_finite(*sample, "input")?;
        }
        if input.is_empty() {
            return Ok(Vec::new());
        }
        let out_len = input.len() + self.total_samples.saturating_sub(1);
        let mut output = vec![0.0; out_len];
        for (i, sample) in input.iter().enumerate() {
            let x = sanitize_f64(*sample);
            if x == 0.0 {
                continue;
            }
            for pulse in &self.pulses {
                let dst = i + pulse.sample_index;
                if let Some(slot) = output.get_mut(dst) {
                    *slot = sanitize_f64(*slot + x * pulse.amplitude);
                }
            }
        }
        Ok(output)
    }

    pub fn verify_energy_conservation(
        &self,
        tolerance_db: f64,
    ) -> Result<EnergyConservationReport, VelvetDecorrelationError> {
        validate_energy_tolerance(tolerance_db)?;
        let measured = self.recompute_energy_l2_sq();
        if measured <= EPSILON_ENERGY {
            return Err(VelvetDecorrelationError::ZeroSignalEnergy);
        }
        let reference = 1.0;
        let deviation_db = 10.0 * (measured / reference).log10();
        let conserved = deviation_db.abs() <= tolerance_db;
        Ok(EnergyConservationReport {
            measured_energy: measured,
            reference_energy: reference,
            deviation_db: sanitize_f64(deviation_db),
            tolerance_db,
            conserved,
        })
    }
}

fn validate_energy_tolerance(tolerance_db: f64) -> Result<(), VelvetDecorrelationError> {
    if !tolerance_db.is_finite() || tolerance_db <= 0.0 || tolerance_db > MAX_ENERGY_TOLERANCE_DB {
        return Err(VelvetDecorrelationError::InvalidEnergyTolerance { tolerance_db });
    }
    Ok(())
}

fn compute_kernel_fingerprint(kernel: &VelvetSparseKernel) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in kernel.channel_index.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in kernel.sample_rate_hz.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in kernel.total_samples.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for pulse in &kernel.pulses {
        for byte in pulse.sample_index.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in pulse.amplitude.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

pub fn build_velvet_sparse_kernel(
    config: &VelvetNoiseConfig,
    channel_index: usize,
) -> Result<VelvetSparseKernel, VelvetDecorrelationError> {
    let total_samples = config.total_samples()?;
    let grid = config.grid_interval_samples()?;
    let mut rng = SplitMix64::new(derive_channel_seed(config.seed, channel_index));

    let num_intervals = ((total_samples as f64) / grid).floor() as usize;
    let effective_intervals = num_intervals.max(1);
    let mut occupied = BTreeSet::new();
    let mut pulses = Vec::with_capacity(effective_intervals);

    for m in 0..effective_intervals {
        let base_pos = (m as f64) * grid;
        let offset = match config.sequence_kind {
            VelvetSequenceKind::Original => rng.next_unit_f64() * (grid - 1.0).max(0.0),
            VelvetSequenceKind::AdditiveRandom => {
                let jitter = (rng.next_unit_f64() - 0.5) * grid * 0.5;
                (rng.next_unit_f64() * grid + jitter).clamp(0.0, grid - 1.0)
            }
            VelvetSequenceKind::Extended => {
                let phase = (rng.next_unit_f64() * 0.85 + 0.075) * grid;
                phase.clamp(0.0, grid - 1.0)
            }
            VelvetSequenceKind::DarkVelvet => {
                let weighted = rng.next_unit_f64() * rng.next_unit_f64();
                weighted * (grid - 1.0).max(0.0)
            }
        };
        let mut idx = (base_pos + offset).round() as usize;
        if idx >= total_samples {
            idx = total_samples - 1;
        }
        while occupied.contains(&idx) && idx + 1 < total_samples {
            idx += 1;
        }
        if occupied.contains(&idx) {
            continue;
        }
        occupied.insert(idx);

        let sign = rng.next_sign();
        let amplitude = match config.sequence_kind {
            VelvetSequenceKind::DarkVelvet => {
                let taper = 1.0 - 0.35 * ((idx as f64) / (total_samples.max(1) as f64));
                sign * taper
            }
            _ => sign,
        };
        pulses.push(VelvetPulse {
            sample_index: idx,
            amplitude: sanitize_f64(amplitude),
        });
    }

    pulses.sort_by_key(|p| p.sample_index);
    if pulses.is_empty() {
        return Err(VelvetDecorrelationError::EmptyKernel);
    }

    let mut kernel = VelvetSparseKernel {
        channel_index,
        sample_rate_hz: config.sample_rate_hz,
        total_samples,
        grid_interval_samples: grid,
        pulses,
        energy_l2_sq: 0.0,
        fingerprint: 0,
    };
    kernel.energy_l2_sq = kernel.recompute_energy_l2_sq();
    if config.normalize_unit_energy {
        kernel.normalize_to_unit_energy()?;
    } else {
        kernel.fingerprint = compute_kernel_fingerprint(&kernel);
    }
    Ok(kernel)
}

pub fn build_multichannel_velvet_bank(
    config: &VelvetNoiseConfig,
    channel_count: usize,
) -> Result<BTreeMap<usize, VelvetSparseKernel>, VelvetDecorrelationError> {
    if channel_count == 0 || channel_count > MAX_CHANNELS {
        return Err(VelvetDecorrelationError::InvalidChannelCount { channel_count });
    }
    let mut bank = BTreeMap::new();
    for ch in 0..channel_count {
        let kernel = build_velvet_sparse_kernel(config, ch)?;
        bank.insert(ch, kernel);
    }
    Ok(bank)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllpassStageConfig {
    pub stage_index: usize,
    pub delay_samples: usize,
    pub feedback_gain: f64,
}

impl AllpassStageConfig {
    pub fn validate(&self) -> Result<(), VelvetDecorrelationError> {
        if self.delay_samples == 0 {
            return Err(VelvetDecorrelationError::InvalidAllpassDelay {
                delay_samples: self.delay_samples,
            });
        }
        if !self.feedback_gain.is_finite() || self.feedback_gain.abs() >= 1.0 {
            return Err(VelvetDecorrelationError::InvalidAllpassGain {
                gain: self.feedback_gain,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllpassDiffuserCascade {
    pub stages: BTreeMap<usize, AllpassStageConfig>,
}

impl AllpassDiffuserCascade {
    pub fn new(stages: Vec<AllpassStageConfig>) -> Result<Self, VelvetDecorrelationError> {
        if stages.is_empty() {
            return Err(VelvetDecorrelationError::EmptyStageList);
        }
        if stages.len() > MAX_ALLPASS_STAGES {
            return Err(VelvetDecorrelationError::InvalidAllpassStageCount {
                stage_count: stages.len(),
            });
        }
        let mut map = BTreeMap::new();
        for stage in stages {
            stage.validate()?;
            if map.contains_key(&stage.stage_index) {
                return Err(VelvetDecorrelationError::DuplicateStageIndex {
                    stage_index: stage.stage_index,
                });
            }
            map.insert(stage.stage_index, stage);
        }
        Ok(Self { stages: map })
    }

    pub fn default_decorrelation_cascade(
        sample_rate_hz: u32,
        channel_index: usize,
        stage_count: usize,
        base_gain: f64,
    ) -> Result<Self, VelvetDecorrelationError> {
        if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(VelvetDecorrelationError::InvalidSampleRate { sample_rate_hz });
        }
        if stage_count == 0 || stage_count > MAX_ALLPASS_STAGES {
            return Err(VelvetDecorrelationError::InvalidAllpassStageCount { stage_count });
        }
        if !base_gain.is_finite() || base_gain.abs() >= 1.0 {
            return Err(VelvetDecorrelationError::InvalidAllpassGain { gain: base_gain });
        }
        let base_primes: [usize; 16] = [
            17, 29, 43, 59, 73, 89, 107, 131, 151, 179, 199, 227, 251, 281, 311, 347,
        ];
        let rate_scale = (sample_rate_hz as f64) / 48_000.0;
        let mut stages = Vec::with_capacity(stage_count);
        for i in 0..stage_count {
            let prime = base_primes[i];
            let channel_offset = (channel_index * 7 + i * 3) % 19;
            let delay = (((prime + channel_offset) as f64) * rate_scale).round() as usize;
            let polarity = if (i + channel_index) % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            let gain = sanitize_f64(base_gain * polarity);
            stages.push(AllpassStageConfig {
                stage_index: i,
                delay_samples: delay.max(1),
                feedback_gain: gain,
            });
        }
        Self::new(stages)
    }

    pub fn process_buffer(&self, input: &[f64]) -> Result<Vec<f64>, VelvetDecorrelationError> {
        for sample in input {
            let _ = require_finite(*sample, "input")?;
        }
        let mut current = input.to_vec();
        for stage in self.stages.values() {
            stage.validate()?;
            let delay = stage.delay_samples;
            let g = stage.feedback_gain;
            let mut buffer = vec![0.0; delay];
            let mut write_idx = 0usize;
            for sample in &mut current {
                let x = sanitize_f64(*sample);
                let delayed = buffer[write_idx];
                let v = sanitize_f64(x - g * delayed);
                let y = sanitize_f64(g * v + delayed);
                buffer[write_idx] = v;
                write_idx += 1;
                if write_idx == delay {
                    write_idx = 0;
                }
                *sample = y;
            }
        }
        Ok(current)
    }

    pub fn impulse_response(&self, length: usize) -> Result<Vec<f64>, VelvetDecorrelationError> {
        if length == 0 {
            return Ok(Vec::new());
        }
        let mut impulse = vec![0.0; length];
        impulse[0] = 1.0;
        self.process_buffer(&impulse)
    }

    pub fn energy_gain_db(&self, ir_length: usize) -> Result<f64, VelvetDecorrelationError> {
        let ir = self.impulse_response(ir_length)?;
        let energy = compute_signal_energy(&ir)?;
        if energy <= EPSILON_ENERGY {
            return Err(VelvetDecorrelationError::ZeroSignalEnergy);
        }
        Ok(sanitize_f64(10.0 * energy.log10()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoherenceEvaluation {
    pub left_energy: f64,
    pub right_energy: f64,
    pub cross_correlation: f64,
    pub abs_coherence: f64,
    pub energy_balance_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoherenceControlLaw {
    pub target_coherence: f64,
    pub dry_gain: f64,
    pub wet_gain: f64,
    pub wet_right_polarity: f64,
    pub energy_sum_sq: f64,
}

pub fn compute_signal_energy(signal: &[f64]) -> Result<f64, VelvetDecorrelationError> {
    let mut sum = 0.0;
    for sample in signal {
        let v = require_finite(*sample, "signal")?;
        sum += v * v;
    }
    Ok(sanitize_f64(sum))
}

pub fn compute_binaural_coherence(
    left: &[f64],
    right: &[f64],
) -> Result<CoherenceEvaluation, VelvetDecorrelationError> {
    if left.len() != right.len() {
        return Err(VelvetDecorrelationError::MismatchedSignalLength {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    let mut left_energy = 0.0;
    let mut right_energy = 0.0;
    let mut cross = 0.0;
    for (l_raw, r_raw) in left.iter().zip(right.iter()) {
        let l = require_finite(*l_raw, "left")?;
        let r = require_finite(*r_raw, "right")?;
        left_energy += l * l;
        right_energy += r * r;
        cross += l * r;
    }
    left_energy = sanitize_f64(left_energy);
    right_energy = sanitize_f64(right_energy);
    if left_energy <= EPSILON_ENERGY || right_energy <= EPSILON_ENERGY {
        return Err(VelvetDecorrelationError::ZeroSignalEnergy);
    }
    let denom = (left_energy * right_energy).sqrt();
    let rho = (cross / denom).clamp(-1.0, 1.0);
    let balance_db = 10.0 * (left_energy / right_energy).log10();
    Ok(CoherenceEvaluation {
        left_energy,
        right_energy,
        cross_correlation: sanitize_f64(rho),
        abs_coherence: sanitize_f64(rho.abs()),
        energy_balance_db: sanitize_f64(balance_db),
    })
}

pub fn solve_coherence_blend_gains(
    target_coherence: f64,
) -> Result<CoherenceControlLaw, VelvetDecorrelationError> {
    if !target_coherence.is_finite() || !(-1.0..=1.0).contains(&target_coherence) {
        return Err(VelvetDecorrelationError::InvalidCoherenceTarget {
            coherence: target_coherence,
        });
    }
    let mag = target_coherence.abs();
    let dry_gain = mag.sqrt();
    let wet_gain = (1.0 - mag).max(0.0).sqrt();
    let wet_right_polarity = if target_coherence < 0.0 { -1.0 } else { 1.0 };
    let energy_sum_sq = sanitize_f64(dry_gain * dry_gain + wet_gain * wet_gain);
    Ok(CoherenceControlLaw {
        target_coherence: sanitize_f64(target_coherence),
        dry_gain: sanitize_f64(dry_gain),
        wet_gain: sanitize_f64(wet_gain),
        wet_right_polarity,
        energy_sum_sq,
    })
}

pub fn apply_stereo_decorrelation_mix(
    dry_left: &[f64],
    dry_right: &[f64],
    wet_left: &[f64],
    wet_right: &[f64],
    target_coherence: f64,
) -> Result<(Vec<f64>, Vec<f64>), VelvetDecorrelationError> {
    if dry_left.len() != dry_right.len()
        || wet_left.len() != wet_right.len()
        || dry_left.len() != wet_left.len()
    {
        return Err(VelvetDecorrelationError::MismatchedSignalLength {
            left_len: dry_left.len(),
            right_len: dry_right.len(),
        });
    }
    let law = solve_coherence_blend_gains(target_coherence)?;
    let dry_r_sign = if target_coherence < 0.0 { -1.0 } else { 1.0 };
    let mut out_left = Vec::with_capacity(dry_left.len());
    let mut out_right = Vec::with_capacity(dry_right.len());
    for i in 0..dry_left.len() {
        let dl = require_finite(dry_left[i], "dry_left")?;
        let dr = require_finite(dry_right[i], "dry_right")?;
        let wl = require_finite(wet_left[i], "wet_left")?;
        let wr = require_finite(wet_right[i], "wet_right")?;
        let l = sanitize_f64(law.dry_gain * dl + law.wet_gain * wl);
        let r = sanitize_f64(
            law.dry_gain * dry_r_sign * dr + law.wet_gain * law.wet_right_polarity * wr,
        );
        out_left.push(l);
        out_right.push(r);
    }
    Ok((out_left, out_right))
}

pub fn evaluate_multichannel_coherence_matrix(
    signals: &BTreeMap<usize, Vec<f64>>,
) -> Result<BTreeMap<(usize, usize), f64>, VelvetDecorrelationError> {
    if signals.is_empty() {
        return Err(VelvetDecorrelationError::EmptyKernelList);
    }
    let mut matrix = BTreeMap::new();
    for (&ch_a, sig_a) in signals {
        for (&ch_b, sig_b) in signals {
            let eval = compute_binaural_coherence(sig_a, sig_b)?;
            matrix.insert((ch_a, ch_b), eval.cross_correlation);
        }
    }
    Ok(matrix)
}

pub fn evaluate_bank_energy_conservation(
    bank: &BTreeMap<usize, VelvetSparseKernel>,
    tolerance_db: f64,
) -> Result<BTreeMap<usize, EnergyConservationReport>, VelvetDecorrelationError> {
    if bank.is_empty() {
        return Err(VelvetDecorrelationError::EmptyKernelList);
    }
    validate_energy_tolerance(tolerance_db)?;
    let mut reports = BTreeMap::new();
    for (&ch, kernel) in bank {
        let report = kernel.verify_energy_conservation(tolerance_db)?;
        reports.insert(ch, report);
    }
    Ok(reports)
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecorrelationSpecReport {
    pub channel_count: usize,
    pub pulse_counts: BTreeMap<usize, usize>,
    pub sparsity_ratios: BTreeMap<usize, f64>,
    pub energy_reports: BTreeMap<usize, EnergyConservationReport>,
    pub pairwise_coherence: BTreeMap<(usize, usize), f64>,
    pub max_abs_off_diagonal_coherence: f64,
    pub all_energies_conserved: bool,
}

pub fn build_decorrelation_spec_report(
    config: &VelvetNoiseConfig,
    channel_count: usize,
    tolerance_db: f64,
) -> Result<DecorrelationSpecReport, VelvetDecorrelationError> {
    let bank = build_multichannel_velvet_bank(config, channel_count)?;
    let energy_reports = evaluate_bank_energy_conservation(&bank, tolerance_db)?;
    let mut pulse_counts = BTreeMap::new();
    let mut sparsity_ratios = BTreeMap::new();
    let mut dense_signals = BTreeMap::new();
    let mut all_conserved = true;

    for (&ch, kernel) in &bank {
        pulse_counts.insert(ch, kernel.pulse_count());
        sparsity_ratios.insert(ch, kernel.sparsity_ratio());
        dense_signals.insert(ch, kernel.to_dense_ir());
        if let Some(report) = energy_reports.get(&ch)
            && !report.conserved
        {
            all_conserved = false;
        }
    }

    let pairwise_coherence = evaluate_multichannel_coherence_matrix(&dense_signals)?;
    let mut max_off_diag = 0.0f64;
    for (&(ch_a, ch_b), &rho) in &pairwise_coherence {
        if ch_a != ch_b {
            let abs_rho = rho.abs();
            if abs_rho > max_off_diag {
                max_off_diag = abs_rho;
            }
        }
    }

    Ok(DecorrelationSpecReport {
        channel_count,
        pulse_counts,
        sparsity_ratios,
        energy_reports,
        pairwise_coherence,
        max_abs_off_diagonal_coherence: sanitize_f64(max_off_diag),
        all_energies_conserved: all_conserved,
    })
}

#[cfg(test)]
mod tests;
