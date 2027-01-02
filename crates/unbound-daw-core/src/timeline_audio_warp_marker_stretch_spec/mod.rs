use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const RATIO_EPSILON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpAlgorithmProfile {
    TransientBeats,
    MelodicTones,
    PolyphonicComplex,
    TextureGranular,
}

impl WarpAlgorithmProfile {
    pub fn code(self) -> &'static str {
        match self {
            Self::TransientBeats => "transient_beats",
            Self::MelodicTones => "melodic_tones",
            Self::PolyphonicComplex => "polyphonic_complex",
            Self::TextureGranular => "texture_granular",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw {
            "transient_beats" => Some(Self::TransientBeats),
            "melodic_tones" => Some(Self::MelodicTones),
            "polyphonic_complex" => Some(Self::PolyphonicComplex),
            "texture_granular" => Some(Self::TextureGranular),
            _ => None,
        }
    }

    pub fn default_bounds(self) -> StretchRatioBounds {
        match self {
            Self::TransientBeats => StretchRatioBounds {
                min_ratio: 0.5,
                max_ratio: 2.0,
                max_adjacent_jump_ratio: 1.75,
                min_source_span: 1e-4,
                min_target_span: 1e-4,
                warn_low_ratio: 0.7,
                warn_high_ratio: 1.5,
            },
            Self::MelodicTones => StretchRatioBounds {
                min_ratio: 0.65,
                max_ratio: 1.6,
                max_adjacent_jump_ratio: 1.5,
                min_source_span: 1e-4,
                min_target_span: 1e-4,
                warn_low_ratio: 0.8,
                warn_high_ratio: 1.35,
            },
            Self::PolyphonicComplex => StretchRatioBounds {
                min_ratio: 0.5,
                max_ratio: 2.5,
                max_adjacent_jump_ratio: 2.0,
                min_source_span: 1e-4,
                min_target_span: 1e-4,
                warn_low_ratio: 0.75,
                warn_high_ratio: 1.6,
            },
            Self::TextureGranular => StretchRatioBounds {
                min_ratio: 0.25,
                max_ratio: 4.0,
                max_adjacent_jump_ratio: 3.0,
                min_source_span: 1e-4,
                min_target_span: 1e-4,
                warn_low_ratio: 0.5,
                warn_high_ratio: 2.5,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeMappingUnit {
    Samples,
    Beats,
    Microseconds,
}

impl TimeMappingUnit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Samples => "samples",
            Self::Beats => "beats",
            Self::Microseconds => "microseconds",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw {
            "samples" => Some(Self::Samples),
            "beats" => Some(Self::Beats),
            "microseconds" => Some(Self::Microseconds),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpAnchorKind {
    ClipStart,
    Transient,
    UserMarker,
    ClipEnd,
}

impl WarpAnchorKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::ClipStart => "clip_start",
            Self::Transient => "transient",
            Self::UserMarker => "user_marker",
            Self::ClipEnd => "clip_end",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpOverlimitPolicy {
    Reject,
    ClampRatioPreserveStart,
    FlagAndKeep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StretchRatioBounds {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub max_adjacent_jump_ratio: f64,
    pub min_source_span: f64,
    pub min_target_span: f64,
    pub warn_low_ratio: f64,
    pub warn_high_ratio: f64,
}

impl StretchRatioBounds {
    pub fn validate(&self) -> Result<(), WarpSpecError> {
        if !self.min_ratio.is_finite()
            || !self.max_ratio.is_finite()
            || self.min_ratio <= 0.0
            || self.max_ratio <= 0.0
            || self.min_ratio > self.max_ratio
        {
            return Err(WarpSpecError::InvalidBounds {
                detail: String::from("拉伸倍率上下限必须为有限正数且下限不得大于上限"),
            });
        }
        if !self.max_adjacent_jump_ratio.is_finite() || self.max_adjacent_jump_ratio < 1.0 {
            return Err(WarpSpecError::InvalidBounds {
                detail: String::from("相邻分段倍率跳变上限必须为有限数值且不小于 1.0"),
            });
        }
        if !self.min_source_span.is_finite()
            || !self.min_target_span.is_finite()
            || self.min_source_span <= 0.0
            || self.min_target_span <= 0.0
        {
            return Err(WarpSpecError::InvalidBounds {
                detail: String::from("最小源跨度与目标跨度必须为有限正数"),
            });
        }
        if !self.warn_low_ratio.is_finite()
            || !self.warn_high_ratio.is_finite()
            || self.warn_low_ratio < self.min_ratio
            || self.warn_high_ratio > self.max_ratio
            || self.warn_low_ratio > self.warn_high_ratio
        {
            return Err(WarpSpecError::InvalidBounds {
                detail: String::from("告警倍率阈值必须落在合法上下限区间内且低阈值不得大于高阈值"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpMarker {
    pub marker_id: u64,
    pub source_pos: f64,
    pub target_pos: f64,
    pub kind: WarpAnchorKind,
    pub transient_confidence: f64,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpSegment {
    pub segment_index: usize,
    pub start_marker_id: u64,
    pub end_marker_id: u64,
    pub source_start: f64,
    pub source_end: f64,
    pub target_start: f64,
    pub target_end: f64,
    pub source_span: f64,
    pub target_span: f64,
    pub stretch_ratio: f64,
    pub playback_rate: f64,
    pub clamped: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpDiagnostic {
    pub severity: DiagnosticSeverity,
    pub segment_index: Option<usize>,
    pub marker_id: Option<u64>,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WarpSpecError {
    EmptyClipId,
    InsufficientMarkers {
        count: usize,
    },
    DuplicateMarkerId {
        marker_id: u64,
    },
    NonFiniteCoordinate {
        marker_id: u64,
    },
    InvalidTransientConfidence {
        marker_id: u64,
        confidence: f64,
    },
    InvalidBounds {
        detail: String,
    },
    InvalidBoundaryAnchor {
        detail: String,
    },
    NonMonotonicSource {
        marker_id: u64,
        prev: f64,
        curr: f64,
    },
    NonMonotonicTarget {
        marker_id: u64,
        prev: f64,
        curr: f64,
    },
    SpanTooSmall {
        segment_index: usize,
        is_source: bool,
        span: f64,
        min_span: f64,
    },
    RatioOutOfBounds {
        segment_index: usize,
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    AdjacentRatioJumpExceeded {
        segment_index: usize,
        jump_ratio: f64,
        limit: f64,
    },
    DuplicateClipRegistration {
        clip_id: String,
    },
    ClipNotFound {
        clip_id: String,
    },
    ManifestInvalid {
        detail: String,
    },
}

impl WarpSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyClipId => String::from("音频片段标识不能为空"),
            Self::InsufficientMarkers { count } => {
                format!("弹力伸缩锚点数量不足：当前 {} 个，至少需要 2 个", count)
            }
            Self::DuplicateMarkerId { marker_id } => {
                format!("检测到重复的锚点标识：{}", marker_id)
            }
            Self::NonFiniteCoordinate { marker_id } => {
                format!("锚点 {} 的源位置或目标位置包含非有限数值", marker_id)
            }
            Self::InvalidTransientConfidence {
                marker_id,
                confidence,
            } => {
                format!(
                    "锚点 {} 的瞬态置信度 {} 无效，必须在 0.0 到 1.0 之间",
                    marker_id, confidence
                )
            }
            Self::InvalidBounds { detail } => format!("伸缩倍率约束无效：{}", detail),
            Self::InvalidBoundaryAnchor { detail } => format!("边界锚点配置无效：{}", detail),
            Self::NonMonotonicSource {
                marker_id,
                prev,
                curr,
            } => {
                format!(
                    "锚点 {} 破坏源时间严格单调性：前一位置 {} >= 当前位置 {}",
                    marker_id, prev, curr
                )
            }
            Self::NonMonotonicTarget {
                marker_id,
                prev,
                curr,
            } => {
                format!(
                    "锚点 {} 破坏目标时间严格单调性：前一位置 {} >= 当前位置 {}",
                    marker_id, prev, curr
                )
            }
            Self::SpanTooSmall {
                segment_index,
                is_source,
                span,
                min_span,
            } => {
                let kind = if *is_source { "源" } else { "目标" };
                format!(
                    "分段 {} 的{}时间跨度 {} 小于最小允许值 {}",
                    segment_index, kind, span, min_span
                )
            }
            Self::RatioOutOfBounds {
                segment_index,
                ratio,
                min_ratio,
                max_ratio,
            } => {
                format!(
                    "分段 {} 的拉伸倍率 {} 超出允许区间 [{}, {}]",
                    segment_index, ratio, min_ratio, max_ratio
                )
            }
            Self::AdjacentRatioJumpExceeded {
                segment_index,
                jump_ratio,
                limit,
            } => {
                format!(
                    "分段 {} 与前一段的拉伸倍率跳变比 {} 超过上限 {}",
                    segment_index, jump_ratio, limit
                )
            }
            Self::DuplicateClipRegistration { clip_id } => {
                format!("音频片段 {} 已存在于注册表中，拒绝重复登记", clip_id)
            }
            Self::ClipNotFound { clip_id } => {
                format!("未在注册表中找到音频片段 {}", clip_id)
            }
            Self::ManifestInvalid { detail } => format!("弹力伸缩清单校验失败：{}", detail),
        }
    }
}

impl fmt::Display for WarpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for WarpSpecError {}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpMapSpec {
    pub clip_id: String,
    pub unit: TimeMappingUnit,
    pub profile: WarpAlgorithmProfile,
    pub bounds: StretchRatioBounds,
    pub markers: Vec<WarpMarker>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValidatedWarpPlan {
    pub clip_id: String,
    pub unit: TimeMappingUnit,
    pub profile: WarpAlgorithmProfile,
    pub bounds: StretchRatioBounds,
    pub markers: Vec<WarpMarker>,
    pub segments: Vec<WarpSegment>,
    pub diagnostics: Vec<WarpDiagnostic>,
    pub clamped_segment_count: usize,
    pub min_effective_ratio: f64,
    pub max_effective_ratio: f64,
}

impl ValidatedWarpPlan {
    pub fn total_source_span(&self) -> f64 {
        match (self.markers.first(), self.markers.last()) {
            (Some(first), Some(last)) => last.source_pos - first.source_pos,
            _ => 0.0,
        }
    }

    pub fn total_target_span(&self) -> f64 {
        match (self.markers.first(), self.markers.last()) {
            (Some(first), Some(last)) => last.target_pos - first.target_pos,
            _ => 0.0,
        }
    }

    pub fn map_source_to_target(&self, source_pos: f64) -> Option<f64> {
        if !source_pos.is_finite() || self.segments.is_empty() {
            return None;
        }
        let first = self.segments.first()?;
        let last = self.segments.last()?;
        if source_pos < first.source_start || source_pos > last.source_end {
            return None;
        }
        for seg in &self.segments {
            if source_pos <= seg.source_end {
                let offset = source_pos - seg.source_start;
                return Some(seg.target_start + offset * seg.stretch_ratio);
            }
        }
        Some(last.target_end)
    }

    pub fn map_target_to_source(&self, target_pos: f64) -> Option<f64> {
        if !target_pos.is_finite() || self.segments.is_empty() {
            return None;
        }
        let first = self.segments.first()?;
        let last = self.segments.last()?;
        if target_pos < first.target_start || target_pos > last.target_end {
            return None;
        }
        for seg in &self.segments {
            if target_pos <= seg.target_end {
                let offset = target_pos - seg.target_start;
                return Some(seg.source_start + offset * seg.playback_rate);
            }
        }
        Some(last.source_end)
    }

    pub fn local_stretch_ratio_at_source(&self, source_pos: f64) -> Option<f64> {
        if !source_pos.is_finite() || self.segments.is_empty() {
            return None;
        }
        let first = self.segments.first()?;
        let last = self.segments.last()?;
        if source_pos < first.source_start || source_pos > last.source_end {
            return None;
        }
        for seg in &self.segments {
            if source_pos <= seg.source_end {
                return Some(seg.stretch_ratio);
            }
        }
        Some(last.stretch_ratio)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv_update_str(&mut hash, &self.clip_id);
        fnv_update_str(&mut hash, self.unit.code());
        fnv_update_str(&mut hash, self.profile.code());
        fnv_update_u64(&mut hash, self.markers.len() as u64);
        for seg in &self.segments {
            fnv_update_u64(&mut hash, seg.start_marker_id);
            fnv_update_u64(&mut hash, seg.end_marker_id);
            fnv_update_u64(&mut hash, seg.source_start.to_bits());
            fnv_update_u64(&mut hash, seg.source_end.to_bits());
            fnv_update_u64(&mut hash, seg.target_start.to_bits());
            fnv_update_u64(&mut hash, seg.target_end.to_bits());
            fnv_update_u64(&mut hash, seg.stretch_ratio.to_bits());
            fnv_update_byte(&mut hash, if seg.clamped { 1 } else { 0 });
        }
        hash
    }

    pub fn export_manifest(&self) -> String {
        let fp = self.fingerprint_fnv1a64();
        let mut out = String::new();
        out.push_str(&format!(
            "WARP_SPEC_V1|clip={}|unit={}|profile={}|markers={}|segments={}|clamped={}|fp={:016x}\n",
            self.clip_id,
            self.unit.code(),
            self.profile.code(),
            self.markers.len(),
            self.segments.len(),
            self.clamped_segment_count,
            fp
        ));
        for seg in &self.segments {
            out.push_str(&format!(
                "SEG|idx={}|s_id={}|e_id={}|src={:.6}..{:.6}|dst={:.6}..{:.6}|ratio={:.6}|clamped={}\n",
                seg.segment_index,
                seg.start_marker_id,
                seg.end_marker_id,
                seg.source_start,
                seg.source_end,
                seg.target_start,
                seg.target_end,
                seg.stretch_ratio,
                if seg.clamped { 1 } else { 0 }
            ));
        }
        out
    }
}

pub fn verify_manifest(manifest: &str) -> Result<u64, WarpSpecError> {
    let mut lines = manifest.lines();
    let header = lines.next().ok_or_else(|| WarpSpecError::ManifestInvalid {
        detail: String::from("清单内容为空"),
    })?;
    if !header.starts_with("WARP_SPEC_V1|") {
        return Err(WarpSpecError::ManifestInvalid {
            detail: String::from("清单头版本标识不匹配"),
        });
    }
    let mut fields = BTreeMap::new();
    for item in header.split('|').skip(1) {
        if let Some((k, v)) = item.split_once('=') {
            fields.insert(k, v);
        }
    }
    let unit_raw = fields
        .get("unit")
        .copied()
        .ok_or_else(|| WarpSpecError::ManifestInvalid {
            detail: String::from("清单缺少时间单位字段"),
        })?;
    if TimeMappingUnit::from_code(unit_raw).is_none() {
        return Err(WarpSpecError::ManifestInvalid {
            detail: format!("清单时间单位未知：{}", unit_raw),
        });
    }
    let profile_raw =
        fields
            .get("profile")
            .copied()
            .ok_or_else(|| WarpSpecError::ManifestInvalid {
                detail: String::from("清单缺少算法档位字段"),
            })?;
    if WarpAlgorithmProfile::from_code(profile_raw).is_none() {
        return Err(WarpSpecError::ManifestInvalid {
            detail: format!("清单算法档位未知：{}", profile_raw),
        });
    }
    let expected_segs: usize = fields
        .get("segments")
        .ok_or_else(|| WarpSpecError::ManifestInvalid {
            detail: String::from("清单缺少分段数量字段"),
        })?
        .parse()
        .map_err(|_| WarpSpecError::ManifestInvalid {
            detail: String::from("清单分段数量无法解析为整数"),
        })?;
    let fp_hex = fields
        .get("fp")
        .copied()
        .ok_or_else(|| WarpSpecError::ManifestInvalid {
            detail: String::from("清单缺少指纹字段"),
        })?;
    if fp_hex.len() != 16 {
        return Err(WarpSpecError::ManifestInvalid {
            detail: String::from("清单指纹长度必须为 16 位十六进制字符"),
        });
    }
    let fp = u64::from_str_radix(fp_hex, 16).map_err(|_| WarpSpecError::ManifestInvalid {
        detail: String::from("清单指纹不是合法的十六进制数"),
    })?;
    let mut actual_segs = 0usize;
    for line in lines {
        if !line.starts_with("SEG|") {
            return Err(WarpSpecError::ManifestInvalid {
                detail: String::from("清单包含非法的分段记录行"),
            });
        }
        actual_segs += 1;
    }
    if actual_segs != expected_segs {
        return Err(WarpSpecError::ManifestInvalid {
            detail: format!(
                "清单分段数量不一致：声明 {} 段，实际 {} 段",
                expected_segs, actual_segs
            ),
        });
    }
    Ok(fp)
}

pub fn validate_warp_map(
    spec: &WarpMapSpec,
    policy: WarpOverlimitPolicy,
) -> Result<ValidatedWarpPlan, WarpSpecError> {
    if spec.clip_id.trim().is_empty() {
        return Err(WarpSpecError::EmptyClipId);
    }
    spec.bounds.validate()?;
    if spec.markers.len() < 2 {
        return Err(WarpSpecError::InsufficientMarkers {
            count: spec.markers.len(),
        });
    }

    let mut seen_ids = BTreeSet::new();
    for marker in &spec.markers {
        if !seen_ids.insert(marker.marker_id) {
            return Err(WarpSpecError::DuplicateMarkerId {
                marker_id: marker.marker_id,
            });
        }
        if !marker.source_pos.is_finite() || !marker.target_pos.is_finite() {
            return Err(WarpSpecError::NonFiniteCoordinate {
                marker_id: marker.marker_id,
            });
        }
        if !marker.transient_confidence.is_finite()
            || !(0.0..=1.0).contains(&marker.transient_confidence)
        {
            return Err(WarpSpecError::InvalidTransientConfidence {
                marker_id: marker.marker_id,
                confidence: marker.transient_confidence,
            });
        }
    }

    let first_kind = spec.markers[0].kind;
    let last_kind = spec.markers[spec.markers.len() - 1].kind;
    if first_kind != WarpAnchorKind::ClipStart {
        return Err(WarpSpecError::InvalidBoundaryAnchor {
            detail: String::from("首个锚点类型必须为片段起点"),
        });
    }
    if last_kind != WarpAnchorKind::ClipEnd {
        return Err(WarpSpecError::InvalidBoundaryAnchor {
            detail: String::from("末尾锚点类型必须为片段终点"),
        });
    }

    let mut adjusted_markers = spec.markers.clone();
    let mut segments: Vec<WarpSegment> = Vec::with_capacity(adjusted_markers.len() - 1);
    let mut diagnostics = Vec::new();
    let mut clamped_segment_count = 0usize;
    let mut min_effective_ratio = f64::INFINITY;
    let mut max_effective_ratio = 0.0f64;

    for idx in 1..adjusted_markers.len() {
        let prev = &adjusted_markers[idx - 1];
        let curr_src = adjusted_markers[idx].source_pos;
        let curr_dst = adjusted_markers[idx].target_pos;
        let curr_id = adjusted_markers[idx].marker_id;

        if curr_src <= prev.source_pos {
            return Err(WarpSpecError::NonMonotonicSource {
                marker_id: curr_id,
                prev: prev.source_pos,
                curr: curr_src,
            });
        }
        if curr_dst <= prev.target_pos {
            return Err(WarpSpecError::NonMonotonicTarget {
                marker_id: curr_id,
                prev: prev.target_pos,
                curr: curr_dst,
            });
        }

        let source_span = curr_src - prev.source_pos;
        if source_span < spec.bounds.min_source_span {
            return Err(WarpSpecError::SpanTooSmall {
                segment_index: idx - 1,
                is_source: true,
                span: source_span,
                min_span: spec.bounds.min_source_span,
            });
        }

        let raw_target_span = curr_dst - prev.target_pos;
        if raw_target_span < spec.bounds.min_target_span {
            return Err(WarpSpecError::SpanTooSmall {
                segment_index: idx - 1,
                is_source: false,
                span: raw_target_span,
                min_span: spec.bounds.min_target_span,
            });
        }

        let raw_ratio = raw_target_span / source_span;
        let out_of_bounds = raw_ratio < spec.bounds.min_ratio - RATIO_EPSILON
            || raw_ratio > spec.bounds.max_ratio + RATIO_EPSILON;

        let mut clamped = false;
        let effective_ratio = if out_of_bounds {
            match policy {
                WarpOverlimitPolicy::Reject => {
                    return Err(WarpSpecError::RatioOutOfBounds {
                        segment_index: idx - 1,
                        ratio: raw_ratio,
                        min_ratio: spec.bounds.min_ratio,
                        max_ratio: spec.bounds.max_ratio,
                    });
                }
                WarpOverlimitPolicy::ClampRatioPreserveStart => {
                    clamped = true;
                    clamped_segment_count += 1;
                    let target_ratio =
                        raw_ratio.clamp(spec.bounds.min_ratio, spec.bounds.max_ratio);
                    diagnostics.push(WarpDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        segment_index: Some(idx - 1),
                        marker_id: Some(curr_id),
                        code: "stretch_ratio_clamped",
                        message_zh: format!(
                            "分段 {} 的拉伸倍率 {:.4} 超限，已钳制为 {:.4}",
                            idx - 1,
                            raw_ratio,
                            target_ratio
                        ),
                    });
                    target_ratio
                }
                WarpOverlimitPolicy::FlagAndKeep => {
                    diagnostics.push(WarpDiagnostic {
                        severity: DiagnosticSeverity::Critical,
                        segment_index: Some(idx - 1),
                        marker_id: Some(curr_id),
                        code: "stretch_ratio_overlimit_kept",
                        message_zh: format!(
                            "分段 {} 的拉伸倍率 {:.4} 超出允许区间，按策略保留并标记严重告警",
                            idx - 1,
                            raw_ratio
                        ),
                    });
                    raw_ratio
                }
            }
        } else {
            raw_ratio
        };

        if !out_of_bounds
            && (effective_ratio < spec.bounds.warn_low_ratio - RATIO_EPSILON
                || effective_ratio > spec.bounds.warn_high_ratio + RATIO_EPSILON)
        {
            diagnostics.push(WarpDiagnostic {
                severity: DiagnosticSeverity::Info,
                segment_index: Some(idx - 1),
                marker_id: Some(curr_id),
                code: "stretch_ratio_near_limit",
                message_zh: format!(
                    "分段 {} 的拉伸倍率 {:.4} 接近极限阈值",
                    idx - 1,
                    effective_ratio
                ),
            });
        }

        let target_start = prev.target_pos;
        let target_span = if clamped {
            source_span * effective_ratio
        } else {
            raw_target_span
        };
        let target_end = target_start + target_span;
        let start_marker_id = prev.marker_id;
        let source_start = prev.source_pos;

        if clamped {
            adjusted_markers[idx].target_pos = target_end;
            let shift = target_end - curr_dst;
            for tail in adjusted_markers.iter_mut().skip(idx + 1) {
                tail.target_pos += shift;
            }
        }

        if idx > 1 {
            let prev_ratio = segments[idx - 2].stretch_ratio;
            let jump_ratio = if effective_ratio >= prev_ratio {
                effective_ratio / prev_ratio
            } else {
                prev_ratio / effective_ratio
            };
            if jump_ratio > spec.bounds.max_adjacent_jump_ratio + RATIO_EPSILON {
                match policy {
                    WarpOverlimitPolicy::Reject => {
                        return Err(WarpSpecError::AdjacentRatioJumpExceeded {
                            segment_index: idx - 1,
                            jump_ratio,
                            limit: spec.bounds.max_adjacent_jump_ratio,
                        });
                    }
                    WarpOverlimitPolicy::ClampRatioPreserveStart
                    | WarpOverlimitPolicy::FlagAndKeep => {
                        diagnostics.push(WarpDiagnostic {
                            severity: DiagnosticSeverity::Warning,
                            segment_index: Some(idx - 1),
                            marker_id: Some(curr_id),
                            code: "adjacent_ratio_jump_warning",
                            message_zh: format!(
                                "分段 {} 与前一段的倍率跳变比 {:.4} 超过建议上限 {:.4}",
                                idx - 1,
                                jump_ratio,
                                spec.bounds.max_adjacent_jump_ratio
                            ),
                        });
                    }
                }
            }
        }

        if effective_ratio < min_effective_ratio {
            min_effective_ratio = effective_ratio;
        }
        if effective_ratio > max_effective_ratio {
            max_effective_ratio = effective_ratio;
        }

        segments.push(WarpSegment {
            segment_index: idx - 1,
            start_marker_id,
            end_marker_id: curr_id,
            source_start,
            source_end: curr_src,
            target_start,
            target_end,
            source_span,
            target_span,
            stretch_ratio: effective_ratio,
            playback_rate: 1.0 / effective_ratio,
            clamped,
        });
    }

    Ok(ValidatedWarpPlan {
        clip_id: spec.clip_id.clone(),
        unit: spec.unit,
        profile: spec.profile,
        bounds: spec.bounds.clone(),
        markers: adjusted_markers,
        segments,
        diagnostics,
        clamped_segment_count,
        min_effective_ratio,
        max_effective_ratio,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct RegistryAuditSummary {
    pub clip_count: usize,
    pub total_segment_count: usize,
    pub total_clamped_segments: usize,
    pub profiles_used: BTreeMap<WarpAlgorithmProfile, usize>,
    pub critical_clips: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
pub struct WarpClipRegistry {
    plans: BTreeMap<String, ValidatedWarpPlan>,
}

impl WarpClipRegistry {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, plan: ValidatedWarpPlan) -> Result<(), WarpSpecError> {
        if self.plans.contains_key(&plan.clip_id) {
            return Err(WarpSpecError::DuplicateClipRegistration {
                clip_id: plan.clip_id,
            });
        }
        self.plans.insert(plan.clip_id.clone(), plan);
        Ok(())
    }

    pub fn remove(&mut self, clip_id: &str) -> Result<ValidatedWarpPlan, WarpSpecError> {
        self.plans
            .remove(clip_id)
            .ok_or_else(|| WarpSpecError::ClipNotFound {
                clip_id: String::from(clip_id),
            })
    }

    pub fn get(&self, clip_id: &str) -> Option<&ValidatedWarpPlan> {
        self.plans.get(clip_id)
    }

    pub fn clip_ids(&self) -> Vec<String> {
        self.plans.keys().cloned().collect()
    }

    pub fn audit_summary(&self) -> RegistryAuditSummary {
        let mut total_segment_count = 0usize;
        let mut total_clamped_segments = 0usize;
        let mut profiles_used = BTreeMap::new();
        let mut critical_clips = BTreeSet::new();

        for (clip_id, plan) in &self.plans {
            total_segment_count += plan.segments.len();
            total_clamped_segments += plan.clamped_segment_count;
            let count = profiles_used.entry(plan.profile).or_insert(0usize);
            *count += 1;
            if plan
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Critical)
            {
                critical_clips.insert(clip_id.clone());
            }
        }

        RegistryAuditSummary {
            clip_count: self.plans.len(),
            total_segment_count,
            total_clamped_segments,
            profiles_used,
            critical_clips,
        }
    }
}

fn fnv_update_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn fnv_update_str(hash: &mut u64, s: &str) {
    for b in s.as_bytes() {
        fnv_update_byte(hash, *b);
    }
    fnv_update_byte(hash, 0xff);
}

fn fnv_update_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        fnv_update_byte(hash, b);
    }
}

#[cfg(test)]
mod tests;
