use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_HOST_BUFFER_FRAMES: usize = 32;
const MAX_HOST_BUFFER_FRAMES: usize = 4_096;
const MIN_IR_LENGTH_FRAMES: usize = 1;
const MAX_IR_DURATION_SECONDS: usize = 60;
const MIN_CHANNELS: usize = 1;
const MAX_CHANNELS: usize = 64;
const MIN_PARTITION_BLOCK_FRAMES: usize = 32;
const MAX_PARTITION_BLOCK_FRAMES: usize = 65_536;
const MIN_THREADS: usize = 1;
const MAX_THREADS: usize = 64;
const DEFAULT_GFLOPS_PER_CORE: f64 = 12.0;
const DEFAULT_BYTES_PER_COMPLEX_SAMPLE: usize = 8;
const BYTES_PER_REAL_SAMPLE: usize = 4;
const TIME_DOMAIN_FLOPS_PER_TAP: f64 = 2.0;
const FFT_RADIX2_COST_FACTOR: f64 = 5.0;
const COMPLEX_MAC_FLOPS: f64 = 8.0;
const MAX_TIME_DOMAIN_HEAD_FRAMES: usize = 512;
const HEAD_CPU_WARN_RATIO: f64 = 0.70;
const MEMORY_WARN_RATIO: f64 = 0.85;
const OPTIMAL_CPU_RATIO: f64 = 0.45;
const OPTIMAL_MEMORY_RATIO: f64 = 0.65;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const MILLIS_PER_SECOND: f64 = 1_000.0;
const MAX_PLAN_SEGMENTS: usize = 64;
const MAX_ALLOWED_PARTITIONS: usize = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionStrategy {
    Uniform,
    GardnerPowerOfTwo,
    LowLatencyHybrid,
}

impl PartitionStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Uniform => "均匀分块",
            Self::GardnerPowerOfTwo => "非均匀倍增分块",
            Self::LowLatencyHybrid => "低延迟混合分块",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionTierKind {
    TimeDomainHead,
    FrequencyDomainHead,
    FrequencyDomainMid,
    FrequencyDomainTail,
}

impl PartitionTierKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TimeDomainHead => "时域直卷积头部",
            Self::FrequencyDomainHead => "频域小块头部",
            Self::FrequencyDomainMid => "频域中块过渡层",
            Self::FrequencyDomainTail => "频域大块尾音层",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanDiagnosticLevel {
    Optimal,
    Balanced,
    Constrained,
    OverBudget,
}

impl PlanDiagnosticLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optimal => "充裕",
            Self::Balanced => "均衡",
            Self::Constrained => "紧张",
            Self::OverBudget => "超出预算",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartitionPlanConfig {
    pub sample_rate_hz: u32,
    pub host_buffer_frames: usize,
    pub ir_length_frames: usize,
    pub ir_channels: usize,
    pub max_head_latency_frames: usize,
    pub max_partition_size_frames: usize,
    pub max_total_memory_bytes: usize,
    pub cpu_budget_us_per_host_block: f64,
    pub strategy: PartitionStrategy,
    pub threads_available: usize,
}

