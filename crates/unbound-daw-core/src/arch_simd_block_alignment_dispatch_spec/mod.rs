use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_CACHE_LINE_BYTES: usize = 64;
const AVX512_MIN_RECOMMENDED_FRAMES: usize = 64;
const AVX512_DOWNCLOCK_FACTOR: f64 = 0.88;
const UNALIGNED_LOAD_PENALTY: f64 = 0.92;
const SCALAR_TAIL_EFFICIENCY: f64 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SimdIsa {
    Scalar,
    Sse42,
    Neon,
    Avx2,
    Avx512,
}

impl SimdIsa {
    pub fn all() -> [SimdIsa; 5] {
        [
            SimdIsa::Scalar,
            SimdIsa::Sse42,
            SimdIsa::Neon,
            SimdIsa::Avx2,
            SimdIsa::Avx512,
        ]
    }

    pub fn display_name(self) -> &'static str {
        match self {
            SimdIsa::Scalar => "Scalar",
            SimdIsa::Sse42 => "SSE4.2",
            SimdIsa::Neon => "NEON",
            SimdIsa::Avx2 => "AVX2",
            SimdIsa::Avx512 => "AVX-512",
        }
    }

    pub fn register_width_bytes(self) -> usize {
        match self {
            SimdIsa::Scalar => 0,
            SimdIsa::Sse42 | SimdIsa::Neon => 16,
            SimdIsa::Avx2 => 32,
            SimdIsa::Avx512 => 64,
        }
    }

    pub fn native_alignment(self) -> AlignmentBytes {
        match self {
            SimdIsa::Scalar | SimdIsa::Sse42 | SimdIsa::Neon => AlignmentBytes::Bytes16,
            SimdIsa::Avx2 => AlignmentBytes::Bytes32,
            SimdIsa::Avx512 => AlignmentBytes::Bytes64,
        }
    }

    pub fn downgrade_chain(self) -> &'static [SimdIsa] {
        match self {
            SimdIsa::Avx512 => &[
                SimdIsa::Avx512,
                SimdIsa::Avx2,
                SimdIsa::Sse42,
                SimdIsa::Scalar,
            ],
            SimdIsa::Avx2 => &[SimdIsa::Avx2, SimdIsa::Sse42, SimdIsa::Scalar],
            SimdIsa::Sse42 => &[SimdIsa::Sse42, SimdIsa::Scalar],
            SimdIsa::Neon => &[SimdIsa::Neon, SimdIsa::Scalar],
            SimdIsa::Scalar => &[SimdIsa::Scalar],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    I16,
    I32,
    F32,
    F64,
}

