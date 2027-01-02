use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_CACHE_LINE_BYTES: usize = 64;
const BPS_DENOMINATOR: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SimdIsaProfile {
    Scalar,
    Sse2,
    Avx2,
    Avx512,
    Neon,
}

impl SimdIsaProfile {
    pub fn vector_width_bits(self) -> usize {
        match self {
            Self::Scalar => 32,
            Self::Sse2 => 128,
            Self::Avx2 => 256,
            Self::Avx512 => 512,
            Self::Neon => 128,
        }
    }

    pub fn required_alignment_bytes(self) -> usize {
        match self {
            Self::Scalar => 4,
            Self::Sse2 => 16,
            Self::Avx2 => 32,
            Self::Avx512 => 64,
            Self::Neon => 16,
        }
    }

    pub fn lane_count_f32(self) -> usize {
        self.vector_width_bits() / 32
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Scalar => "标量",
            Self::Sse2 => "SSE2",
            Self::Avx2 => "AVX2",
            Self::Avx512 => "AVX-512",
            Self::Neon => "NEON",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleStorageFormat {
    F32,
    F64,
    I16,
    I32,
}

impl SampleStorageFormat {
    pub fn sample_bytes(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::F64 => 8,
            Self::I16 => 2,
            Self::I32 => 4,
        }
    }

    pub fn lanes_for_isa(self, isa: SimdIsaProfile) -> usize {
        let width_bytes = isa.vector_width_bits() / 8;
        let sample_bytes = self.sample_bytes();
        let lanes = width_bytes / sample_bytes;
        if lanes == 0 { 1 } else { lanes }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::I16 => "i16",
            Self::I32 => "i32",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferLayoutKind {
    Planar,
    Interleaved,
    PackedTiles,
}

impl BufferLayoutKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Planar => "平面布局",
            Self::Interleaved => "交错布局",
            Self::PackedTiles => "分块打包布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentRiskLevel {
    Compliant,
    TailPaddingHeavy,
    UnalignedFallback,
    OverBudget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimdSpecError {
    EmptyGraph,
    EmptyNodeId,
    DuplicateNodeId {
        node_id: String,
    },
    ZeroChannels {
        node_id: String,
    },
    ZeroFrames {
        node_id: String,
    },
    NonPowerOfTwoFrames {
        node_id: String,
        frames_per_block: usize,
    },
    DisallowedIsa {
        node_id: String,
        isa: SimdIsaProfile,
    },
    InvalidAlignment {
        scope: String,
        alignment_bytes: usize,
    },
    AlignmentBelowIsa {
        node_id: String,
        actual: usize,
        required: usize,
    },
    BaseOffsetMisaligned {
        node_id: String,
        base_offset_bytes: usize,
        alignment_bytes: usize,
    },
    StrideBelowRowBytes {
        node_id: String,
        stride_bytes: usize,
        min_row_bytes: usize,
    },
    StrideMisaligned {
        node_id: String,
        stride_bytes: usize,
        alignment_bytes: usize,
    },
    InvalidTileWidth {
        node_id: String,
        tile_lanes: usize,
        expected_lanes: usize,
    },
    InvalidPaddingRatio {
        padding_bps: u32,
    },
    EmptyAllowedIsas,
    ZeroBudgetLimit {
        scope: String,
    },
    ArithmeticOverflow {
        scope: String,
    },
    PaddingBytesExceeded {
        node_id: String,
        padding_bytes: usize,
        limit_bytes: usize,
    },
    PaddingRatioExceeded {
        node_id: String,
        padding_bps: u32,
        limit_bps: u32,
    },
    BudgetExceeded {
        scope: String,
        used_bytes: usize,
        limit_bytes: usize,
    },
}

impl fmt::Display for SimdSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGraph => write!(f, "音频图节点清单为空，无法执行对齐与预算校验"),
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::DuplicateNodeId { node_id } => write!(f, "存在重复的音频图节点标识：{}", node_id),
            Self::ZeroChannels { node_id } => write!(f, "节点 {} 的声道数必须大于零", node_id),
            Self::ZeroFrames { node_id } => write!(f, "节点 {} 的块帧数必须大于零", node_id),
            Self::NonPowerOfTwoFrames {
                node_id,
                frames_per_block,
            } => write!(
                f,
                "节点 {} 的块帧数 {} 不是二的幂次",
                node_id, frames_per_block
            ),
            Self::DisallowedIsa { node_id, isa } => write!(
                f,
                "节点 {} 使用的指令集 {} 不在策略允许集合内",
                node_id,
                isa.label()
            ),
            Self::InvalidAlignment {
                scope,
                alignment_bytes,
            } => write!(
                f,
                "{} 的对齐字节数 {} 非法，必须为非零二的幂次",
                scope, alignment_bytes
            ),
            Self::AlignmentBelowIsa {
                node_id,
                actual,
                required,
            } => write!(
                f,
                "节点 {} 请求的对齐字节数 {} 低于指令集要求 {}",
                node_id, actual, required
            ),
            Self::BaseOffsetMisaligned {
                node_id,
                base_offset_bytes,
                alignment_bytes,
            } => write!(
                f,
                "节点 {} 的基址偏移 {} 字节未按 {} 字节对齐",
                node_id, base_offset_bytes, alignment_bytes
            ),
            Self::StrideBelowRowBytes {
                node_id,
                stride_bytes,
                min_row_bytes,
            } => write!(
                f,
                "节点 {} 的显式步幅 {} 字节小于最小有效行字节数 {}",
                node_id, stride_bytes, min_row_bytes
            ),
            Self::StrideMisaligned {
                node_id,
                stride_bytes,
                alignment_bytes,
            } => write!(
                f,
                "节点 {} 的显式步幅 {} 字节未按 {} 字节对齐",
                node_id, stride_bytes, alignment_bytes
            ),
            Self::InvalidTileWidth {
                node_id,
                tile_lanes,
                expected_lanes,
            } => write!(
                f,
                "节点 {} 的分块通道宽度 {} 与指令集期望宽度 {} 不一致",
                node_id, tile_lanes, expected_lanes
            ),
            Self::InvalidPaddingRatio { padding_bps } => write!(
                f,
                "填充率阈值 {} 万分比非法，不得超过 {}",
                padding_bps, BPS_DENOMINATOR
            ),
            Self::EmptyAllowedIsas => write!(f, "策略允许的指令集集合不能为空"),
            Self::ZeroBudgetLimit { scope } => write!(f, "{} 的预算上限必须大于零", scope),
            Self::ArithmeticOverflow { scope } => write!(f, "{} 计算发生整数溢出", scope),
            Self::PaddingBytesExceeded {
                node_id,
                padding_bytes,
                limit_bytes,
            } => write!(
                f,
                "节点 {} 的填充开销 {} 字节超出单节点上限 {} 字节",
                node_id, padding_bytes, limit_bytes
            ),
            Self::PaddingRatioExceeded {
                node_id,
                padding_bps,
                limit_bps,
            } => write!(
                f,
                "节点 {} 的填充率 {} 万分比超出上限 {} 万分比",
                node_id, padding_bps, limit_bps
            ),
            Self::BudgetExceeded {
                scope,
                used_bytes,
                limit_bytes,
            } => write!(
                f,
                "{} 占用 {} 字节，超出预算上限 {} 字节",
                scope, used_bytes, limit_bytes
            ),
        }
    }
}

