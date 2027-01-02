use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const RENDER_QUANTUM_FRAMES: usize = 128;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNEL_COUNT: u16 = 1;
const MAX_CHANNEL_COUNT: u16 = 32;
const MIN_RING_QUANTUMS: usize = 4;
const MAX_RING_QUANTUMS: usize = 1024;
const MAX_HOST_BLOCK_FRAMES: usize = 16_384;
const F32_SAMPLE_BYTES: usize = 4;
const MIN_CPU_BUDGET_RATIO: f64 = 0.05;
const MAX_CPU_BUDGET_RATIO: f64 = 0.95;
const MAX_REASONABLE_LATENCY_SECONDS: f64 = 5.0;

pub fn render_quantum_frames() -> usize {
    RENDER_QUANTUM_FRAMES
}

pub fn min_sample_rate_hz() -> u32 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> u32 {
    MAX_SAMPLE_RATE_HZ
}

pub fn max_channel_count() -> u16 {
    MAX_CHANNEL_COUNT
}

pub fn min_ring_quantums() -> usize {
    MIN_RING_QUANTUMS
}

pub fn max_ring_quantums() -> usize {
    MAX_RING_QUANTUMS
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkletSpecError {
    InvalidQuantumFrames {
        actual: usize,
        required: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channel_count: u16,
    },
    InvalidHostBlockFrames {
        host_block_frames: usize,
    },
    InvalidCpuBudgetRatio {
        ratio: f64,
    },
    CrossOriginIsolationRequired,
    InvalidRingCapacity {
        capacity_frames: usize,
        reason: &'static str,
    },
    InvalidRingWatermarks {
        low_frames: usize,
        target_frames: usize,
        high_frames: usize,
        capacity_frames: usize,
    },
    InvalidTransferFrames {
        frames: usize,
    },
    RingOverflowRejected {
        requested_frames: usize,
        free_frames: usize,
    },
    InvalidLatencyValue {
        field: &'static str,
        value_seconds: f64,
    },
    EmptyProfileName,
    DuplicateProfileName {
        name: String,
    },
    ProfileNotFound {
        name: String,
    },
}

impl WorkletSpecError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidQuantumFrames { .. } => "WORKLET_QUANTUM_INVALID",
            Self::InvalidSampleRate { .. } => "WORKLET_SAMPLE_RATE_INVALID",
            Self::InvalidChannelCount { .. } => "WORKLET_CHANNEL_COUNT_INVALID",
            Self::InvalidHostBlockFrames { .. } => "WORKLET_HOST_BLOCK_INVALID",
            Self::InvalidCpuBudgetRatio { .. } => "WORKLET_CPU_BUDGET_INVALID",
            Self::CrossOriginIsolationRequired => "WORKLET_COI_REQUIRED",
            Self::InvalidRingCapacity { .. } => "WORKLET_RING_CAPACITY_INVALID",
            Self::InvalidRingWatermarks { .. } => "WORKLET_RING_WATERMARK_INVALID",
            Self::InvalidTransferFrames { .. } => "WORKLET_TRANSFER_FRAMES_INVALID",
            Self::RingOverflowRejected { .. } => "WORKLET_RING_OVERFLOW",
            Self::InvalidLatencyValue { .. } => "WORKLET_LATENCY_INVALID",
            Self::EmptyProfileName => "WORKLET_PROFILE_NAME_EMPTY",
            Self::DuplicateProfileName { .. } => "WORKLET_PROFILE_DUPLICATE",
            Self::ProfileNotFound { .. } => "WORKLET_PROFILE_NOT_FOUND",
        }
    }
}