impl SampleFormat {
    pub fn byte_width(self) -> usize {
        match self {
            SampleFormat::I16 => 2,
            SampleFormat::I32 | SampleFormat::F32 => 4,
            SampleFormat::F64 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentBytes {
    Bytes16,
    Bytes32,
    Bytes64,
}

impl AlignmentBytes {
    pub fn as_usize(self) -> usize {
        match self {
            AlignmentBytes::Bytes16 => 16,
            AlignmentBytes::Bytes32 => 32,
            AlignmentBytes::Bytes64 => 64,
        }
    }

    pub fn from_bytes(bytes: usize) -> Result<Self, SimdDispatchError> {
        match bytes {
            16 => Ok(AlignmentBytes::Bytes16),
            32 => Ok(AlignmentBytes::Bytes32),
            64 => Ok(AlignmentBytes::Bytes64),
            other => Err(SimdDispatchError::UnsupportedAlignmentBytes(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MisalignmentPolicy {
    StrictReject,
    PeelPrologueToAlign,
    UnalignedVectorPath,
    DowngradeWidthThenScalar,
    FallbackScalar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DegradationReason {
    UnalignedVectorLoadUsed,
    WidthDowngraded { from: SimdIsa, to: SimdIsa },
    FallbackToScalarUnaligned,
    FallbackToScalarShortBlock,
    Avx512DownclockAvoided,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SimdDispatchError {
    EmptyAudioBlock,
    ZeroChannelCount,
    UnsupportedAlignmentBytes(usize),
    InvalidUnrollFactor(usize),
    SampleBoundaryMisaligned {
        base_address: usize,
        sample_bytes: usize,
    },
    StrictAlignmentViolation {
        base_address: usize,
        required_alignment: usize,
    },
    InvalidWorkloadParameter(String),
    IntegerOverflow(&'static str),
}

impl fmt::Display for SimdDispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SimdDispatchError::EmptyAudioBlock => {
                write!(f, "音频块帧数不能为零")
            }
            SimdDispatchError::ZeroChannelCount => {
                write!(f, "多通道布局的通道数不能为零")
            }
            SimdDispatchError::UnsupportedAlignmentBytes(bytes) => {
                write!(
                    f,
                    "不支持的对齐步长 {} 字节，仅支持 16、32 或 64 字节",
                    bytes
                )
            }
            SimdDispatchError::InvalidUnrollFactor(factor) => {
                write!(f, "无效的循环展开因子 {}，仅允许 1、2、4 或 8", factor)
            }
            SimdDispatchError::SampleBoundaryMisaligned {
                base_address,
                sample_bytes,
            } => {
                write!(
                    f,
                    "缓冲基址 0x{:x} 未满足采样位宽 {} 字节的自然边界对齐",
                    base_address, sample_bytes
                )
            }
            SimdDispatchError::StrictAlignmentViolation {
                base_address,
                required_alignment,
            } => {
                write!(
                    f,
                    "严格对齐模式下缓冲基址 0x{:x} 未满足 {} 字节对齐要求",
                    base_address, required_alignment
                )
            }
            SimdDispatchError::InvalidWorkloadParameter(detail) => {
                write!(f, "吞吐量工作负载参数无效：{}", detail)
            }
            SimdDispatchError::IntegerOverflow(stage) => {
                write!(f, "计算阶段「{}」发生整数溢出", stage)
            }
        }
    }
}

impl std::error::Error for SimdDispatchError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SimdCapabilityProfile {
    pub isa: SimdIsa,
    pub register_bytes: usize,
    pub register_count: u8,
    pub has_fma: bool,
    pub has_unaligned_fast_path: bool,
    pub preferred_alignment: AlignmentBytes,
    pub cache_line_bytes: usize,
    pub fma_units_per_core: u8,
    pub clock_efficiency_factor: f64,
}

impl SimdCapabilityProfile {
    pub fn for_isa(isa: SimdIsa) -> Self {
        match isa {
            SimdIsa::Scalar => Self {
                isa,
                register_bytes: 0,
                register_count: 16,
                has_fma: false,
                has_unaligned_fast_path: true,
                preferred_alignment: AlignmentBytes::Bytes16,
                cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
                fma_units_per_core: 1,
                clock_efficiency_factor: 1.0,
            },
            SimdIsa::Sse42 => Self {
                isa,
                register_bytes: 16,
                register_count: 16,
                has_fma: false,
                has_unaligned_fast_path: true,
                preferred_alignment: AlignmentBytes::Bytes16,
                cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
                fma_units_per_core: 1,
                clock_efficiency_factor: 1.0,
            },
            SimdIsa::Neon => Self {
                isa,
                register_bytes: 16,
                register_count: 32,
                has_fma: true,
                has_unaligned_fast_path: true,
                preferred_alignment: AlignmentBytes::Bytes16,
                cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
                fma_units_per_core: 2,
                clock_efficiency_factor: 1.0,
            },
            SimdIsa::Avx2 => Self {
                isa,
                register_bytes: 32,
                register_count: 16,
                has_fma: true,
                has_unaligned_fast_path: true,
                preferred_alignment: AlignmentBytes::Bytes32,
                cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
                fma_units_per_core: 2,
                clock_efficiency_factor: 0.97,
            },
            SimdIsa::Avx512 => Self {
                isa,
                register_bytes: 64,
                register_count: 32,
                has_fma: true,
                has_unaligned_fast_path: true,
                preferred_alignment: AlignmentBytes::Bytes64,
                cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
                fma_units_per_core: 2,
                clock_efficiency_factor: AVX512_DOWNCLOCK_FACTOR,
            },
        }
    }

    pub fn lanes_for(&self, sample: SampleFormat) -> usize {
        if self.isa == SimdIsa::Scalar || self.register_bytes == 0 {
            return 1;
        }
        let width = sample.byte_width();
        let count = self.register_bytes / width;
        if count == 0 { 1 } else { count }
    }

    pub fn required_alignment_bytes(&self) -> usize {
        self.preferred_alignment.as_usize()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuFeatureSet {
    pub sse42: bool,
    pub avx2: bool,
    pub avx512f: bool,
    pub neon: bool,
    pub fma: bool,
    pub fast_unaligned_load: bool,
}

impl CpuFeatureSet {
    pub fn supported_isas(&self) -> BTreeSet<SimdIsa> {
        let mut set = BTreeSet::new();
        set.insert(SimdIsa::Scalar);
        if self.sse42 {
            set.insert(SimdIsa::Sse42);
        }
        if self.neon {
            set.insert(SimdIsa::Neon);
        }
        if self.avx2 {
            set.insert(SimdIsa::Avx2);
        }
        if self.avx512f {
            set.insert(SimdIsa::Avx512);
        }
        set
    }

    pub fn select_best_profile(&self, max_allowed: Option<SimdIsa>) -> SimdCapabilityProfile {
        let supported = self.supported_isas();
        let priority = [
            SimdIsa::Avx512,
            SimdIsa::Avx2,
            SimdIsa::Neon,
            SimdIsa::Sse42,
            SimdIsa::Scalar,
        ];
        let mut chosen = SimdIsa::Scalar;
        for isa in priority {
            if !supported.contains(&isa) {
                continue;
            }
            if let Some(limit) = max_allowed
                && isa > limit
            {
                continue;
            }
            chosen = isa;
            break;
        }
        let mut profile = SimdCapabilityProfile::for_isa(chosen);
        profile.has_fma = profile.has_fma && (self.fma || chosen == SimdIsa::Neon);
        profile.has_unaligned_fast_path = self.fast_unaligned_load;
        profile
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockAlignmentRequest {
    pub base_address: usize,
    pub frame_count: usize,
    pub sample_format: SampleFormat,
    pub target_alignment: AlignmentBytes,
    pub isa: SimdIsa,
    pub unroll_factor: usize,
    pub misalignment_policy: MisalignmentPolicy,
    pub fast_unaligned_load: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockPartitionPlan {
    pub requested_isa: SimdIsa,
    pub effective_isa: SimdIsa,
    pub lanes: usize,
    pub alignment_bytes: usize,
    pub unroll_factor: usize,
    pub prologue_frames: usize,
    pub body_unrolled_iterations: usize,
    pub body_tail_vector_iterations: usize,
    pub body_vector_iterations: usize,
    pub body_frames: usize,
    pub epilogue_frames: usize,
    pub aligned_body_address: usize,
    pub vector_coverage_ratio: f64,
    pub degradation_reason: Option<DegradationReason>,
}

fn validate_unroll_factor(factor: usize) -> Result<(), SimdDispatchError> {
    match factor {
        1 | 2 | 4 | 8 => Ok(()),
        other => Err(SimdDispatchError::InvalidUnrollFactor(other)),
    }
}

fn build_scalar_plan(
    requested_isa: SimdIsa,
    base_address: usize,
    frame_count: usize,
    alignment_bytes: usize,
    unroll_factor: usize,
    degradation_reason: Option<DegradationReason>,
) -> BlockPartitionPlan {
    BlockPartitionPlan {
        requested_isa,
        effective_isa: SimdIsa::Scalar,
        lanes: 1,
        alignment_bytes,
        unroll_factor,
        prologue_frames: 0,
        body_unrolled_iterations: 0,
        body_tail_vector_iterations: 0,
        body_vector_iterations: 0,
        body_frames: 0,
        epilogue_frames: frame_count,
        aligned_body_address: base_address,
        vector_coverage_ratio: 0.0,
        degradation_reason,
    }
}

pub fn plan_block_alignment(
    request: &BlockAlignmentRequest,
) -> Result<BlockPartitionPlan, SimdDispatchError> {
    if request.frame_count == 0 {
        return Err(SimdDispatchError::EmptyAudioBlock);
    }
    validate_unroll_factor(request.unroll_factor)?;

    let sample_bytes = request.sample_format.byte_width();
    let target_align = request.target_alignment.as_usize();

    if request.isa == SimdIsa::Scalar {
        return Ok(build_scalar_plan(
            request.isa,
            request.base_address,
            request.frame_count,
            target_align,
            request.unroll_factor,
            None,
        ));
    }

    if !request.base_address.is_multiple_of(sample_bytes) {
        return match request.misalignment_policy {
            MisalignmentPolicy::StrictReject => Err(SimdDispatchError::SampleBoundaryMisaligned {
                base_address: request.base_address,
                sample_bytes,
            }),
            _ => Ok(build_scalar_plan(
                request.isa,
                request.base_address,
                request.frame_count,
                target_align,
                request.unroll_factor,
                Some(DegradationReason::FallbackToScalarUnaligned),
            )),
        };
    }

    let mut effective_isa = request.isa;
    let mut effective_align = target_align;
    let mut degradation: Option<DegradationReason> = None;

    let is_aligned = request.base_address.is_multiple_of(target_align);
    if !is_aligned {
        match request.misalignment_policy {
            MisalignmentPolicy::StrictReject => {
                return Err(SimdDispatchError::StrictAlignmentViolation {
                    base_address: request.base_address,
                    required_alignment: target_align,
                });
            }
            MisalignmentPolicy::FallbackScalar => {
                return Ok(build_scalar_plan(
                    request.isa,
                    request.base_address,
                    request.frame_count,
                    target_align,
                    request.unroll_factor,
                    Some(DegradationReason::FallbackToScalarUnaligned),
                ));
            }
            MisalignmentPolicy::DowngradeWidthThenScalar => {
                let mut found = SimdIsa::Scalar;
                for &candidate in request.isa.downgrade_chain() {
                    if candidate == SimdIsa::Scalar {
                        found = SimdIsa::Scalar;
                        break;
                    }
                    let cand_align = candidate.native_alignment().as_usize();
                    if request.base_address.is_multiple_of(cand_align) {
                        found = candidate;
                        effective_align = cand_align;
                        break;
                    }
                }
                if found == SimdIsa::Scalar {
                    return Ok(build_scalar_plan(
                        request.isa,
                        request.base_address,
                        request.frame_count,
                        target_align,
                        request.unroll_factor,
                        Some(DegradationReason::FallbackToScalarUnaligned),
                    ));
                }
                if found != request.isa {
                    effective_isa = found;
                    degradation = Some(DegradationReason::WidthDowngraded {
                        from: request.isa,
                        to: found,
                    });
                }
            }
            MisalignmentPolicy::UnalignedVectorPath => {
                if request.fast_unaligned_load {
                    degradation = Some(DegradationReason::UnalignedVectorLoadUsed);
                } else {
                    return Ok(build_scalar_plan(
                        request.isa,
                        request.base_address,
                        request.frame_count,
                        target_align,
                        request.unroll_factor,
                        Some(DegradationReason::FallbackToScalarUnaligned),
                    ));
                }
            }
            MisalignmentPolicy::PeelPrologueToAlign => {}
        }
    }

    let profile = SimdCapabilityProfile::for_isa(effective_isa);
    let lanes = profile.lanes_for(request.sample_format);

    let prologue_frames = if matches!(
        request.misalignment_policy,
        MisalignmentPolicy::UnalignedVectorPath
    ) && !request.base_address.is_multiple_of(effective_align)
    {
        0
    } else {
        let misalign_bytes = request.base_address % effective_align;
        if misalign_bytes == 0 {
            0
        } else {
            let bytes_to_align = effective_align - misalign_bytes;
            let frames_needed = bytes_to_align / sample_bytes;
            frames_needed.min(request.frame_count)
        }
    };

    let prologue_bytes = prologue_frames
        .checked_mul(sample_bytes)
        .ok_or(SimdDispatchError::IntegerOverflow("前导字节偏移计算"))?;
    let aligned_body_address = request
        .base_address
        .checked_add(prologue_bytes)
        .ok_or(SimdDispatchError::IntegerOverflow("对齐主体基址计算"))?;

    let remaining = request.frame_count - prologue_frames;
    let body_vector_iterations = remaining / lanes;
    let body_frames = body_vector_iterations * lanes;
    let epilogue_frames = remaining - body_frames;

    if body_vector_iterations == 0 {
        let reason = degradation.or(Some(DegradationReason::FallbackToScalarShortBlock));
        return Ok(BlockPartitionPlan {
            requested_isa: request.isa,
            effective_isa,
            lanes,
            alignment_bytes: effective_align,
            unroll_factor: request.unroll_factor,
            prologue_frames,
            body_unrolled_iterations: 0,
            body_tail_vector_iterations: 0,
            body_vector_iterations: 0,
            body_frames: 0,
            epilogue_frames,
            aligned_body_address,
            vector_coverage_ratio: 0.0,
            degradation_reason: reason,
        });
    }

    let body_unrolled_iterations = body_vector_iterations / request.unroll_factor;
    let body_tail_vector_iterations = body_vector_iterations % request.unroll_factor;
    let vector_coverage_ratio = (body_frames as f64) / (request.frame_count as f64);

    Ok(BlockPartitionPlan {
        requested_isa: request.isa,
        effective_isa,
        lanes,
        alignment_bytes: effective_align,
        unroll_factor: request.unroll_factor,
        prologue_frames,
        body_unrolled_iterations,
        body_tail_vector_iterations,
        body_vector_iterations,
        body_frames,
        epilogue_frames,
        aligned_body_address,
        vector_coverage_ratio,
        degradation_reason: degradation,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoaBufferSpec {
    pub channel_count: usize,
    pub frame_count: usize,
    pub sample_format: SampleFormat,
    pub alignment: AlignmentBytes,
    pub pad_to_cache_line: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoaChannelSlice {
    pub channel_index: usize,
    pub byte_offset: usize,
    pub sample_offset: usize,
    pub active_bytes: usize,
    pub stride_bytes: usize,
    pub padding_bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoaBufferPlan {
    pub channel_count: usize,
    pub frame_count: usize,
    pub sample_bytes: usize,
    pub requested_alignment_bytes: usize,
    pub effective_stride_alignment_bytes: usize,
    pub channel_stride_samples: usize,
    pub channel_stride_bytes: usize,
    pub padding_samples_per_channel: usize,
    pub padding_bytes_per_channel: usize,
    pub total_active_bytes: usize,
    pub total_allocated_bytes: usize,
    pub padding_overhead_ratio: f64,
    pub channels: Vec<SoaChannelSlice>,
}

fn align_up(value: usize, align: usize) -> Result<usize, SimdDispatchError> {
    let rem = value % align;
    if rem == 0 {
        Ok(value)
    } else {
        value
            .checked_add(align - rem)
            .ok_or(SimdDispatchError::IntegerOverflow("对齐向上取整"))
    }
}

pub fn plan_soa_buffer_layout(spec: &SoaBufferSpec) -> Result<SoaBufferPlan, SimdDispatchError> {
    if spec.channel_count == 0 {
        return Err(SimdDispatchError::ZeroChannelCount);
    }
    if spec.frame_count == 0 {
        return Err(SimdDispatchError::EmptyAudioBlock);
    }

    let sample_bytes = spec.sample_format.byte_width();
    let requested_align = spec.alignment.as_usize();
    let effective_align = if spec.pad_to_cache_line {
        requested_align.max(DEFAULT_CACHE_LINE_BYTES)
    } else {
        requested_align
    };

    let active_bytes_per_channel = spec
        .frame_count
        .checked_mul(sample_bytes)
        .ok_or(SimdDispatchError::IntegerOverflow("单通道有效字节计算"))?;

    let channel_stride_bytes = align_up(active_bytes_per_channel, effective_align)?;
    let channel_stride_samples = channel_stride_bytes / sample_bytes;
    let padding_bytes_per_channel = channel_stride_bytes - active_bytes_per_channel;
    let padding_samples_per_channel = channel_stride_samples - spec.frame_count;

    let total_active_bytes = active_bytes_per_channel
        .checked_mul(spec.channel_count)
        .ok_or(SimdDispatchError::IntegerOverflow("多通道总有效字节计算"))?;
    let total_allocated_bytes = channel_stride_bytes
        .checked_mul(spec.channel_count)
        .ok_or(SimdDispatchError::IntegerOverflow("多通道总分配字节计算"))?;

    let mut channels = Vec::with_capacity(spec.channel_count);
    for idx in 0..spec.channel_count {
        let byte_offset = idx
            .checked_mul(channel_stride_bytes)
            .ok_or(SimdDispatchError::IntegerOverflow("通道字节偏移计算"))?;
        let sample_offset = idx
            .checked_mul(channel_stride_samples)
            .ok_or(SimdDispatchError::IntegerOverflow("通道采样偏移计算"))?;
        channels.push(SoaChannelSlice {
            channel_index: idx,
            byte_offset,
            sample_offset,
            active_bytes: active_bytes_per_channel,
            stride_bytes: channel_stride_bytes,
            padding_bytes: padding_bytes_per_channel,
        });
    }

    let padding_overhead_ratio = if total_allocated_bytes == 0 {
        0.0
    } else {
        ((total_allocated_bytes - total_active_bytes) as f64) / (total_allocated_bytes as f64)
    };

    Ok(SoaBufferPlan {
        channel_count: spec.channel_count,
        frame_count: spec.frame_count,
        sample_bytes,
        requested_alignment_bytes: requested_align,
        effective_stride_alignment_bytes: effective_align,
        channel_stride_samples,
        channel_stride_bytes,
        padding_samples_per_channel,
        padding_bytes_per_channel,
        total_active_bytes,
        total_allocated_bytes,
        padding_overhead_ratio,
        channels,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkloadProfile {
    pub flops_per_sample: f64,
    pub memory_streams: usize,
    pub cpu_clock_ghz: f64,
    pub memory_bandwidth_gbps: f64,
    pub sample_rate_hz: u32,
    pub channel_count: usize,
}

impl WorkloadProfile {
    pub fn validate(&self) -> Result<(), SimdDispatchError> {
        if !self.flops_per_sample.is_finite() || self.flops_per_sample <= 0.0 {
            return Err(SimdDispatchError::InvalidWorkloadParameter(
                "每采样浮点运算量必须为有限正数".to_string(),
            ));
        }
        if self.memory_streams == 0 {
            return Err(SimdDispatchError::InvalidWorkloadParameter(
                "内存读写流数量不能为零".to_string(),
            ));
        }
        if !self.cpu_clock_ghz.is_finite() || self.cpu_clock_ghz <= 0.0 {
            return Err(SimdDispatchError::InvalidWorkloadParameter(
                "处理器主频必须为有限正数".to_string(),
            ));
        }
        if !self.memory_bandwidth_gbps.is_finite() || self.memory_bandwidth_gbps <= 0.0 {
            return Err(SimdDispatchError::InvalidWorkloadParameter(
                "内存带宽必须为有限正数".to_string(),
            ));
        }
        if self.sample_rate_hz == 0 {
            return Err(SimdDispatchError::InvalidWorkloadParameter(
                "采样率不能为零".to_string(),
            ));
        }
        if self.channel_count == 0 {
            return Err(SimdDispatchError::ZeroChannelCount);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThroughputEstimate {
    pub isa: SimdIsa,
    pub effective_isa: SimdIsa,
    pub lanes: usize,
    pub compute_bound_gflops: f64,
    pub memory_bound_gflops: f64,
    pub effective_gflops: f64,
    pub estimated_block_us: f64,
    pub realtime_budget_us: f64,
    pub cpu_load_ratio: f64,
    pub speedup_vs_scalar: f64,
    pub is_memory_bound: bool,
}

pub fn estimate_throughput(
    partition: &BlockPartitionPlan,
    sample_format: SampleFormat,
    workload: &WorkloadProfile,
    scalar_baseline_us: Option<f64>,
) -> Result<ThroughputEstimate, SimdDispatchError> {
    workload.validate()?;
    let total_frames =
        partition.prologue_frames + partition.body_frames + partition.epilogue_frames;
    if total_frames == 0 {
        return Err(SimdDispatchError::EmptyAudioBlock);
    }

    let profile = SimdCapabilityProfile::for_isa(partition.effective_isa);
    let fma_multiplier = if profile.has_fma { 2.0 } else { 1.0 };
    let peak_compute_gflops = workload.cpu_clock_ghz
        * (profile.fma_units_per_core as f64)
        * (partition.lanes as f64)
        * fma_multiplier
        * profile.clock_efficiency_factor;

    let coverage = partition.vector_coverage_ratio.clamp(0.0, 1.0);
    let scalar_portion = 1.0 - coverage;
    let vector_efficiency = if partition.effective_isa == SimdIsa::Scalar {
        1.0
    } else {
        coverage + scalar_portion * SCALAR_TAIL_EFFICIENCY
    };

    let unaligned_factor = if matches!(
        partition.degradation_reason,
        Some(DegradationReason::UnalignedVectorLoadUsed)
    ) {
        UNALIGNED_LOAD_PENALTY
    } else {
        1.0
    };

    let compute_bound_gflops = peak_compute_gflops * vector_efficiency * unaligned_factor;

    let bytes_per_sample = (sample_format.byte_width() * workload.memory_streams) as f64;
    let arithmetic_intensity = workload.flops_per_sample / bytes_per_sample;
    let memory_bound_gflops = workload.memory_bandwidth_gbps * arithmetic_intensity;

    let is_memory_bound = memory_bound_gflops < compute_bound_gflops;
    let effective_gflops = compute_bound_gflops.min(memory_bound_gflops);

    let total_samples = (total_frames as f64) * (workload.channel_count as f64);
    let total_flops = total_samples * workload.flops_per_sample;
    let estimated_block_us = (total_flops / (effective_gflops * 1_000_000_000.0)) * 1_000_000.0;
    let realtime_budget_us =
        ((total_frames as f64) / (workload.sample_rate_hz as f64)) * 1_000_000.0;
    let cpu_load_ratio = estimated_block_us / realtime_budget_us;

    let speedup_vs_scalar = match scalar_baseline_us {
        Some(base) if estimated_block_us > 0.0 => base / estimated_block_us,
        _ => 1.0,
    };

    Ok(ThroughputEstimate {
        isa: partition.requested_isa,
        effective_isa: partition.effective_isa,
        lanes: partition.lanes,
        compute_bound_gflops,
        memory_bound_gflops,
        effective_gflops,
        estimated_block_us,
        realtime_budget_us,
        cpu_load_ratio,
        speedup_vs_scalar,
        is_memory_bound,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveDispatchDecision {
    pub selected_isa: SimdIsa,
    pub partition: BlockPartitionPlan,
    pub soa_layout: SoaBufferPlan,
    pub selected_throughput: ThroughputEstimate,
    pub candidate_estimates: BTreeMap<SimdIsa, ThroughputEstimate>,
    pub avx512_skipped_for_short_block: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveDispatchRequest {
    pub features: CpuFeatureSet,
    pub base_address: usize,
    pub frame_count: usize,
    pub sample_format: SampleFormat,
    pub unroll_factor: usize,
    pub misalignment_policy: MisalignmentPolicy,
    pub pad_to_cache_line: bool,
    pub avoid_avx512_on_short_block: bool,
    pub workload: WorkloadProfile,
}

pub fn plan_adaptive_dispatch(
    request: &AdaptiveDispatchRequest,
) -> Result<AdaptiveDispatchDecision, SimdDispatchError> {
    request.workload.validate()?;
    if request.frame_count == 0 {
        return Err(SimdDispatchError::EmptyAudioBlock);
    }
    validate_unroll_factor(request.unroll_factor)?;

    let supported = request.features.supported_isas();
    let scalar_req = BlockAlignmentRequest {
        base_address: request.base_address,
        frame_count: request.frame_count,
        sample_format: request.sample_format,
        target_alignment: AlignmentBytes::Bytes16,
        isa: SimdIsa::Scalar,
        unroll_factor: request.unroll_factor,
        misalignment_policy: request.misalignment_policy,
        fast_unaligned_load: request.features.fast_unaligned_load,
    };
    let scalar_part = plan_block_alignment(&scalar_req)?;
    let scalar_est =
        estimate_throughput(&scalar_part, request.sample_format, &request.workload, None)?;
    let scalar_us = scalar_est.estimated_block_us;

    let mut candidate_estimates = BTreeMap::new();
    let mut candidate_partitions = BTreeMap::new();
    let mut avx512_skipped = false;

    for isa in supported {
        if isa == SimdIsa::Avx512
            && request.avoid_avx512_on_short_block
            && request.frame_count < AVX512_MIN_RECOMMENDED_FRAMES
        {
            avx512_skipped = true;
            continue;
        }

        let block_req = BlockAlignmentRequest {
            base_address: request.base_address,
            frame_count: request.frame_count,
            sample_format: request.sample_format,
            target_alignment: isa.native_alignment(),
            isa,
            unroll_factor: request.unroll_factor,
            misalignment_policy: request.misalignment_policy,
            fast_unaligned_load: request.features.fast_unaligned_load,
        };

        let partition = match plan_block_alignment(&block_req) {
            Ok(plan) => plan,
            Err(SimdDispatchError::StrictAlignmentViolation { .. })
            | Err(SimdDispatchError::SampleBoundaryMisaligned { .. })
                if isa != SimdIsa::Scalar =>
            {
                continue;
            }
            Err(err) => return Err(err),
        };

        let estimate = estimate_throughput(
            &partition,
            request.sample_format,
            &request.workload,
            Some(scalar_us),
        )?;
        candidate_estimates.insert(isa, estimate);
        candidate_partitions.insert(isa, partition);
    }

    let mut best_isa = SimdIsa::Scalar;
    let mut best_us = scalar_us;
    for (&isa, est) in &candidate_estimates {
        if est.estimated_block_us < best_us {
            best_us = est.estimated_block_us;
            best_isa = isa;
        }
    }

    let selected_partition = match candidate_partitions.remove(&best_isa) {
        Some(plan) => plan,
        None => scalar_part,
    };
    let selected_throughput = match candidate_estimates.get(&best_isa) {
        Some(est) => est.clone(),
        None => scalar_est,
    };

    let soa_spec = SoaBufferSpec {
        channel_count: request.workload.channel_count,
        frame_count: request.frame_count,
        sample_format: request.sample_format,
        alignment: selected_partition.effective_isa.native_alignment(),
        pad_to_cache_line: request.pad_to_cache_line,
    };
    let soa_layout = plan_soa_buffer_layout(&soa_spec)?;

    Ok(AdaptiveDispatchDecision {
        selected_isa: selected_partition.effective_isa,
        partition: selected_partition,
        soa_layout,
        selected_throughput,
        candidate_estimates,
        avx512_skipped_for_short_block: avx512_skipped,
    })
}

#[cfg(test)]
mod tests;