impl PartitionPlanConfig {
    pub fn standard_studio(ir_length_frames: usize) -> Self {
        Self {
            sample_rate_hz: 48_000,
            host_buffer_frames: 128,
            ir_length_frames,
            ir_channels: 2,
            max_head_latency_frames: 256,
            max_partition_size_frames: 8_192,
            max_total_memory_bytes: 64 * 1_024 * 1_024,
            cpu_budget_us_per_host_block: 1_200.0,
            strategy: PartitionStrategy::GardnerPowerOfTwo,
            threads_available: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CostModel {
    pub estimated_gflops_per_core: f64,
    pub bytes_per_complex_sample: usize,
}

impl CostModel {
    pub fn default_studio() -> Self {
        Self {
            estimated_gflops_per_core: DEFAULT_GFLOPS_PER_CORE,
            bytes_per_complex_sample: DEFAULT_BYTES_PER_COMPLEX_SAMPLE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartitionSegment {
    pub tier_index: usize,
    pub kind: PartitionTierKind,
    pub start_frame: usize,
    pub end_frame: usize,
    pub block_size_frames: usize,
    pub fft_size_frames: usize,
    pub partition_count: usize,
    pub algorithmic_latency_frames: usize,
    pub deadline_frames: usize,
    pub assigned_thread: usize,
    pub estimated_memory_bytes: usize,
    pub estimated_cost_flops_per_frame: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyBudgetReport {
    pub algorithmic_latency_frames: usize,
    pub algorithmic_latency_ms: f64,
    pub effective_total_latency_frames: usize,
    pub effective_total_latency_ms: f64,
    pub zero_latency_achieved: bool,
    pub within_head_budget: bool,
    pub within_memory_budget: bool,
    pub within_cpu_budget: bool,
    pub head_cpu_load_ratio: f64,
    pub tail_cpu_load_ratio: f64,
    pub memory_usage_ratio: f64,
    pub peak_memory_bytes: usize,
    pub ir_coverage_frames: usize,
    pub recommended_pdc_frames: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartitionPlan {
    pub strategy: PartitionStrategy,
    pub sample_rate_hz: u32,
    pub host_buffer_frames: usize,
    pub ir_length_frames: usize,
    pub ir_channels: usize,
    pub segments: Vec<PartitionSegment>,
    pub total_partitions: usize,
    pub total_fft_bins: usize,
    pub latency_report: LatencyBudgetReport,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuScheduleSummary {
    pub partitions_per_thread: BTreeMap<usize, usize>,
    pub flops_per_frame_by_thread: BTreeMap<usize, f64>,
    pub audio_thread_flops_per_frame: f64,
    pub background_thread_flops_per_frame: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrategyComparison {
    pub uniform_total_partitions: usize,
    pub nonuniform_total_partitions: usize,
    pub uniform_flops_per_frame: f64,
    pub nonuniform_flops_per_frame: f64,
    pub flops_savings_ratio: f64,
    pub memory_ratio: f64,
    pub uniform_latency_frames: usize,
    pub nonuniform_latency_frames: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartitionPlanError {
    InvalidSampleRate { value: u32 },
    InvalidHostBuffer { value: usize },
    HostBufferNotPowerOfTwo { value: usize },
    InvalidIrLength { value: usize, max: usize },
    InvalidChannelCount { value: usize },
    InvalidMaxPartitionSize { value: usize },
    MaxPartitionNotPowerOfTwo { value: usize },
    MaxPartitionSmallerThanHost { max_partition: usize, host: usize },
    InvalidMemoryBudget { value: usize },
    InvalidCpuBudget,
    InvalidThreadCount { value: usize },
    InvalidCostModel,
    TooManyPartitions { count: usize, limit: usize },
    TooManySegments { count: usize, limit: usize },
    ArithmeticOverflow { context: &'static str },
    InvariantViolation { detail: String },
}

impl fmt::Display for PartitionPlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => write!(
                f,
                "采样率 {value} 赫兹超出允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
            ),
            Self::InvalidHostBuffer { value } => write!(
                f,
                "宿主缓冲区大小 {value} 帧超出允许范围（{MIN_HOST_BUFFER_FRAMES}..={MAX_HOST_BUFFER_FRAMES}）"
            ),
            Self::HostBufferNotPowerOfTwo { value } => {
                write!(f, "宿主缓冲区大小 {value} 帧必须为 2 的整数次幂")
            }
            Self::InvalidIrLength { value, max } => write!(
                f,
                "脉冲响应长度 {value} 帧超出允许范围（{MIN_IR_LENGTH_FRAMES}..={max}）"
            ),
            Self::InvalidChannelCount { value } => write!(
                f,
                "声道数量 {value} 超出允许范围（{MIN_CHANNELS}..={MAX_CHANNELS}）"
            ),
            Self::InvalidMaxPartitionSize { value } => write!(
                f,
                "最大分块长度 {value} 帧超出允许范围（{MIN_PARTITION_BLOCK_FRAMES}..={MAX_PARTITION_BLOCK_FRAMES}）"
            ),
            Self::MaxPartitionNotPowerOfTwo { value } => {
                write!(f, "最大分块长度 {value} 帧必须为 2 的整数次幂")
            }
            Self::MaxPartitionSmallerThanHost {
                max_partition,
                host,
            } => write!(
                f,
                "最大分块长度 {max_partition} 帧不能小于宿主缓冲区大小 {host} 帧"
            ),
            Self::InvalidMemoryBudget { value } => {
                write!(f, "内存预算 {value} 字节必须大于 0")
            }
            Self::InvalidCpuBudget => write!(f, "处理器时间预算必须为有限正数"),
            Self::InvalidThreadCount { value } => write!(
                f,
                "可用工作线程数 {value} 超出允许范围（{MIN_THREADS}..={MAX_THREADS}）"
            ),
            Self::InvalidCostModel => write!(
                f,
                "算力代价模型参数非法，要求有限正算力与有效复数采样字节数"
            ),
            Self::TooManyPartitions { count, limit } => {
                write!(f, "总分块数量 {count} 超过安全上限 {limit}")
            }
            Self::TooManySegments { count, limit } => {
                write!(f, "分级层数 {count} 超过安全上限 {limit}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算过程发生整数溢出：{context}")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "分块计划不变量校验失败：{detail}")
            }
        }
    }
}

impl Error for PartitionPlanError {}

fn is_valid_power_of_two(value: usize) -> bool {
    value > 0 && value.is_power_of_two()
}

fn checked_mul(lhs: usize, rhs: usize, context: &'static str) -> Result<usize, PartitionPlanError> {
    lhs.checked_mul(rhs)
        .ok_or(PartitionPlanError::ArithmeticOverflow { context })
}

fn checked_add(lhs: usize, rhs: usize, context: &'static str) -> Result<usize, PartitionPlanError> {
    lhs.checked_add(rhs)
        .ok_or(PartitionPlanError::ArithmeticOverflow { context })
}

fn div_ceil(numerator: usize, denominator: usize) -> usize {
    if denominator == 0 {
        return 0;
    }
    let q = numerator / denominator;
    if numerator % denominator == 0 {
        q
    } else {
        q.saturating_add(1)
    }
}

pub fn validate_config(config: &PartitionPlanConfig) -> Result<(), PartitionPlanError> {
    if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(PartitionPlanError::InvalidSampleRate {
            value: config.sample_rate_hz,
        });
    }
    if config.host_buffer_frames < MIN_HOST_BUFFER_FRAMES
        || config.host_buffer_frames > MAX_HOST_BUFFER_FRAMES
    {
        return Err(PartitionPlanError::InvalidHostBuffer {
            value: config.host_buffer_frames,
        });
    }
    if !is_valid_power_of_two(config.host_buffer_frames) {
        return Err(PartitionPlanError::HostBufferNotPowerOfTwo {
            value: config.host_buffer_frames,
        });
    }
    let max_ir = checked_mul(
        config.sample_rate_hz as usize,
        MAX_IR_DURATION_SECONDS,
        "脉冲响应最大长度",
    )?;
    if config.ir_length_frames < MIN_IR_LENGTH_FRAMES || config.ir_length_frames > max_ir {
        return Err(PartitionPlanError::InvalidIrLength {
            value: config.ir_length_frames,
            max: max_ir,
        });
    }
    if config.ir_channels < MIN_CHANNELS || config.ir_channels > MAX_CHANNELS {
        return Err(PartitionPlanError::InvalidChannelCount {
            value: config.ir_channels,
        });
    }
    if config.max_partition_size_frames < MIN_PARTITION_BLOCK_FRAMES
        || config.max_partition_size_frames > MAX_PARTITION_BLOCK_FRAMES
    {
        return Err(PartitionPlanError::InvalidMaxPartitionSize {
            value: config.max_partition_size_frames,
        });
    }
    if !is_valid_power_of_two(config.max_partition_size_frames) {
        return Err(PartitionPlanError::MaxPartitionNotPowerOfTwo {
            value: config.max_partition_size_frames,
        });
    }
    if config.max_partition_size_frames < config.host_buffer_frames {
        return Err(PartitionPlanError::MaxPartitionSmallerThanHost {
            max_partition: config.max_partition_size_frames,
            host: config.host_buffer_frames,
        });
    }
    if config.max_total_memory_bytes == 0 {
        return Err(PartitionPlanError::InvalidMemoryBudget {
            value: config.max_total_memory_bytes,
        });
    }
    if !config.cpu_budget_us_per_host_block.is_finite()
        || config.cpu_budget_us_per_host_block <= 0.0
    {
        return Err(PartitionPlanError::InvalidCpuBudget);
    }
    if config.threads_available < MIN_THREADS || config.threads_available > MAX_THREADS {
        return Err(PartitionPlanError::InvalidThreadCount {
            value: config.threads_available,
        });
    }
    Ok(())
}

fn validate_cost_model(cost_model: &CostModel) -> Result<(), PartitionPlanError> {
    if !cost_model.estimated_gflops_per_core.is_finite()
        || cost_model.estimated_gflops_per_core <= 0.0
    {
        return Err(PartitionPlanError::InvalidCostModel);
    }
    if cost_model.bytes_per_complex_sample < 4 || cost_model.bytes_per_complex_sample > 32 {
        return Err(PartitionPlanError::InvalidCostModel);
    }
    Ok(())
}

fn estimate_fft_tier_memory_bytes(
    fft_size: usize,
    partition_count: usize,
    channels: usize,
    bytes_per_complex_sample: usize,
) -> Result<usize, PartitionPlanError> {
    let bins = fft_size / 2 + 1;
    let ir_spectra = checked_mul(bins, partition_count, "脉冲响应频谱块内存")?;
    let ir_spectra_bytes = checked_mul(ir_spectra, bytes_per_complex_sample, "脉冲响应频谱字节数")?;
    let fdl_bytes = checked_mul(ir_spectra, bytes_per_complex_sample, "频域延迟线字节数")?;
    let scratch_bins = checked_mul(bins, 2, "暂存频谱缓冲")?;
    let scratch_bytes = checked_mul(scratch_bins, bytes_per_complex_sample, "暂存频谱字节数")?;
    let time_bytes = checked_mul(fft_size, BYTES_PER_REAL_SAMPLE * 2, "重叠保存时域缓冲")?;
    let per_channel = checked_add(
        checked_add(ir_spectra_bytes, fdl_bytes, "频域存储累计")?,
        checked_add(scratch_bytes, time_bytes, "暂存缓冲累计")?,
        "单声道内存累计",
    )?;
    checked_mul(per_channel, channels, "多声道频域内存总计")
}

fn estimate_fft_flops_per_frame(block_size: usize, partition_count: usize, channels: usize) -> f64 {
    let fft_size = (block_size as f64) * 2.0;
    let log2_n = fft_size.log2().max(1.0);
    let fft_cost_per_block = 2.0 * FFT_RADIX2_COST_FACTOR * fft_size * log2_n;
    let bins = fft_size * 0.5 + 1.0;
    let mac_cost_per_block = (partition_count as f64) * bins * COMPLEX_MAC_FLOPS;
    let per_channel = (fft_cost_per_block + mac_cost_per_block) / (block_size as f64);
    per_channel * (channels as f64)
}

fn classify_tier_kind(
    start_frame: usize,
    block_size: usize,
    host_buffer_frames: usize,
    is_time_domain: bool,
) -> PartitionTierKind {
    if is_time_domain {
        return PartitionTierKind::TimeDomainHead;
    }
    if start_frame == 0 || block_size <= host_buffer_frames {
        PartitionTierKind::FrequencyDomainHead
    } else if block_size <= host_buffer_frames.saturating_mul(4) {
        PartitionTierKind::FrequencyDomainMid
    } else {
        PartitionTierKind::FrequencyDomainTail
    }
}

fn assign_thread(kind: PartitionTierKind, tier_index: usize, threads_available: usize) -> usize {
    if threads_available <= 1 {
        return 0;
    }
    match kind {
        PartitionTierKind::TimeDomainHead | PartitionTierKind::FrequencyDomainHead => 0,
        PartitionTierKind::FrequencyDomainMid => 1,
        PartitionTierKind::FrequencyDomainTail => {
            let worker_pool = threads_available - 1;
            1 + (tier_index % worker_pool)
        }
    }
}

fn build_uniform_segments(
    config: &PartitionPlanConfig,
    cost_model: &CostModel,
) -> Result<Vec<PartitionSegment>, PartitionPlanError> {
    let block_size = config.host_buffer_frames;
    let fft_size = checked_mul(block_size, 2, "均匀分块 FFT 长度")?;
    let partition_count = div_ceil(config.ir_length_frames, block_size);
    if partition_count > MAX_ALLOWED_PARTITIONS {
        return Err(PartitionPlanError::TooManyPartitions {
            count: partition_count,
            limit: MAX_ALLOWED_PARTITIONS,
        });
    }
    let end_frame = checked_mul(partition_count, block_size, "均匀分块覆盖帧数")?;
    let memory = estimate_fft_tier_memory_bytes(
        fft_size,
        partition_count,
        config.ir_channels,
        cost_model.bytes_per_complex_sample,
    )?;
    let flops = estimate_fft_flops_per_frame(block_size, partition_count, config.ir_channels);
    let latency = if block_size <= config.host_buffer_frames {
        0
    } else {
        block_size - config.host_buffer_frames
    };
    Ok(vec![PartitionSegment {
        tier_index: 0,
        kind: PartitionTierKind::FrequencyDomainHead,
        start_frame: 0,
        end_frame,
        block_size_frames: block_size,
        fft_size_frames: fft_size,
        partition_count,
        algorithmic_latency_frames: latency,
        deadline_frames: block_size,
        assigned_thread: 0,
        estimated_memory_bytes: memory,
        estimated_cost_flops_per_frame: flops,
    }])
}

fn build_nonuniform_segments(
    config: &PartitionPlanConfig,
    cost_model: &CostModel,
    use_time_domain_head: bool,
) -> Result<Vec<PartitionSegment>, PartitionPlanError> {
    let mut segments = Vec::new();
    let mut cursor = 0usize;
    let mut tier_index = 0usize;
    let mut total_partitions = 0usize;

    if use_time_domain_head {
        let head_len = config
            .host_buffer_frames
            .min(MAX_TIME_DOMAIN_HEAD_FRAMES)
            .min(config.ir_length_frames);
        let mem_per_ch = checked_mul(head_len, BYTES_PER_REAL_SAMPLE * 2, "时域头部缓冲")?;
        let head_mem = checked_mul(mem_per_ch, config.ir_channels, "多声道时域头部缓冲")?;
        let head_flops =
            (head_len as f64) * TIME_DOMAIN_FLOPS_PER_TAP * (config.ir_channels as f64);
        segments.push(PartitionSegment {
            tier_index,
            kind: PartitionTierKind::TimeDomainHead,
            start_frame: 0,
            end_frame: head_len,
            block_size_frames: head_len,
            fft_size_frames: 0,
            partition_count: 1,
            algorithmic_latency_frames: 0,
            deadline_frames: head_len,
            assigned_thread: 0,
            estimated_memory_bytes: head_mem,
            estimated_cost_flops_per_frame: head_flops,
        });
        cursor = head_len;
        tier_index = tier_index.saturating_add(1);
        total_partitions = total_partitions.saturating_add(1);
    }

    let mut current_block = config.host_buffer_frames;
    while cursor < config.ir_length_frames {
        if segments.len() >= MAX_PLAN_SEGMENTS {
            return Err(PartitionPlanError::TooManySegments {
                count: segments.len().saturating_add(1),
                limit: MAX_PLAN_SEGMENTS,
            });
        }
        let remaining = config.ir_length_frames - cursor;
        let is_max_block = current_block >= config.max_partition_size_frames;
        let count = if is_max_block {
            div_ceil(remaining, current_block)
        } else {
            let needed = div_ceil(remaining, current_block);
            2usize.min(needed)
        };
        let span = checked_mul(count, current_block, "分层覆盖帧数")?;
        let end_frame = checked_add(cursor, span, "分层结束位置")?;
        let fft_size = checked_mul(current_block, 2, "分层 FFT 长度")?;
        let kind = classify_tier_kind(cursor, current_block, config.host_buffer_frames, false);
        let thread = assign_thread(kind, tier_index, config.threads_available);
        let memory = estimate_fft_tier_memory_bytes(
            fft_size,
            count,
            config.ir_channels,
            cost_model.bytes_per_complex_sample,
        )?;
        let flops = estimate_fft_flops_per_frame(current_block, count, config.ir_channels);
        let latency = if cursor == 0 && current_block > config.host_buffer_frames {
            current_block - config.host_buffer_frames
        } else {
            0
        };
        let deadline = if cursor == 0 { current_block } else { cursor };

        total_partitions = checked_add(total_partitions, count, "累计分块数量")?;
        if total_partitions > MAX_ALLOWED_PARTITIONS {
            return Err(PartitionPlanError::TooManyPartitions {
                count: total_partitions,
                limit: MAX_ALLOWED_PARTITIONS,
            });
        }

        segments.push(PartitionSegment {
            tier_index,
            kind,
            start_frame: cursor,
            end_frame,
            block_size_frames: current_block,
            fft_size_frames: fft_size,
            partition_count: count,
            algorithmic_latency_frames: latency,
            deadline_frames: deadline,
            assigned_thread: thread,
            estimated_memory_bytes: memory,
            estimated_cost_flops_per_frame: flops,
        });

        cursor = end_frame;
        tier_index = tier_index.saturating_add(1);
        if !is_max_block {
            current_block = current_block
                .saturating_mul(2)
                .min(config.max_partition_size_frames);
        }
    }

    Ok(segments)
}

pub fn build_partition_plan(
    config: &PartitionPlanConfig,
) -> Result<PartitionPlan, PartitionPlanError> {
    build_partition_plan_with_cost(config, &CostModel::default_studio())
}

pub fn build_partition_plan_with_cost(
    config: &PartitionPlanConfig,
    cost_model: &CostModel,
) -> Result<PartitionPlan, PartitionPlanError> {
    validate_config(config)?;
    validate_cost_model(cost_model)?;

    let segments = match config.strategy {
        PartitionStrategy::Uniform => build_uniform_segments(config, cost_model)?,
        PartitionStrategy::GardnerPowerOfTwo => {
            build_nonuniform_segments(config, cost_model, false)?
        }
        PartitionStrategy::LowLatencyHybrid => build_nonuniform_segments(config, cost_model, true)?,
    };

    let mut total_partitions = 0usize;
    let mut total_fft_bins = 0usize;
    let mut peak_memory_bytes = 0usize;
    let mut head_flops_per_frame = 0.0f64;
    let mut tail_flops_per_frame = 0.0f64;
    let mut algorithmic_latency_frames = 0usize;
    let mut ir_coverage_frames = 0usize;

    for seg in &segments {
        total_partitions = checked_add(total_partitions, seg.partition_count, "汇总分块数")?;
        if seg.fft_size_frames > 0 {
            let bins = seg.fft_size_frames / 2 + 1;
            total_fft_bins = checked_add(
                total_fft_bins,
                checked_mul(bins, seg.partition_count, "汇总频点数")?,
                "累计频点数",
            )?;
        }
        peak_memory_bytes = checked_add(
            peak_memory_bytes,
            seg.estimated_memory_bytes,
            "汇总内存占用",
        )?;
        if seg.assigned_thread == 0 {
            head_flops_per_frame += seg.estimated_cost_flops_per_frame;
        } else {
            tail_flops_per_frame += seg.estimated_cost_flops_per_frame;
        }
        if seg.algorithmic_latency_frames > algorithmic_latency_frames {
            algorithmic_latency_frames = seg.algorithmic_latency_frames;
        }
        if seg.end_frame > ir_coverage_frames {
            ir_coverage_frames = seg.end_frame;
        }
    }

    let flops_per_us = cost_model.estimated_gflops_per_core * 1_000.0;
    let budget_flops_per_block = config.cpu_budget_us_per_host_block * flops_per_us;
    let host_frames_f64 = config.host_buffer_frames as f64;
    let head_block_flops = head_flops_per_frame * host_frames_f64;
    let tail_block_flops = tail_flops_per_frame * host_frames_f64;
    let head_cpu_load_ratio = head_block_flops / budget_flops_per_block;
    let bg_threads = config.threads_available.saturating_sub(1).max(1) as f64;
    let tail_cpu_load_ratio = tail_block_flops / (budget_flops_per_block * bg_threads);
    let memory_usage_ratio = (peak_memory_bytes as f64) / (config.max_total_memory_bytes as f64);

    let sr_f64 = config.sample_rate_hz as f64;
    let algorithmic_latency_ms = (algorithmic_latency_frames as f64) * MILLIS_PER_SECOND / sr_f64;
    let effective_total_latency_frames = checked_add(
        config.host_buffer_frames,
        algorithmic_latency_frames,
        "总等效延迟帧数",
    )?;
    let effective_total_latency_ms =
        (effective_total_latency_frames as f64) * MILLIS_PER_SECOND / sr_f64;

    let zero_latency_achieved = algorithmic_latency_frames == 0;
    let within_head_budget = algorithmic_latency_frames <= config.max_head_latency_frames;
    let within_memory_budget = peak_memory_bytes <= config.max_total_memory_bytes;
    let within_cpu_budget = head_cpu_load_ratio <= 1.0 && tail_cpu_load_ratio <= 1.0;

    let mut warnings = Vec::new();
    if !within_head_budget {
        warnings.push(format!(
            "算法延迟 {algorithmic_latency_frames} 帧超过头部延迟预算上限 {} 帧",
            config.max_head_latency_frames
        ));
    }
    if !within_memory_budget {
        warnings.push(format!(
            "峰值内存占用 {peak_memory_bytes} 字节超过内存预算上限 {} 字节",
            config.max_total_memory_bytes
        ));
    } else if memory_usage_ratio > MEMORY_WARN_RATIO {
        warnings.push(format!(
            "峰值内存占用 {peak_memory_bytes} 字节接近预算上限（占比超过 85%）"
        ));
    }
    if !within_cpu_budget {
        warnings.push("估算处理器负载超出时间预算，可能引发音频回调欠载".to_string());
    } else if head_cpu_load_ratio > HEAD_CPU_WARN_RATIO {
        warnings.push(
            "音频主线程负载偏高（超过预算 70%），建议增大宿主缓冲区或启用低延迟混合分块"
                .to_string(),
        );
    }
    let host_block_us = host_frames_f64 * MICROS_PER_SECOND / sr_f64;
    if config.cpu_budget_us_per_host_block > host_block_us {
        warnings.push(format!(
            "设定的处理器时间预算 {:.1} 微秒大于单个宿主块周期 {:.1} 微秒",
            config.cpu_budget_us_per_host_block, host_block_us
        ));
    }

    let plan = PartitionPlan {
        strategy: config.strategy,
        sample_rate_hz: config.sample_rate_hz,
        host_buffer_frames: config.host_buffer_frames,
        ir_length_frames: config.ir_length_frames,
        ir_channels: config.ir_channels,
        segments,
        total_partitions,
        total_fft_bins,
        latency_report: LatencyBudgetReport {
            algorithmic_latency_frames,
            algorithmic_latency_ms,
            effective_total_latency_frames,
            effective_total_latency_ms,
            zero_latency_achieved,
            within_head_budget,
            within_memory_budget,
            within_cpu_budget,
            head_cpu_load_ratio,
            tail_cpu_load_ratio,
            memory_usage_ratio,
            peak_memory_bytes,
            ir_coverage_frames,
            recommended_pdc_frames: algorithmic_latency_frames,
        },
        warnings,
    };

    validate_plan_invariants(&plan)?;
    Ok(plan)
}

pub fn validate_plan_invariants(plan: &PartitionPlan) -> Result<(), PartitionPlanError> {
    if plan.segments.is_empty() {
        return Err(PartitionPlanError::InvariantViolation {
            detail: "分级层列表不能为空".to_string(),
        });
    }
    let mut expected_start = 0usize;
    let mut prev_block = 0usize;
    let mut sum_partitions = 0usize;
    let mut sum_memory = 0usize;
    let mut seen_fd = false;

    for (idx, seg) in plan.segments.iter().enumerate() {
        if seg.tier_index != idx {
            return Err(PartitionPlanError::InvariantViolation {
                detail: format!("第 {idx} 层索引 {} 与位置不一致", seg.tier_index),
            });
        }
        if seg.start_frame != expected_start {
            return Err(PartitionPlanError::InvariantViolation {
                detail: format!(
                    "第 {idx} 层起始帧 {} 与前层结束帧 {expected_start} 不连续",
                    seg.start_frame
                ),
            });
        }
        if seg.end_frame <= seg.start_frame {
            return Err(PartitionPlanError::InvariantViolation {
                detail: format!("第 {idx} 层结束帧必须大于起始帧"),
            });
        }
        if seg.partition_count == 0 {
            return Err(PartitionPlanError::InvariantViolation {
                detail: format!("第 {idx} 层分块数量不能为 0"),
            });
        }
        if seg.kind == PartitionTierKind::TimeDomainHead {
            if seg.fft_size_frames != 0 {
                return Err(PartitionPlanError::InvariantViolation {
                    detail: format!("第 {idx} 层为时域头部，FFT 长度必须为 0"),
                });
            }
        } else {
            if !is_valid_power_of_two(seg.block_size_frames) {
                return Err(PartitionPlanError::InvariantViolation {
                    detail: format!(
                        "第 {idx} 层频域块长度 {} 不是 2 的整数次幂",
                        seg.block_size_frames
                    ),
                });
            }
            let expected_fft = checked_mul(seg.block_size_frames, 2, "不变量 FFT 长度")?;
            if seg.fft_size_frames != expected_fft {
                return Err(PartitionPlanError::InvariantViolation {
                    detail: format!(
                        "第 {idx} 层 FFT 长度 {} 不等于块长的 2 倍（{expected_fft}）",
                        seg.fft_size_frames
                    ),
                });
            }
            if seen_fd && seg.block_size_frames < prev_block {
                return Err(PartitionPlanError::InvariantViolation {
                    detail: format!(
                        "第 {idx} 层频域块长度 {} 小于上一层 {prev_block}，违反单调非递减约束",
                        seg.block_size_frames
                    ),
                });
            }
            seen_fd = true;
            prev_block = seg.block_size_frames;
        }
        if !seg.estimated_cost_flops_per_frame.is_finite()
            || seg.estimated_cost_flops_per_frame < 0.0
        {
            return Err(PartitionPlanError::InvariantViolation {
                detail: format!("第 {idx} 层算力估算值非法"),
            });
        }
        expected_start = seg.end_frame;
        sum_partitions = checked_add(sum_partitions, seg.partition_count, "不变量分块汇总")?;
        sum_memory = checked_add(sum_memory, seg.estimated_memory_bytes, "不变量内存汇总")?;
    }

    if expected_start < plan.ir_length_frames {
        return Err(PartitionPlanError::InvariantViolation {
            detail: format!(
                "总覆盖帧数 {expected_start} 小于脉冲响应长度 {}",
                plan.ir_length_frames
            ),
        });
    }
    if sum_partitions != plan.total_partitions {
        return Err(PartitionPlanError::InvariantViolation {
            detail: format!(
                "汇总分块数 {sum_partitions} 与记录值 {} 不一致",
                plan.total_partitions
            ),
        });
    }
    if sum_memory != plan.latency_report.peak_memory_bytes {
        return Err(PartitionPlanError::InvariantViolation {
            detail: format!(
                "汇总内存 {sum_memory} 与报告值 {} 不一致",
                plan.latency_report.peak_memory_bytes
            ),
        });
    }
    if !plan.latency_report.head_cpu_load_ratio.is_finite()
        || !plan.latency_report.tail_cpu_load_ratio.is_finite()
        || !plan.latency_report.memory_usage_ratio.is_finite()
    {
        return Err(PartitionPlanError::InvariantViolation {
            detail: "预算负载比例出现非有限数值".to_string(),
        });
    }
    Ok(())
}

pub fn classify_plan_health(plan: &PartitionPlan) -> PlanDiagnosticLevel {
    let report = &plan.latency_report;
    if !report.within_head_budget || !report.within_memory_budget || !report.within_cpu_budget {
        return PlanDiagnosticLevel::OverBudget;
    }
    if report.head_cpu_load_ratio > HEAD_CPU_WARN_RATIO || !plan.warnings.is_empty() {
        return PlanDiagnosticLevel::Constrained;
    }
    if report.head_cpu_load_ratio <= OPTIMAL_CPU_RATIO
        && report.tail_cpu_load_ratio <= OPTIMAL_CPU_RATIO
        && report.memory_usage_ratio <= OPTIMAL_MEMORY_RATIO
    {
        return PlanDiagnosticLevel::Optimal;
    }
    PlanDiagnosticLevel::Balanced
}

pub fn summarize_thread_schedule(plan: &PartitionPlan) -> CpuScheduleSummary {
    let mut partitions_per_thread = BTreeMap::new();
    let mut flops_per_frame_by_thread = BTreeMap::new();
    let mut audio_thread_flops_per_frame = 0.0f64;
    let mut background_thread_flops_per_frame = 0.0f64;

    for seg in &plan.segments {
        let count_entry = partitions_per_thread
            .entry(seg.assigned_thread)
            .or_insert(0usize);
        *count_entry = count_entry.saturating_add(seg.partition_count);
        let flops_entry = flops_per_frame_by_thread
            .entry(seg.assigned_thread)
            .or_insert(0.0);
        *flops_entry += seg.estimated_cost_flops_per_frame;
        if seg.assigned_thread == 0 {
            audio_thread_flops_per_frame += seg.estimated_cost_flops_per_frame;
        } else {
            background_thread_flops_per_frame += seg.estimated_cost_flops_per_frame;
        }
    }

    CpuScheduleSummary {
        partitions_per_thread,
        flops_per_frame_by_thread,
        audio_thread_flops_per_frame,
        background_thread_flops_per_frame,
    }
}

pub fn compare_uniform_vs_nonuniform(
    config: &PartitionPlanConfig,
) -> Result<StrategyComparison, PartitionPlanError> {
    let mut uniform_cfg = config.clone();
    uniform_cfg.strategy = PartitionStrategy::Uniform;
    let mut nonuniform_cfg = config.clone();
    nonuniform_cfg.strategy = PartitionStrategy::GardnerPowerOfTwo;

    let uniform_plan = build_partition_plan(&uniform_cfg)?;
    let nonuniform_plan = build_partition_plan(&nonuniform_cfg)?;

    let uniform_flops: f64 = uniform_plan
        .segments
        .iter()
        .map(|s| s.estimated_cost_flops_per_frame)
        .sum();
    let nonuniform_flops: f64 = nonuniform_plan
        .segments
        .iter()
        .map(|s| s.estimated_cost_flops_per_frame)
        .sum();

    let flops_savings_ratio = if uniform_flops > 0.0 {
        (uniform_flops - nonuniform_flops) / uniform_flops
    } else {
        0.0
    };
    let memory_ratio = if uniform_plan.latency_report.peak_memory_bytes > 0 {
        (nonuniform_plan.latency_report.peak_memory_bytes as f64)
            / (uniform_plan.latency_report.peak_memory_bytes as f64)
    } else {
        1.0
    };

    Ok(StrategyComparison {
        uniform_total_partitions: uniform_plan.total_partitions,
        nonuniform_total_partitions: nonuniform_plan.total_partitions,
        uniform_flops_per_frame: uniform_flops,
        nonuniform_flops_per_frame: nonuniform_flops,
        flops_savings_ratio,
        memory_ratio,
        uniform_latency_frames: uniform_plan.latency_report.algorithmic_latency_frames,
        nonuniform_latency_frames: nonuniform_plan.latency_report.algorithmic_latency_frames,
    })
}

pub fn format_plan_summary_zh(plan: &PartitionPlan) -> String {
    let health = classify_plan_health(plan);
    let report = &plan.latency_report;
    let mut out = String::new();
    out.push_str(&format!(
        "分区策略：{} | 采样率：{} 赫兹 | 宿主块：{} 帧 | 脉冲响应：{} 帧（{} 声道）\n",
        plan.strategy.label_zh(),
        plan.sample_rate_hz,
        plan.host_buffer_frames,
        plan.ir_length_frames,
        plan.ir_channels
    ));
    out.push_str(&format!(
        "分层数：{} | 总分块：{} | 算法延迟：{} 帧（{:.2} 毫秒） | 总等效延迟：{} 帧（{:.2} 毫秒）\n",
        plan.segments.len(),
        plan.total_partitions,
        report.algorithmic_latency_frames,
        report.algorithmic_latency_ms,
        report.effective_total_latency_frames,
        report.effective_total_latency_ms
    ));
    out.push_str(&format!(
        "峰值内存：{} 字节（占比 {:.1}%） | 主线程负载比：{:.1}% | 后台负载比：{:.1}% | 评估等级：{}\n",
        report.peak_memory_bytes,
        report.memory_usage_ratio * 100.0,
        report.head_cpu_load_ratio * 100.0,
        report.tail_cpu_load_ratio * 100.0,
        health.label_zh()
    ));
    for warning in &plan.warnings {
        out.push_str(&format!("警告：{warning}\n"));
    }
    out
}

#[cfg(test)]
mod tests;