impl fmt::Display for WorkletSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuantumFrames { actual, required } => write!(
                f,
                "渲染量子帧数无效：当前为 {} 帧，规范固定要求为 {} 帧",
                actual, required
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率超出允许范围：当前为 {} Hz，允许范围为 {} 至 {} Hz",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidChannelCount { channel_count } => write!(
                f,
                "声道数超出允许范围：当前为 {}，允许范围为 {} 至 {}",
                channel_count, MIN_CHANNEL_COUNT, MAX_CHANNEL_COUNT
            ),
            Self::InvalidHostBlockFrames { host_block_frames } => write!(
                f,
                "宿主块帧数无效：当前为 {} 帧，必须介于 1 至 {} 帧之间",
                host_block_frames, MAX_HOST_BLOCK_FRAMES
            ),
            Self::InvalidCpuBudgetRatio { ratio } => write!(
                f,
                "工作线程渲染时间预算比例无效：当前为 {:.3}，必须在 {:.2} 至 {:.2} 之间且为有限数",
                ratio, MIN_CPU_BUDGET_RATIO, MAX_CPU_BUDGET_RATIO
            ),
            Self::CrossOriginIsolationRequired => {
                write!(f, "共享内存无锁环形桥接要求启用跨源隔离环境")
            }
            Self::InvalidRingCapacity {
                capacity_frames,
                reason,
            } => write!(
                f,
                "环形缓冲区容量无效（{} 帧）：{}",
                capacity_frames, reason
            ),
            Self::InvalidRingWatermarks {
                low_frames,
                target_frames,
                high_frames,
                capacity_frames,
            } => write!(
                f,
                "环形缓冲区水位设置无效：低水位 {}、目标填充 {}、高水位 {} 与总容量 {} 不满足单调递增且严格小于容量的约束",
                low_frames, target_frames, high_frames, capacity_frames
            ),
            Self::InvalidTransferFrames { frames } => {
                write!(f, "写入帧数无效：当前为 {} 帧，必须大于 0", frames)
            }
            Self::RingOverflowRejected {
                requested_frames,
                free_frames,
            } => write!(
                f,
                "环形缓冲区剩余空间不足：请求写入 {} 帧，当前仅剩余 {} 帧",
                requested_frames, free_frames
            ),
            Self::InvalidLatencyValue {
                field,
                value_seconds,
            } => write!(
                f,
                "延迟参数「{}」无效：当前为 {:.6} 秒，必须为 0 至 {:.1} 秒之间的有限数",
                field, value_seconds, MAX_REASONABLE_LATENCY_SECONDS
            ),
            Self::EmptyProfileName => write!(f, "配置档案名称不能为空或仅包含空白字符"),
            Self::DuplicateProfileName { name } => {
                write!(f, "配置档案名称已存在：{}", name)
            }
            Self::ProfileNotFound { name } => write!(f, "未找到指定的配置档案：{}", name),
        }
    }
}