impl std::error::Error for SimdSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimdBudgetPolicy {
    pub allowed_isas: BTreeSet<SimdIsaProfile>,
    pub max_node_bytes: usize,
    pub max_total_bytes: usize,
    pub max_padding_bytes_per_node: usize,
    pub max_padding_bps: u32,
    pub require_cache_line_stride: bool,
    pub cache_line_bytes: usize,
    pub enforce_power_of_two_frames: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferAlignmentSpec {
    pub node_id: String,
    pub isa: SimdIsaProfile,
    pub format: SampleStorageFormat,
    pub layout: BufferLayoutKind,
    pub channels: usize,
    pub frames_per_block: usize,
    pub requested_alignment_bytes: usize,
    pub base_offset_bytes: usize,
    pub explicit_stride_bytes: Option<usize>,
    pub tile_lanes: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeAlignmentReport {
    pub node_id: String,
    pub isa: SimdIsaProfile,
    pub format: SampleStorageFormat,
    pub layout: BufferLayoutKind,
    pub effective_lanes: usize,
    pub effective_alignment_bytes: usize,
    pub vector_iterations: usize,
    pub tail_scalar_elements: usize,
    pub active_bytes: usize,
    pub row_stride_bytes: usize,
    pub row_count: usize,
    pub padded_total_bytes: usize,
    pub padding_bytes: usize,
    pub padding_bps: u32,
    pub risk_level: AlignmentRiskLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphSimdAuditReport {
    pub node_reports: BTreeMap<String, NodeAlignmentReport>,
    pub isa_counts: BTreeMap<SimdIsaProfile, usize>,
    pub total_active_bytes: usize,
    pub total_padded_bytes: usize,
    pub total_padding_bytes: usize,
    pub overall_padding_bps: u32,
    pub max_node_padded_bytes: usize,
    pub worst_risk_level: AlignmentRiskLevel,
    pub tail_nodes: BTreeSet<String>,
}

pub fn default_realtime_policy() -> SimdBudgetPolicy {
    let mut allowed_isas = BTreeSet::new();
    allowed_isas.insert(SimdIsaProfile::Scalar);
    allowed_isas.insert(SimdIsaProfile::Sse2);
    allowed_isas.insert(SimdIsaProfile::Avx2);
    allowed_isas.insert(SimdIsaProfile::Neon);
    SimdBudgetPolicy {
        allowed_isas,
        max_node_bytes: 256 * 1024,
        max_total_bytes: 4 * 1024 * 1024,
        max_padding_bytes_per_node: 16 * 1024,
        max_padding_bps: 2_500,
        require_cache_line_stride: false,
        cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
        enforce_power_of_two_frames: true,
    }
}

pub fn is_power_of_two_nonzero(value: usize) -> bool {
    value != 0 && value.is_power_of_two()
}

pub fn align_up(value: usize, alignment: usize) -> Option<usize> {
    if !is_power_of_two_nonzero(alignment) {
        return None;
    }
    let mask = alignment - 1;
    value.checked_add(mask).map(|v| v & !mask)
}

pub fn recommended_stride_bytes(
    min_row_bytes: usize,
    alignment_bytes: usize,
    cache_line_bytes: Option<usize>,
) -> Option<usize> {
    let target_alignment = match cache_line_bytes {
        Some(line) => {
            if !is_power_of_two_nonzero(line) || !is_power_of_two_nonzero(alignment_bytes) {
                return None;
            }
            alignment_bytes.max(line)
        }
        None => alignment_bytes,
    };
    align_up(min_row_bytes, target_alignment)
}

pub fn compute_padding_bps(padding_bytes: usize, padded_total_bytes: usize) -> u32 {
    if padded_total_bytes == 0 {
        return 0;
    }
    let scaled = (padding_bytes as u128).saturating_mul(BPS_DENOMINATOR as u128);
    let bps = scaled / (padded_total_bytes as u128);
    if bps > BPS_DENOMINATOR as u128 {
        BPS_DENOMINATOR as u32
    } else {
        bps as u32
    }
}

pub fn validate_policy(policy: &SimdBudgetPolicy) -> Result<(), SimdSpecError> {
    if policy.allowed_isas.is_empty() {
        return Err(SimdSpecError::EmptyAllowedIsas);
    }
    if policy.max_node_bytes == 0 {
        return Err(SimdSpecError::ZeroBudgetLimit {
            scope: String::from("单节点缓冲"),
        });
    }
    if policy.max_total_bytes == 0 {
        return Err(SimdSpecError::ZeroBudgetLimit {
            scope: String::from("整图总缓冲"),
        });
    }
    if policy.max_total_bytes < policy.max_node_bytes {
        return Err(SimdSpecError::BudgetExceeded {
            scope: String::from("策略单节点上限"),
            used_bytes: policy.max_node_bytes,
            limit_bytes: policy.max_total_bytes,
        });
    }
    if policy.max_padding_bps > BPS_DENOMINATOR as u32 {
        return Err(SimdSpecError::InvalidPaddingRatio {
            padding_bps: policy.max_padding_bps,
        });
    }
    if policy.require_cache_line_stride && !is_power_of_two_nonzero(policy.cache_line_bytes) {
        return Err(SimdSpecError::InvalidAlignment {
            scope: String::from("策略缓存行"),
            alignment_bytes: policy.cache_line_bytes,
        });
    }
    Ok(())
}

pub fn evaluate_node_alignment(
    spec: &BufferAlignmentSpec,
    policy: &SimdBudgetPolicy,
) -> Result<NodeAlignmentReport, SimdSpecError> {
    validate_policy(policy)?;

    if spec.node_id.trim().is_empty() {
        return Err(SimdSpecError::EmptyNodeId);
    }
    if !policy.allowed_isas.contains(&spec.isa) {
        return Err(SimdSpecError::DisallowedIsa {
            node_id: spec.node_id.clone(),
            isa: spec.isa,
        });
    }
    if spec.channels == 0 {
        return Err(SimdSpecError::ZeroChannels {
            node_id: spec.node_id.clone(),
        });
    }
    if spec.frames_per_block == 0 {
        return Err(SimdSpecError::ZeroFrames {
            node_id: spec.node_id.clone(),
        });
    }
    if policy.enforce_power_of_two_frames && !is_power_of_two_nonzero(spec.frames_per_block) {
        return Err(SimdSpecError::NonPowerOfTwoFrames {
            node_id: spec.node_id.clone(),
            frames_per_block: spec.frames_per_block,
        });
    }

    let required_alignment = spec
        .isa
        .required_alignment_bytes()
        .max(spec.format.sample_bytes());
    if !is_power_of_two_nonzero(spec.requested_alignment_bytes) {
        return Err(SimdSpecError::InvalidAlignment {
            scope: format!("节点 {}", spec.node_id),
            alignment_bytes: spec.requested_alignment_bytes,
        });
    }
    if spec.requested_alignment_bytes < required_alignment {
        return Err(SimdSpecError::AlignmentBelowIsa {
            node_id: spec.node_id.clone(),
            actual: spec.requested_alignment_bytes,
            required: required_alignment,
        });
    }
    if !spec
        .base_offset_bytes
        .is_multiple_of(spec.requested_alignment_bytes)
    {
        return Err(SimdSpecError::BaseOffsetMisaligned {
            node_id: spec.node_id.clone(),
            base_offset_bytes: spec.base_offset_bytes,
            alignment_bytes: spec.requested_alignment_bytes,
        });
    }

    let expected_lanes = spec.format.lanes_for_isa(spec.isa);
    let effective_lanes = match (spec.layout, spec.tile_lanes) {
        (BufferLayoutKind::PackedTiles, Some(lanes)) => {
            if lanes != expected_lanes {
                return Err(SimdSpecError::InvalidTileWidth {
                    node_id: spec.node_id.clone(),
                    tile_lanes: lanes,
                    expected_lanes,
                });
            }
            lanes
        }
        (BufferLayoutKind::PackedTiles, None) => expected_lanes,
        (_, Some(lanes)) => {
            if lanes != expected_lanes {
                return Err(SimdSpecError::InvalidTileWidth {
                    node_id: spec.node_id.clone(),
                    tile_lanes: lanes,
                    expected_lanes,
                });
            }
            lanes
        }
        (_, None) => expected_lanes,
    };

    let stride_alignment = if policy.require_cache_line_stride {
        spec.requested_alignment_bytes.max(policy.cache_line_bytes)
    } else {
        spec.requested_alignment_bytes
    };

    let sample_bytes = spec.format.sample_bytes();
    let total_samples = spec
        .channels
        .checked_mul(spec.frames_per_block)
        .ok_or_else(|| SimdSpecError::ArithmeticOverflow {
            scope: format!("节点 {} 总采样数", spec.node_id),
        })?;
    let active_bytes = total_samples.checked_mul(sample_bytes).ok_or_else(|| {
        SimdSpecError::ArithmeticOverflow {
            scope: format!("节点 {} 有效字节数", spec.node_id),
        }
    })?;

    let (row_count, row_elements, min_row_bytes) = match spec.layout {
        BufferLayoutKind::Planar => {
            let min_bytes = spec
                .frames_per_block
                .checked_mul(sample_bytes)
                .ok_or_else(|| SimdSpecError::ArithmeticOverflow {
                    scope: format!("节点 {} 平面行字节数", spec.node_id),
                })?;
            (spec.channels, spec.frames_per_block, min_bytes)
        }
        BufferLayoutKind::Interleaved => (1, total_samples, active_bytes),
        BufferLayoutKind::PackedTiles => {
            let tiles = spec.channels.div_ceil(effective_lanes);
            let min_tile_row_elems = spec
                .frames_per_block
                .checked_mul(effective_lanes)
                .ok_or_else(|| SimdSpecError::ArithmeticOverflow {
                    scope: format!("节点 {} 分块元素数", spec.node_id),
                })?;
            let min_bytes = min_tile_row_elems
                .checked_mul(sample_bytes)
                .ok_or_else(|| SimdSpecError::ArithmeticOverflow {
                    scope: format!("节点 {} 分块行字节数", spec.node_id),
                })?;
            (tiles, min_tile_row_elems, min_bytes)
        }
    };

    let row_stride_bytes = match spec.explicit_stride_bytes {
        Some(stride) => {
            if stride < min_row_bytes {
                return Err(SimdSpecError::StrideBelowRowBytes {
                    node_id: spec.node_id.clone(),
                    stride_bytes: stride,
                    min_row_bytes,
                });
            }
            if !stride.is_multiple_of(stride_alignment) {
                return Err(SimdSpecError::StrideMisaligned {
                    node_id: spec.node_id.clone(),
                    stride_bytes: stride,
                    alignment_bytes: stride_alignment,
                });
            }
            stride
        }
        None => align_up(min_row_bytes, stride_alignment).ok_or_else(|| {
            SimdSpecError::ArithmeticOverflow {
                scope: format!("节点 {} 步幅对齐", spec.node_id),
            }
        })?,
    };

    let padded_total_bytes = row_count.checked_mul(row_stride_bytes).ok_or_else(|| {
        SimdSpecError::ArithmeticOverflow {
            scope: format!("节点 {} 总分配字节数", spec.node_id),
        }
    })?;
    let padding_bytes = padded_total_bytes.saturating_sub(active_bytes);
    let padding_bps = compute_padding_bps(padding_bytes, padded_total_bytes);

    if padded_total_bytes > policy.max_node_bytes {
        return Err(SimdSpecError::BudgetExceeded {
            scope: format!("节点 {}", spec.node_id),
            used_bytes: padded_total_bytes,
            limit_bytes: policy.max_node_bytes,
        });
    }
    if padding_bytes > policy.max_padding_bytes_per_node {
        return Err(SimdSpecError::PaddingBytesExceeded {
            node_id: spec.node_id.clone(),
            padding_bytes,
            limit_bytes: policy.max_padding_bytes_per_node,
        });
    }
    if padding_bps > policy.max_padding_bps {
        return Err(SimdSpecError::PaddingRatioExceeded {
            node_id: spec.node_id.clone(),
            padding_bps,
            limit_bps: policy.max_padding_bps,
        });
    }

    let vector_iterations = row_elements / effective_lanes;
    let tail_scalar_elements = row_elements % effective_lanes;

    let risk_level = if padded_total_bytes > policy.max_node_bytes {
        AlignmentRiskLevel::OverBudget
    } else if spec.isa == SimdIsaProfile::Scalar {
        AlignmentRiskLevel::UnalignedFallback
    } else if tail_scalar_elements > 0 || padding_bps >= (policy.max_padding_bps / 2).max(1) {
        AlignmentRiskLevel::TailPaddingHeavy
    } else {
        AlignmentRiskLevel::Compliant
    };

    Ok(NodeAlignmentReport {
        node_id: spec.node_id.clone(),
        isa: spec.isa,
        format: spec.format,
        layout: spec.layout,
        effective_lanes,
        effective_alignment_bytes: spec.requested_alignment_bytes,
        vector_iterations,
        tail_scalar_elements,
        active_bytes,
        row_stride_bytes,
        row_count,
        padded_total_bytes,
        padding_bytes,
        padding_bps,
        risk_level,
    })
}

pub fn audit_graph_simd_budget(
    specs: &[BufferAlignmentSpec],
    policy: &SimdBudgetPolicy,
) -> Result<GraphSimdAuditReport, SimdSpecError> {
    validate_policy(policy)?;
    if specs.is_empty() {
        return Err(SimdSpecError::EmptyGraph);
    }

    let mut node_reports = BTreeMap::new();
    let mut isa_counts = BTreeMap::new();
    let mut tail_nodes = BTreeSet::new();
    let mut total_active_bytes: usize = 0;
    let mut total_padded_bytes: usize = 0;
    let mut max_node_padded_bytes: usize = 0;
    let mut worst_risk_level = AlignmentRiskLevel::Compliant;

    for spec in specs {
        let report = evaluate_node_alignment(spec, policy)?;
        if node_reports.contains_key(&report.node_id) {
            return Err(SimdSpecError::DuplicateNodeId {
                node_id: report.node_id,
            });
        }
        *isa_counts.entry(report.isa).or_insert(0) += 1;
        if report.tail_scalar_elements > 0 {
            tail_nodes.insert(report.node_id.clone());
        }
        total_active_bytes = total_active_bytes
            .checked_add(report.active_bytes)
            .ok_or_else(|| SimdSpecError::ArithmeticOverflow {
                scope: String::from("整图有效字节数"),
            })?;
        total_padded_bytes = total_padded_bytes
            .checked_add(report.padded_total_bytes)
            .ok_or_else(|| SimdSpecError::ArithmeticOverflow {
                scope: String::from("整图分配字节数"),
            })?;
        if report.padded_total_bytes > max_node_padded_bytes {
            max_node_padded_bytes = report.padded_total_bytes;
        }
        if report.risk_level > worst_risk_level {
            worst_risk_level = report.risk_level;
        }
        node_reports.insert(report.node_id.clone(), report);
    }

    if total_padded_bytes > policy.max_total_bytes {
        return Err(SimdSpecError::BudgetExceeded {
            scope: String::from("整图总缓冲"),
            used_bytes: total_padded_bytes,
            limit_bytes: policy.max_total_bytes,
        });
    }

    let total_padding_bytes = total_padded_bytes.saturating_sub(total_active_bytes);
    let overall_padding_bps = compute_padding_bps(total_padding_bytes, total_padded_bytes);

    Ok(GraphSimdAuditReport {
        node_reports,
        isa_counts,
        total_active_bytes,
        total_padded_bytes,
        total_padding_bytes,
        overall_padding_bps,
        max_node_padded_bytes,
        worst_risk_level,
        tail_nodes,
    })
}

#[cfg(test)]
mod tests;