impl Error for WorkletSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelBufferLayout {
    PlanarF32,
    InterleavedF32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkletQuantumConfig {
    pub quantum_frames: usize,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub layout: ChannelBufferLayout,
    pub cpu_budget_ratio: f64,
}

impl WorkletQuantumConfig {
    pub fn new(
        quantum_frames: usize,
        sample_rate_hz: u32,
        channel_count: u16,
        layout: ChannelBufferLayout,
        cpu_budget_ratio: f64,
    ) -> Result<Self, WorkletSpecError> {
        let cfg = Self {
            quantum_frames,
            sample_rate_hz,
            channel_count,
            layout,
            cpu_budget_ratio,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn standard_stereo(sample_rate_hz: u32) -> Result<Self, WorkletSpecError> {
        Self::new(
            RENDER_QUANTUM_FRAMES,
            sample_rate_hz,
            2,
            ChannelBufferLayout::PlanarF32,
            0.70,
        )
    }

    pub fn validate(&self) -> Result<(), WorkletSpecError> {
        if self.quantum_frames != RENDER_QUANTUM_FRAMES {
            return Err(WorkletSpecError::InvalidQuantumFrames {
                actual: self.quantum_frames,
                required: RENDER_QUANTUM_FRAMES,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(WorkletSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channel_count < MIN_CHANNEL_COUNT || self.channel_count > MAX_CHANNEL_COUNT {
            return Err(WorkletSpecError::InvalidChannelCount {
                channel_count: self.channel_count,
            });
        }
        if !self.cpu_budget_ratio.is_finite()
            || self.cpu_budget_ratio < MIN_CPU_BUDGET_RATIO
            || self.cpu_budget_ratio > MAX_CPU_BUDGET_RATIO
        {
            return Err(WorkletSpecError::InvalidCpuBudgetRatio {
                ratio: self.cpu_budget_ratio,
            });
        }
        Ok(())
    }

    pub fn quantum_duration_ms(&self) -> f64 {
        (self.quantum_frames as f64) * 1_000.0 / (self.sample_rate_hz as f64)
    }

    pub fn quantum_duration_us(&self) -> f64 {
        self.quantum_duration_ms() * 1_000.0
    }

    pub fn safe_render_budget_us(&self) -> f64 {
        self.quantum_duration_us() * self.cpu_budget_ratio
    }

    pub fn quantum_bytes(&self) -> usize {
        self.quantum_frames * usize::from(self.channel_count) * F32_SAMPLE_BYTES
    }

    pub fn channel_stride_bytes(&self) -> usize {
        match self.layout {
            ChannelBufferLayout::PlanarF32 => self.quantum_frames * F32_SAMPLE_BYTES,
            ChannelBufferLayout::InterleavedF32 => {
                usize::from(self.channel_count) * F32_SAMPLE_BYTES
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantumCadencePlan {
    pub host_block_frames: usize,
    pub quantum_frames: usize,
    pub gcd_frames: usize,
    pub lcm_frames: usize,
    pub quantums_per_lcm_cycle: usize,
    pub host_blocks_per_lcm_cycle: usize,
    pub exact_multiple: bool,
    pub alignment_jitter_frames: usize,
    pub alignment_jitter_ms: f64,
}

fn compute_gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn plan_host_quantum_cadence(
    config: &WorkletQuantumConfig,
    host_block_frames: usize,
) -> Result<QuantumCadencePlan, WorkletSpecError> {
    config.validate()?;
    if host_block_frames == 0 || host_block_frames > MAX_HOST_BLOCK_FRAMES {
        return Err(WorkletSpecError::InvalidHostBlockFrames { host_block_frames });
    }
    let q = config.quantum_frames;
    let gcd_frames = compute_gcd(host_block_frames, q);
    let lcm_frames = (host_block_frames / gcd_frames) * q;
    let quantums_per_lcm_cycle = lcm_frames / q;
    let host_blocks_per_lcm_cycle = lcm_frames / host_block_frames;
    let exact_multiple = host_block_frames % q == 0 || q % host_block_frames == 0;
    let alignment_jitter_frames = if exact_multiple { 0 } else { q - gcd_frames };
    let alignment_jitter_ms =
        (alignment_jitter_frames as f64) * 1_000.0 / (config.sample_rate_hz as f64);
    Ok(QuantumCadencePlan {
        host_block_frames,
        quantum_frames: q,
        gcd_frames,
        lcm_frames,
        quantums_per_lcm_cycle,
        host_blocks_per_lcm_cycle,
        exact_multiple,
        alignment_jitter_frames,
        alignment_jitter_ms,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BridgeTransportMode {
    SharedArrayBufferLockFree,
    MessagePortChunked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverflowPolicy {
    RejectAndDrop,
    DropOldestQuantum,
    PartialWrite,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RingBridgeConfig {
    pub transport: BridgeTransportMode,
    pub cross_origin_isolated: bool,
    pub capacity_frames: usize,
    pub require_power_of_two: bool,
    pub low_watermark_frames: usize,
    pub target_fill_frames: usize,
    pub high_watermark_frames: usize,
    pub overflow_policy: OverflowPolicy,
    pub reprime_on_underrun: bool,
    pub message_port_hop_ms: f64,
}

impl RingBridgeConfig {
    pub fn lock_free_default(capacity_quantums: usize) -> Result<Self, WorkletSpecError> {
        let capacity_frames = capacity_quantums.saturating_mul(RENDER_QUANTUM_FRAMES);
        let target_fill_frames = (capacity_quantums / 2).max(2) * RENDER_QUANTUM_FRAMES;
        let low_watermark_frames = RENDER_QUANTUM_FRAMES;
        let high_watermark_frames = capacity_frames
            .saturating_sub(RENDER_QUANTUM_FRAMES)
            .max(target_fill_frames);
        let cfg = Self {
            transport: BridgeTransportMode::SharedArrayBufferLockFree,
            cross_origin_isolated: true,
            capacity_frames,
            require_power_of_two: true,
            low_watermark_frames,
            target_fill_frames,
            high_watermark_frames,
            overflow_policy: OverflowPolicy::RejectAndDrop,
            reprime_on_underrun: true,
            message_port_hop_ms: 0.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), WorkletSpecError> {
        if self.transport == BridgeTransportMode::SharedArrayBufferLockFree
            && !self.cross_origin_isolated
        {
            return Err(WorkletSpecError::CrossOriginIsolationRequired);
        }
        let min_frames = MIN_RING_QUANTUMS * RENDER_QUANTUM_FRAMES;
        let max_frames = MAX_RING_QUANTUMS * RENDER_QUANTUM_FRAMES;
        if self.capacity_frames < min_frames || self.capacity_frames > max_frames {
            return Err(WorkletSpecError::InvalidRingCapacity {
                capacity_frames: self.capacity_frames,
                reason: "容量必须介于 512 帧至 131072 帧之间",
            });
        }
        if self.capacity_frames % RENDER_QUANTUM_FRAMES != 0 {
            return Err(WorkletSpecError::InvalidRingCapacity {
                capacity_frames: self.capacity_frames,
                reason: "容量必须为 128 帧渲染量子的整数倍",
            });
        }
        if self.require_power_of_two && !self.capacity_frames.is_power_of_two() {
            return Err(WorkletSpecError::InvalidRingCapacity {
                capacity_frames: self.capacity_frames,
                reason: "已启用二次幂位掩码约束，容量必须为 2 的幂次",
            });
        }
        if self.low_watermark_frames == 0
            || self.low_watermark_frames > self.target_fill_frames
            || self.target_fill_frames > self.high_watermark_frames
            || self.high_watermark_frames >= self.capacity_frames
        {
            return Err(WorkletSpecError::InvalidRingWatermarks {
                low_frames: self.low_watermark_frames,
                target_frames: self.target_fill_frames,
                high_frames: self.high_watermark_frames,
                capacity_frames: self.capacity_frames,
            });
        }
        let hop_seconds = self.message_port_hop_ms / 1_000.0;
        if !self.message_port_hop_ms.is_finite()
            || hop_seconds < 0.0
            || hop_seconds > MAX_REASONABLE_LATENCY_SECONDS
        {
            return Err(WorkletSpecError::InvalidLatencyValue {
                field: "消息通道转发开销",
                value_seconds: hop_seconds,
            });
        }
        Ok(())
    }

    pub fn capacity_quantums(&self) -> usize {
        self.capacity_frames / RENDER_QUANTUM_FRAMES
    }

    pub fn target_fill_ms(&self, sample_rate_hz: u32) -> f64 {
        (self.target_fill_frames as f64) * 1_000.0 / (sample_rate_hz as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RingBridgeHealth {
    Priming,
    Healthy,
    LowWatermark,
    HighWatermark,
    UnderrunActive,
    OverrunActive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushOutcome {
    pub written_frames: usize,
    pub dropped_frames: usize,
    pub evicted_old_frames: usize,
    pub buffered_frames: usize,
    pub primed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullQuantumOutcome {
    pub rendered_frames: usize,
    pub concealed_silence: bool,
    pub buffered_frames: usize,
    pub primed: bool,
    pub health: RingBridgeHealth,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RingBridgeMetrics {
    pub total_pushed_frames: u64,
    pub total_pulled_quantums: u64,
    pub underrun_count: u64,
    pub overrun_count: u64,
    pub concealed_quantums: u64,
    pub dropped_frames: u64,
    pub evicted_frames: u64,
    pub peak_buffered_frames: usize,
    pub min_buffered_after_prime: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RingBridgeSimulator {
    config: RingBridgeConfig,
    buffered_frames: usize,
    primed: bool,
    last_underrun: bool,
    last_overrun: bool,
    metrics: RingBridgeMetrics,
}

impl RingBridgeSimulator {
    pub fn new(config: RingBridgeConfig) -> Result<Self, WorkletSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            buffered_frames: 0,
            primed: false,
            last_underrun: false,
            last_overrun: false,
            metrics: RingBridgeMetrics::default(),
        })
    }

    pub fn config(&self) -> &RingBridgeConfig {
        &self.config
    }

    pub fn buffered_frames(&self) -> usize {
        self.buffered_frames
    }

    pub fn free_frames(&self) -> usize {
        self.config
            .capacity_frames
            .saturating_sub(self.buffered_frames)
    }

    pub fn is_primed(&self) -> bool {
        self.primed
    }

    pub fn metrics(&self) -> &RingBridgeMetrics {
        &self.metrics
    }

    pub fn health(&self) -> RingBridgeHealth {
        if self.last_underrun {
            RingBridgeHealth::UnderrunActive
        } else if self.last_overrun {
            RingBridgeHealth::OverrunActive
        } else if !self.primed {
            RingBridgeHealth::Priming
        } else if self.buffered_frames < self.config.low_watermark_frames {
            RingBridgeHealth::LowWatermark
        } else if self.buffered_frames >= self.config.high_watermark_frames {
            RingBridgeHealth::HighWatermark
        } else {
            RingBridgeHealth::Healthy
        }
    }

    pub fn reset(&mut self) {
        self.buffered_frames = 0;
        self.primed = false;
        self.last_underrun = false;
        self.last_overrun = false;
        self.metrics = RingBridgeMetrics::default();
    }

    pub fn push_from_main(&mut self, frames: usize) -> Result<PushOutcome, WorkletSpecError> {
        if frames == 0 {
            return Err(WorkletSpecError::InvalidTransferFrames { frames });
        }
        let free = self.free_frames();
        let written_frames;
        let mut dropped_frames = 0;
        let mut evicted_old_frames = 0;

        if frames <= free {
            self.buffered_frames += frames;
            written_frames = frames;
            self.last_overrun = false;
        } else {
            self.metrics.overrun_count += 1;
            self.last_overrun = true;
            match self.config.overflow_policy {
                OverflowPolicy::RejectAndDrop => {
                    self.metrics.dropped_frames += frames as u64;
                    return Err(WorkletSpecError::RingOverflowRejected {
                        requested_frames: frames,
                        free_frames: free,
                    });
                }
                OverflowPolicy::PartialWrite => {
                    self.buffered_frames += free;
                    written_frames = free;
                    dropped_frames = frames - free;
                    self.metrics.dropped_frames += dropped_frames as u64;
                }
                OverflowPolicy::DropOldestQuantum => {
                    let deficit = frames - free;
                    let quantums_to_evict = deficit.div_ceil(RENDER_QUANTUM_FRAMES);
                    let target_evict = quantums_to_evict * RENDER_QUANTUM_FRAMES;
                    let actual_evict = target_evict.min(self.buffered_frames);
                    self.buffered_frames -= actual_evict;
                    evicted_old_frames = actual_evict;
                    self.metrics.evicted_frames += actual_evict as u64;
                    let new_free = self.free_frames();
                    let writable = frames.min(new_free);
                    self.buffered_frames += writable;
                    written_frames = writable;
                    dropped_frames = frames - writable;
                    self.metrics.dropped_frames += dropped_frames as u64;
                }
            }
        }

        self.metrics.total_pushed_frames += written_frames as u64;
        if self.buffered_frames > self.metrics.peak_buffered_frames {
            self.metrics.peak_buffered_frames = self.buffered_frames;
        }
        if !self.primed && self.buffered_frames >= self.config.target_fill_frames {
            self.primed = true;
        }

        Ok(PushOutcome {
            written_frames,
            dropped_frames,
            evicted_old_frames,
            buffered_frames: self.buffered_frames,
            primed: self.primed,
        })
    }

    pub fn pull_worklet_quantum(&mut self) -> PullQuantumOutcome {
        self.metrics.total_pulled_quantums += 1;
        if !self.primed || self.buffered_frames < RENDER_QUANTUM_FRAMES {
            let was_primed = self.primed;
            if was_primed {
                self.metrics.underrun_count += 1;
                self.last_underrun = true;
                if self.config.reprime_on_underrun {
                    self.primed = false;
                }
            }
            self.metrics.concealed_quantums += 1;
            return PullQuantumOutcome {
                rendered_frames: RENDER_QUANTUM_FRAMES,
                concealed_silence: true,
                buffered_frames: self.buffered_frames,
                primed: self.primed,
                health: self.health(),
            };
        }

        self.buffered_frames -= RENDER_QUANTUM_FRAMES;
        self.last_underrun = false;
        self.last_overrun = false;
        self.metrics.min_buffered_after_prime = Some(match self.metrics.min_buffered_after_prime {
            Some(prev) => prev.min(self.buffered_frames),
            None => self.buffered_frames,
        });

        PullQuantumOutcome {
            rendered_frames: RENDER_QUANTUM_FRAMES,
            concealed_silence: false,
            buffered_frames: self.buffered_frames,
            primed: self.primed,
            health: self.health(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LatencyHintMode {
    Interactive,
    Balanced,
    Playback,
    ExactSeconds(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatencyGrade {
    UltraLow,
    Interactive,
    Balanced,
    High,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputLatencyInputs {
    pub hint: LatencyHintMode,
    pub base_latency_seconds: Option<f64>,
    pub output_latency_seconds: Option<f64>,
    pub fallback_hardware_output_ms: f64,
    pub input_capture_latency_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputLatencyBreakdown {
    pub quantum_latency_ms: f64,
    pub ring_bridge_latency_ms: f64,
    pub transport_hop_latency_ms: f64,
    pub base_latency_ms: f64,
    pub hardware_output_latency_ms: f64,
    pub total_output_latency_ms: f64,
    pub total_output_latency_frames: usize,
    pub roundtrip_estimate_ms: Option<f64>,
    pub base_latency_estimated: bool,
    pub output_latency_estimated: bool,
    pub grade: LatencyGrade,
}

fn validate_latency_seconds(
    field: &'static str,
    value_seconds: f64,
) -> Result<f64, WorkletSpecError> {
    if !value_seconds.is_finite()
        || value_seconds < 0.0
        || value_seconds > MAX_REASONABLE_LATENCY_SECONDS
    {
        return Err(WorkletSpecError::InvalidLatencyValue {
            field,
            value_seconds,
        });
    }
    Ok(value_seconds)
}

fn fallback_base_latency_ms(
    hint: LatencyHintMode,
    quantum_ms: f64,
) -> Result<f64, WorkletSpecError> {
    match hint {
        LatencyHintMode::Interactive => Ok(quantum_ms * 2.0),
        LatencyHintMode::Balanced => Ok((quantum_ms * 4.0).max(10.0)),
        LatencyHintMode::Playback => Ok((quantum_ms * 8.0).max(20.0)),
        LatencyHintMode::ExactSeconds(sec) => {
            let valid = validate_latency_seconds("期望延迟提示", sec)?;
            Ok(valid * 1_000.0)
        }
    }
}

fn classify_latency_grade(total_ms: f64) -> LatencyGrade {
    if total_ms <= 10.0 {
        LatencyGrade::UltraLow
    } else if total_ms <= 20.0 {
        LatencyGrade::Interactive
    } else if total_ms <= 40.0 {
        LatencyGrade::Balanced
    } else {
        LatencyGrade::High
    }
}

pub fn estimate_output_latency(
    quantum: &WorkletQuantumConfig,
    bridge: &RingBridgeConfig,
    inputs: &OutputLatencyInputs,
) -> Result<OutputLatencyBreakdown, WorkletSpecError> {
    quantum.validate()?;
    bridge.validate()?;

    let quantum_latency_ms = quantum.quantum_duration_ms();
    let ring_bridge_latency_ms = bridge.target_fill_ms(quantum.sample_rate_hz);
    let transport_hop_latency_ms = match bridge.transport {
        BridgeTransportMode::SharedArrayBufferLockFree => 0.0,
        BridgeTransportMode::MessagePortChunked => bridge.message_port_hop_ms,
    };

    let (base_latency_ms, base_latency_estimated) = match inputs.base_latency_seconds {
        Some(sec) => {
            let valid = validate_latency_seconds("基础音频图延迟", sec)?;
            (valid * 1_000.0, false)
        }
        None => (
            fallback_base_latency_ms(inputs.hint, quantum_latency_ms)?,
            true,
        ),
    };

    let fallback_hw_sec = validate_latency_seconds(
        "硬件输出回退延迟",
        inputs.fallback_hardware_output_ms / 1_000.0,
    )?;
    let (hardware_output_latency_ms, output_latency_estimated) = match inputs.output_latency_seconds
    {
        Some(sec) => {
            let valid = validate_latency_seconds("硬件输出延迟", sec)?;
            if valid == 0.0 {
                (fallback_hw_sec * 1_000.0, true)
            } else {
                (valid * 1_000.0, false)
            }
        }
        None => (fallback_hw_sec * 1_000.0, true),
    };

    let total_output_latency_ms = quantum_latency_ms
        + ring_bridge_latency_ms
        + transport_hop_latency_ms
        + base_latency_ms
        + hardware_output_latency_ms;
    let total_output_latency_frames =
        ((total_output_latency_ms / 1_000.0) * (quantum.sample_rate_hz as f64)).round() as usize;

    let roundtrip_estimate_ms = match inputs.input_capture_latency_ms {
        Some(in_ms) => {
            let valid_in = validate_latency_seconds("输入采集延迟", in_ms / 1_000.0)?;
            Some(total_output_latency_ms + valid_in * 1_000.0)
        }
        None => None,
    };

    let grade = classify_latency_grade(total_output_latency_ms);

    Ok(OutputLatencyBreakdown {
        quantum_latency_ms,
        ring_bridge_latency_ms,
        transport_hop_latency_ms,
        base_latency_ms,
        hardware_output_latency_ms,
        total_output_latency_ms,
        total_output_latency_frames,
        roundtrip_estimate_ms,
        base_latency_estimated,
        output_latency_estimated,
        grade,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkletProfile {
    pub quantum: WorkletQuantumConfig,
    pub bridge: RingBridgeConfig,
    pub latency_inputs: OutputLatencyInputs,
    pub tags: BTreeSet<String>,
}

impl WorkletProfile {
    pub fn validate(&self) -> Result<(), WorkletSpecError> {
        self.quantum.validate()?;
        self.bridge.validate()?;
        let _ = estimate_output_latency(&self.quantum, &self.bridge, &self.latency_inputs)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkletProfileRegistry {
    profiles: BTreeMap<String, WorkletProfile>,
}

impl WorkletProfileRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        name: &str,
        profile: WorkletProfile,
    ) -> Result<(), WorkletSpecError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(WorkletSpecError::EmptyProfileName);
        }
        if self.profiles.contains_key(trimmed) {
            return Err(WorkletSpecError::DuplicateProfileName {
                name: trimmed.to_string(),
            });
        }
        profile.validate()?;
        self.profiles.insert(trimmed.to_string(), profile);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&WorkletProfile, WorkletSpecError> {
        self.profiles
            .get(name)
            .ok_or_else(|| WorkletSpecError::ProfileNotFound {
                name: name.to_string(),
            })
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn names_with_tag(&self, tag: &str) -> BTreeSet<String> {
        let mut matched = BTreeSet::new();
        for (name, profile) in &self.profiles {
            if profile.tags.contains(tag) {
                matched.insert(name.clone());
            }
        }
        matched
    }

    pub fn evaluate_all_latencies(
        &self,
    ) -> Result<BTreeMap<String, OutputLatencyBreakdown>, WorkletSpecError> {
        let mut report = BTreeMap::new();
        for (name, profile) in &self.profiles {
            let breakdown = estimate_output_latency(
                &profile.quantum,
                &profile.bridge,
                &profile.latency_inputs,
            )?;
            report.insert(name.clone(), breakdown);
        }
        Ok(report)
    }

    pub fn lowest_latency_profile(
        &self,
    ) -> Result<Option<(String, OutputLatencyBreakdown)>, WorkletSpecError> {
        let report = self.evaluate_all_latencies()?;
        let mut best: Option<(String, OutputLatencyBreakdown)> = None;
        for (name, breakdown) in report {
            let replace = match &best {
                None => true,
                Some((_, current)) => {
                    breakdown.total_output_latency_ms < current.total_output_latency_ms
                }
            };
            if replace {
                best = Some((name, breakdown));
            }
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests;
