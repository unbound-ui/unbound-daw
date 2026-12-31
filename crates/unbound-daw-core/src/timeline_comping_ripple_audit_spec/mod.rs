#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const TIMELINE_COMPING_RIPPLE_AUDIT_SPEC_KEY: &str = "timeline_comping_ripple_audit_spec_v1";
pub const DEFAULT_COMP_CROSSFADE_MS: f64 = 10.0;
pub const MIN_COMP_CROSSFADE_MS: f64 = 2.0;
pub const MAX_COMP_CROSSFADE_MS: f64 = 50.0;
pub const MAX_CROSSFADE_BOUNDARY_RATIO: f64 = 0.5;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuditTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuditSliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuditTakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuditSeamKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AuditEditMode {
    #[default]
    Slip,
    Shuffle,
    Ripple,
    Grid,
}

impl AuditEditMode {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Slip => 1,
            Self::Shuffle => 2,
            Self::Ripple => 3,
            Self::Grid => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Slip => "自由滑动",
            Self::Shuffle => "紧缩重排",
            Self::Ripple => "波纹联动",
            Self::Grid => "网格吸附",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditRippleScope {
    SingleTrack,
    LockedGroup(AuditGroupId),
    AllUnlockedTracks,
}

impl AuditRippleScope {
    pub fn as_code(self) -> (u8, u32) {
        match self {
            Self::SingleTrack => (1, 0),
            Self::LockedGroup(group) => (2, group.0),
            Self::AllUnlockedTracks => (3, 0),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SingleTrack => "单轨波纹",
            Self::LockedGroup(_) => "锁定编辑组",
            Self::AllUnlockedTracks => "全部未锁定轨道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AuditSeamCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl AuditSeamCurveKind {
    pub fn as_code(self) -> u8 {
        match self {
            Self::EqualPower => 1,
            Self::Linear => 2,
            Self::SCurve => 3,
            Self::Logarithmic => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditFindingSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditFindingSeverity {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Info => 1,
            Self::Warning => 2,
            Self::Critical => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditFindingKind {
    InvalidSliceBounds,
    SliceOverlap,
    SliceGap,
    CrossfadeOutOfBounds,
    CrossfadeDurationInvalid,
    CrossfadeCenterBiasInvalid,
    CrossfadeExceedsHalfClip,
    LockedGroupTrackMutated,
    GroupLockOffsetMismatch,
    GroupLockCountMismatch,
    GroupLockBoundaryMismatch,
    RippleDisplacementMismatch,
    RippleUnderflow,
}

impl AuditFindingKind {
    pub fn as_code(self) -> u8 {
        match self {
            Self::InvalidSliceBounds => 1,
            Self::SliceOverlap => 2,
            Self::SliceGap => 3,
            Self::CrossfadeOutOfBounds => 4,
            Self::CrossfadeDurationInvalid => 5,
            Self::CrossfadeCenterBiasInvalid => 6,
            Self::CrossfadeExceedsHalfClip => 7,
            Self::LockedGroupTrackMutated => 8,
            Self::GroupLockOffsetMismatch => 9,
            Self::GroupLockCountMismatch => 10,
            Self::GroupLockBoundaryMismatch => 11,
            Self::RippleDisplacementMismatch => 12,
            Self::RippleUnderflow => 13,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidSliceBounds => "切片起止边界无效",
            Self::SliceOverlap => "相邻切片存在重叠",
            Self::SliceGap => "相邻切片存在空洞",
            Self::CrossfadeOutOfBounds => "交叉淡化锚点越界",
            Self::CrossfadeDurationInvalid => "交叉淡化时长无效",
            Self::CrossfadeCenterBiasInvalid => "交叉淡化中心偏置无效",
            Self::CrossfadeExceedsHalfClip => "交叉淡化超过切片长度半值",
            Self::LockedGroupTrackMutated => "锁定轨道发生非预期变更",
            Self::GroupLockOffsetMismatch => "同组轨道波纹偏移不一致",
            Self::GroupLockCountMismatch => "同组轨道切片数量不一致",
            Self::GroupLockBoundaryMismatch => "同组轨道切片边界未对齐",
            Self::RippleDisplacementMismatch => "波纹偏移量与预期不符",
            Self::RippleUnderflow => "波纹编辑触发负时刻下溢",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditError {
    EmptyTrackSnapshot,
    DuplicateTrackId(u64),
    DuplicateSliceId { track_id: u64, slice_id: u64 },
    InvalidTicksPerMs,
    InvalidSampleRate,
    InvalidSeamSpec { seam_key: u64 },
    RippleTickUnderflow { track_id: u64, slice_id: u64 },
    RippleTickOverflow { track_id: u64, slice_id: u64 },
}

impl fmt::Display for AuditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackSnapshot => write!(formatter, "时间线轨道快照不能为空"),
            Self::DuplicateTrackId(track_id) => {
                write!(formatter, "检测到重复轨道编号：{track_id}")
            }
            Self::DuplicateSliceId { track_id, slice_id } => {
                write!(formatter, "轨道 {track_id} 存在重复切片编号：{slice_id}")
            }
            Self::InvalidTicksPerMs => write!(formatter, "每毫秒时间刻度必须为有限正数"),
            Self::InvalidSampleRate => write!(formatter, "采样率必须大于零"),
            Self::InvalidSeamSpec { seam_key } => {
                write!(formatter, "接缝编号 {seam_key} 的交叉淡化参数无效")
            }
            Self::RippleTickUnderflow { track_id, slice_id } => {
                write!(
                    formatter,
                    "波纹编辑导致轨道 {track_id} 切片 {slice_id} 发生负向时刻下溢"
                )
            }
            Self::RippleTickOverflow { track_id, slice_id } => {
                write!(
                    formatter,
                    "波纹编辑导致轨道 {track_id} 切片 {slice_id} 发生正向时刻上溢"
                )
            }
        }
    }
}

impl Error for AuditError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuditSeamAnchor {
    pub seam_key: AuditSeamKey,
    pub left_slice_id: AuditSliceId,
    pub right_slice_id: AuditSliceId,
    pub anchor_tick: u64,
    pub duration_ms: f64,
    pub center_bias: f64,
    pub curve: AuditSeamCurveKind,
    pub zero_cross_snap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditCompSlice {
    pub slice_id: AuditSliceId,
    pub take_lane_id: AuditTakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_frames: u64,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
}

impl AuditCompSlice {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn has_valid_bounds(&self) -> bool {
        self.end_tick > self.start_tick
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditTrackState {
    pub track_id: AuditTrackId,
    pub group_id: Option<AuditGroupId>,
    pub locked: bool,
    pub slices: Vec<AuditCompSlice>,
    pub seams: Vec<AuditSeamAnchor>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RippleEditRequest {
    pub edit_mode: AuditEditMode,
    pub scope: AuditRippleScope,
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub ticks_per_ms: f64,
    pub sample_rate_hz: u32,
}

impl RippleEditRequest {
    pub fn validate(&self) -> Result<(), AuditError> {
        if !self.ticks_per_ms.is_finite() || self.ticks_per_ms <= 0.0 {
            return Err(AuditError::InvalidTicksPerMs);
        }
        if self.sample_rate_hz == 0 {
            return Err(AuditError::InvalidSampleRate);
        }
        Ok(())
    }

    pub fn track_is_eligible(&self, track: &AuditTrackState, target_track: AuditTrackId) -> bool {
        if track.locked {
            return false;
        }
        match self.scope {
            AuditRippleScope::SingleTrack => track.track_id == target_track,
            AuditRippleScope::LockedGroup(group_id) => track.group_id == Some(group_id),
            AuditRippleScope::AllUnlockedTracks => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditFindingSeverity,
    pub kind: AuditFindingKind,
    pub track_id: AuditTrackId,
    pub group_id: Option<AuditGroupId>,
    pub primary_slice_id: Option<AuditSliceId>,
    pub secondary_slice_id: Option<AuditSliceId>,
    pub seam_key: Option<AuditSeamKey>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackAuditSummary {
    pub track_id: AuditTrackId,
    pub group_id: Option<AuditGroupId>,
    pub locked: bool,
    pub slice_count: usize,
    pub overlap_count: usize,
    pub gap_count: usize,
    pub crossfade_issue_count: usize,
    pub shifted_slice_count: usize,
    pub max_offset_drift_ticks: u64,
    pub finding_count: usize,
}

impl TrackAuditSummary {
    pub fn is_clean(&self) -> bool {
        self.finding_count == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupLockAuditSummary {
    pub group_id: AuditGroupId,
    pub track_ids: Vec<AuditTrackId>,
    pub aligned: bool,
    pub mismatch_count: usize,
    pub max_boundary_drift_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineCompingRippleAuditReport {
    pub spec_key: String,
    pub edit_mode: AuditEditMode,
    pub scope: AuditRippleScope,
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub track_summaries: BTreeMap<AuditTrackId, TrackAuditSummary>,
    pub group_summaries: BTreeMap<AuditGroupId, GroupLockAuditSummary>,
    pub finding_counts_by_kind: BTreeMap<AuditFindingKind, usize>,
    pub findings: Vec<AuditFinding>,
    pub total_overlap_count: usize,
    pub total_gap_count: usize,
    pub total_crossfade_issue_count: usize,
    pub total_group_mismatch_count: usize,
    pub total_ripple_mismatch_count: usize,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

impl TimelineCompingRippleAuditReport {
    pub fn is_consistent(&self) -> bool {
        self.findings
            .iter()
            .all(|finding| finding.severity == AuditFindingSeverity::Info)
    }
}

pub fn fnv1a_64_hash(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn format_digest_hex(digest: u64) -> String {
    format!("{digest:016x}")
}

fn shift_tick(tick: u64, delta: i64, track_id: u64, slice_id: u64) -> Result<u64, AuditError> {
    if delta >= 0 {
        let add = u64::try_from(delta)
            .map_err(|_| AuditError::RippleTickOverflow { track_id, slice_id })?;
        tick.checked_add(add)
            .ok_or(AuditError::RippleTickOverflow { track_id, slice_id })
    } else {
        let sub = u64::from(delta.unsigned_abs());
        tick.checked_sub(sub)
            .ok_or(AuditError::RippleTickUnderflow { track_id, slice_id })
    }
}

fn index_tracks(
    tracks: &[AuditTrackState],
) -> Result<BTreeMap<AuditTrackId, &AuditTrackState>, AuditError> {
    if tracks.is_empty() {
        return Err(AuditError::EmptyTrackSnapshot);
    }
    let mut map = BTreeMap::new();
    for track in tracks {
        if map.insert(track.track_id, track).is_some() {
            return Err(AuditError::DuplicateTrackId(track.track_id.0));
        }
        let mut seen_slices = BTreeSet::new();
        for slice in &track.slices {
            if !seen_slices.insert(slice.slice_id) {
                return Err(AuditError::DuplicateSliceId {
                    track_id: track.track_id.0,
                    slice_id: slice.slice_id.0,
                });
            }
        }
    }
    Ok(map)
}

fn sorted_slices(track: &AuditTrackState) -> Vec<&AuditCompSlice> {
    let mut items: Vec<&AuditCompSlice> = track.slices.iter().collect();
    items.sort_by_key(|slice| (slice.start_tick, slice.end_tick, slice.slice_id));
    items
}

fn slice_map(track: &AuditTrackState) -> BTreeMap<AuditSliceId, &AuditCompSlice> {
    let mut map = BTreeMap::new();
    for slice in &track.slices {
        map.insert(slice.slice_id, slice);
    }
    map
}

fn signed_tick_diff(before_tick: u64, after_tick: u64) -> i128 {
    i128::from(after_tick) - i128::from(before_tick)
}

pub fn apply_ripple_preview(
    before: &[AuditTrackState],
    request: &RippleEditRequest,
) -> Result<Vec<AuditTrackState>, AuditError> {
    request.validate()?;
    let indexed = index_tracks(before)?;
    let first_track_id = indexed
        .keys()
        .next()
        .copied()
        .ok_or(AuditError::EmptyTrackSnapshot)?;

    let mut result = Vec::with_capacity(indexed.len());
    for track in indexed.values() {
        let mut cloned = (*track).clone();
        if request.edit_mode == AuditEditMode::Ripple
            && request.track_is_eligible(track, first_track_id)
        {
            let mut shifted_ids = BTreeMap::new();
            for slice in &mut cloned.slices {
                if slice.start_tick >= request.anchor_tick {
                    let next_start = shift_tick(
                        slice.start_tick,
                        request.delta_ticks,
                        track.track_id.0,
                        slice.slice_id.0,
                    )?;
                    let next_end = shift_tick(
                        slice.end_tick,
                        request.delta_ticks,
                        track.track_id.0,
                        slice.slice_id.0,
                    )?;
                    slice.start_tick = next_start;
                    slice.end_tick = next_end;
                    shifted_ids.insert(slice.slice_id, true);
                }
            }
            for seam in &mut cloned.seams {
                let left_shifted = shifted_ids
                    .get(&seam.left_slice_id)
                    .copied()
                    .unwrap_or(false);
                let right_shifted = shifted_ids
                    .get(&seam.right_slice_id)
                    .copied()
                    .unwrap_or(false);
                if left_shifted && right_shifted {
                    seam.anchor_tick = shift_tick(
                        seam.anchor_tick,
                        request.delta_ticks,
                        track.track_id.0,
                        seam.left_slice_id.0,
                    )?;
                }
            }
        }
        result.push(cloned);
    }
    Ok(result)
}

fn push_finding(
    findings: &mut Vec<AuditFinding>,
    counts_by_kind: &mut BTreeMap<AuditFindingKind, usize>,
    track_summary: Option<&mut TrackAuditSummary>,
    finding: AuditFinding,
) {
    let counter = counts_by_kind.entry(finding.kind).or_insert(0);
    *counter += 1;
    if let Some(summary) = track_summary {
        summary.finding_count += 1;
    }
    findings.push(finding);
}

fn update_fnv_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = (*hash).wrapping_mul(FNV1A_64_PRIME);
    }
}

fn update_fnv_i64(hash: &mut u64, value: i64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = (*hash).wrapping_mul(FNV1A_64_PRIME);
    }
}

fn update_fnv_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = (*hash).wrapping_mul(FNV1A_64_PRIME);
    }
}

fn compute_report_digest(
    request: &RippleEditRequest,
    track_summaries: &BTreeMap<AuditTrackId, TrackAuditSummary>,
    group_summaries: &BTreeMap<AuditGroupId, GroupLockAuditSummary>,
    finding_counts_by_kind: &BTreeMap<AuditFindingKind, usize>,
    findings: &[AuditFinding],
) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    update_fnv_bytes(&mut hash, TIMELINE_COMPING_RIPPLE_AUDIT_SPEC_KEY.as_bytes());
    update_fnv_bytes(&mut hash, &[request.edit_mode.as_code()]);
    let (scope_code, scope_group) = request.scope.as_code();
    update_fnv_bytes(&mut hash, &[scope_code]);
    update_fnv_u64(&mut hash, u64::from(scope_group));
    update_fnv_u64(&mut hash, request.anchor_tick);
    update_fnv_i64(&mut hash, request.delta_ticks);

    for (track_id, summary) in track_summaries {
        update_fnv_u64(&mut hash, track_id.0);
        update_fnv_u64(&mut hash, u64::from(summary.group_id.map_or(0, |g| g.0)));
        update_fnv_bytes(&mut hash, &[u8::from(summary.locked)]);
        update_fnv_u64(&mut hash, summary.slice_count as u64);
        update_fnv_u64(&mut hash, summary.overlap_count as u64);
        update_fnv_u64(&mut hash, summary.gap_count as u64);
        update_fnv_u64(&mut hash, summary.crossfade_issue_count as u64);
        update_fnv_u64(&mut hash, summary.shifted_slice_count as u64);
        update_fnv_u64(&mut hash, summary.max_offset_drift_ticks);
        update_fnv_u64(&mut hash, summary.finding_count as u64);
    }

    for (group_id, summary) in group_summaries {
        update_fnv_u64(&mut hash, u64::from(group_id.0));
        update_fnv_bytes(&mut hash, &[u8::from(summary.aligned)]);
        update_fnv_u64(&mut hash, summary.mismatch_count as u64);
        update_fnv_u64(&mut hash, summary.max_boundary_drift_ticks);
        for track_id in &summary.track_ids {
            update_fnv_u64(&mut hash, track_id.0);
        }
    }

    for (kind, count) in finding_counts_by_kind {
        update_fnv_bytes(&mut hash, &[kind.as_code()]);
        update_fnv_u64(&mut hash, *count as u64);
    }

    for finding in findings {
        update_fnv_bytes(
            &mut hash,
            &[finding.severity.as_code(), finding.kind.as_code()],
        );
        update_fnv_u64(&mut hash, finding.track_id.0);
        update_fnv_u64(&mut hash, u64::from(finding.group_id.map_or(0, |g| g.0)));
        update_fnv_u64(&mut hash, finding.primary_slice_id.map_or(0, |s| s.0));
        update_fnv_u64(&mut hash, finding.secondary_slice_id.map_or(0, |s| s.0));
        update_fnv_u64(&mut hash, finding.seam_key.map_or(0, |k| k.0));
        update_fnv_bytes(&mut hash, finding.detail_zh.as_bytes());
    }

    hash
}

fn check_crossfade_seams(
    track: &AuditTrackState,
    slices_by_id: &BTreeMap<AuditSliceId, &AuditCompSlice>,
    request: &RippleEditRequest,
    summary: &mut TrackAuditSummary,
    findings: &mut Vec<AuditFinding>,
    counts_by_kind: &mut BTreeMap<AuditFindingKind, usize>,
) -> usize {
    let mut seam_issues = 0usize;
    let mut sorted_seams: Vec<&AuditSeamAnchor> = track.seams.iter().collect();
    sorted_seams.sort_by_key(|seam| seam.seam_key);

    for seam in sorted_seams {
        if !seam.duration_ms.is_finite()
            || seam.duration_ms < MIN_COMP_CROSSFADE_MS
            || seam.duration_ms > MAX_COMP_CROSSFADE_MS
        {
            seam_issues += 1;
            summary.crossfade_issue_count += 1;
            push_finding(
                findings,
                counts_by_kind,
                Some(summary),
                AuditFinding {
                    severity: AuditFindingSeverity::Critical,
                    kind: AuditFindingKind::CrossfadeDurationInvalid,
                    track_id: track.track_id,
                    group_id: track.group_id,
                    primary_slice_id: Some(seam.left_slice_id),
                    secondary_slice_id: Some(seam.right_slice_id),
                    seam_key: Some(seam.seam_key),
                    detail_zh: format!(
                        "轨道 {} 接缝 {} 的交叉淡化时长 {:.2} 毫秒超出允许范围（2 至 50 毫秒）",
                        track.track_id.0, seam.seam_key.0, seam.duration_ms
                    ),
                },
            );
            continue;
        }

        if !seam.center_bias.is_finite() || seam.center_bias < -1.0 || seam.center_bias > 1.0 {
            seam_issues += 1;
            summary.crossfade_issue_count += 1;
            push_finding(
                findings,
                counts_by_kind,
                Some(summary),
                AuditFinding {
                    severity: AuditFindingSeverity::Critical,
                    kind: AuditFindingKind::CrossfadeCenterBiasInvalid,
                    track_id: track.track_id,
                    group_id: track.group_id,
                    primary_slice_id: Some(seam.left_slice_id),
                    secondary_slice_id: Some(seam.right_slice_id),
                    seam_key: Some(seam.seam_key),
                    detail_zh: format!(
                        "轨道 {} 接缝 {} 的交叉淡化偏置 {} 无效",
                        track.track_id.0, seam.seam_key.0, seam.center_bias
                    ),
                },
            );
            continue;
        }

        let Some(left) = slices_by_id.get(&seam.left_slice_id).copied() else {
            seam_issues += 1;
            summary.crossfade_issue_count += 1;
            push_finding(
                findings,
                counts_by_kind,
                Some(summary),
                AuditFinding {
                    severity: AuditFindingSeverity::Critical,
                    kind: AuditFindingKind::CrossfadeOutOfBounds,
                    track_id: track.track_id,
                    group_id: track.group_id,
                    primary_slice_id: Some(seam.left_slice_id),
                    secondary_slice_id: Some(seam.right_slice_id),
                    seam_key: Some(seam.seam_key),
                    detail_zh: format!(
                        "轨道 {} 接缝 {} 缺少左侧切片 {}",
                        track.track_id.0, seam.seam_key.0, seam.left_slice_id.0
                    ),
                },
            );
            continue;
        };

        let Some(right) = slices_by_id.get(&seam.right_slice_id).copied() else {
            seam_issues += 1;
            summary.crossfade_issue_count += 1;
            push_finding(
                findings,
                counts_by_kind,
                Some(summary),
                AuditFinding {
                    severity: AuditFindingSeverity::Critical,
                    kind: AuditFindingKind::CrossfadeOutOfBounds,
                    track_id: track.track_id,
                    group_id: track.group_id,
                    primary_slice_id: Some(seam.left_slice_id),
                    secondary_slice_id: Some(seam.right_slice_id),
                    seam_key: Some(seam.seam_key),
                    detail_zh: format!(
                        "轨道 {} 接缝 {} 缺少右侧切片 {}",
                        track.track_id.0, seam.seam_key.0, seam.right_slice_id.0
                    ),
                },
            );
            continue;
        };

        if seam.anchor_tick < left.start_tick
            || seam.anchor_tick > left.end_tick
            || seam.anchor_tick < right.start_tick
            || seam.anchor_tick > right.end_tick
        {
            seam_issues += 1;
            summary.crossfade_issue_count += 1;
            push_finding(
                findings,
                counts_by_kind,
                Some(summary),
                AuditFinding {
                    severity: AuditFindingSeverity::Critical,
                    kind: AuditFindingKind::CrossfadeOutOfBounds,
                    track_id: track.track_id,
                    group_id: track.group_id,
                    primary_slice_id: Some(left.slice_id),
                    secondary_slice_id: Some(right.slice_id),
                    seam_key: Some(seam.seam_key),
                    detail_zh: format!(
                        "轨道 {} 接缝 {} 锚点刻度 {} 超出相邻切片边界",
                        track.track_id.0, seam.seam_key.0, seam.anchor_tick
                    ),
                },
            );
            continue;
        }

        let fade_ticks = seam.duration_ms * request.ticks_per_ms;
        let max_left_ticks = (left.duration_ticks() as f64) * MAX_CROSSFADE_BOUNDARY_RATIO;
        let max_right_ticks = (right.duration_ticks() as f64) * MAX_CROSSFADE_BOUNDARY_RATIO;
        if fade_ticks > max_left_ticks || fade_ticks > max_right_ticks {
            seam_issues += 1;
            summary.crossfade_issue_count += 1;
            push_finding(
                findings,
                counts_by_kind,
                Some(summary),
                AuditFinding {
                    severity: AuditFindingSeverity::Warning,
                    kind: AuditFindingKind::CrossfadeExceedsHalfClip,
                    track_id: track.track_id,
                    group_id: track.group_id,
                    primary_slice_id: Some(left.slice_id),
                    secondary_slice_id: Some(right.slice_id),
                    seam_key: Some(seam.seam_key),
                    detail_zh: format!(
                        "轨道 {} 接缝 {} 的交叉淡化长度超过相邻切片长度的 50%",
                        track.track_id.0, seam.seam_key.0
                    ),
                },
            );
        }
    }

    seam_issues
}

pub fn audit_timeline_comping_ripple(
    before: &[AuditTrackState],
    after: &[AuditTrackState],
    request: &RippleEditRequest,
) -> Result<TimelineCompingRippleAuditReport, AuditError> {
    request.validate()?;
    let before_map = index_tracks(before)?;
    let after_map = index_tracks(after)?;
    let first_track_id = before_map
        .keys()
        .next()
        .copied()
        .ok_or(AuditError::EmptyTrackSnapshot)?;

    let mut all_track_ids = BTreeSet::new();
    for track_id in before_map.keys() {
        all_track_ids.insert(*track_id);
    }
    for track_id in after_map.keys() {
        all_track_ids.insert(*track_id);
    }

    let mut track_summaries = BTreeMap::new();
    let mut group_members: BTreeMap<AuditGroupId, Vec<AuditTrackId>> = BTreeMap::new();
    let mut finding_counts_by_kind = BTreeMap::new();
    let mut findings = Vec::new();
    let mut total_overlap_count = 0usize;
    let mut total_gap_count = 0usize;
    let mut total_crossfade_issue_count = 0usize;
    let mut total_ripple_mismatch_count = 0usize;
    let mut group_offsets: BTreeMap<AuditGroupId, BTreeMap<AuditTrackId, Vec<(u64, u64, i128)>>> =
        BTreeMap::new();

    for track_id in all_track_ids {
        let Some(after_track) = after_map.get(&track_id).copied() else {
            continue;
        };
        if let Some(group_id) = after_track.group_id {
            group_members.entry(group_id).or_default().push(track_id);
        }

        let mut summary = TrackAuditSummary {
            track_id,
            group_id: after_track.group_id,
            locked: after_track.locked,
            slice_count: after_track.slices.len(),
            overlap_count: 0,
            gap_count: 0,
            crossfade_issue_count: 0,
            shifted_slice_count: 0,
            max_offset_drift_ticks: 0,
            finding_count: 0,
        };

        let ordered = sorted_slices(after_track);
        for slice in &ordered {
            if !slice.has_valid_bounds() {
                push_finding(
                    &mut findings,
                    &mut finding_counts_by_kind,
                    Some(&mut summary),
                    AuditFinding {
                        severity: AuditFindingSeverity::Critical,
                        kind: AuditFindingKind::InvalidSliceBounds,
                        track_id,
                        group_id: after_track.group_id,
                        primary_slice_id: Some(slice.slice_id),
                        secondary_slice_id: None,
                        seam_key: None,
                        detail_zh: format!(
                            "轨道 {} 切片 {} 结束刻度 {} 不大于起始刻度 {}",
                            track_id.0, slice.slice_id.0, slice.end_tick, slice.start_tick
                        ),
                    },
                );
            }
        }

        let mut pair_idx = 0usize;
        while pair_idx + 1 < ordered.len() {
            let current = ordered[pair_idx];
            let next = ordered[pair_idx + 1];
            if current.end_tick > next.start_tick {
                summary.overlap_count += 1;
                total_overlap_count += 1;
                push_finding(
                    &mut findings,
                    &mut finding_counts_by_kind,
                    Some(&mut summary),
                    AuditFinding {
                        severity: AuditFindingSeverity::Warning,
                        kind: AuditFindingKind::SliceOverlap,
                        track_id,
                        group_id: after_track.group_id,
                        primary_slice_id: Some(current.slice_id),
                        secondary_slice_id: Some(next.slice_id),
                        seam_key: None,
                        detail_zh: format!(
                            "轨道 {} 切片 {} 与切片 {} 重叠 {} 刻度",
                            track_id.0,
                            current.slice_id.0,
                            next.slice_id.0,
                            current.end_tick - next.start_tick
                        ),
                    },
                );
            } else if current.end_tick < next.start_tick {
                let gap = next.start_tick - current.end_tick;
                summary.gap_count += 1;
                total_gap_count += 1;
                let severity = if request.edit_mode == AuditEditMode::Shuffle {
                    AuditFindingSeverity::Critical
                } else {
                    AuditFindingSeverity::Info
                };
                push_finding(
                    &mut findings,
                    &mut finding_counts_by_kind,
                    Some(&mut summary),
                    AuditFinding {
                        severity,
                        kind: AuditFindingKind::SliceGap,
                        track_id,
                        group_id: after_track.group_id,
                        primary_slice_id: Some(current.slice_id),
                        secondary_slice_id: Some(next.slice_id),
                        seam_key: None,
                        detail_zh: format!(
                            "轨道 {} 切片 {} 与切片 {} 之间存在 {} 刻度空洞",
                            track_id.0, current.slice_id.0, next.slice_id.0, gap
                        ),
                    },
                );
            }
            pair_idx += 1;
        }

        let after_slice_map = slice_map(after_track);
        total_crossfade_issue_count += check_crossfade_seams(
            after_track,
            &after_slice_map,
            request,
            &mut summary,
            &mut findings,
            &mut finding_counts_by_kind,
        );

        if let Some(before_track) = before_map.get(&track_id).copied() {
            let before_slice_map = slice_map(before_track);
            let eligible = request.edit_mode == AuditEditMode::Ripple
                && request.track_is_eligible(before_track, first_track_id);

            let mut track_offset_records = Vec::new();
            for (slice_id, after_slice) in &after_slice_map {
                let Some(before_slice) = before_slice_map.get(slice_id).copied() else {
                    continue;
                };
                let start_delta = signed_tick_diff(before_slice.start_tick, after_slice.start_tick);
                if start_delta != 0 {
                    summary.shifted_slice_count += 1;
                }
                track_offset_records.push((
                    after_slice.start_tick,
                    after_slice.end_tick,
                    start_delta,
                ));

                if before_track.locked && start_delta != 0 {
                    let drift = u64::try_from(start_delta.unsigned_abs()).unwrap_or(u64::MAX);
                    summary.max_offset_drift_ticks = summary.max_offset_drift_ticks.max(drift);
                    total_ripple_mismatch_count += 1;
                    push_finding(
                        &mut findings,
                        &mut finding_counts_by_kind,
                        Some(&mut summary),
                        AuditFinding {
                            severity: AuditFindingSeverity::Critical,
                            kind: AuditFindingKind::LockedGroupTrackMutated,
                            track_id,
                            group_id: after_track.group_id,
                            primary_slice_id: Some(*slice_id),
                            secondary_slice_id: None,
                            seam_key: None,
                            detail_zh: format!(
                                "已锁定轨道 {} 的切片 {} 发生非法位移 {} 刻度",
                                track_id.0, slice_id.0, start_delta
                            ),
                        },
                    );
                } else if eligible && before_slice.start_tick >= request.anchor_tick {
                    let expected_i128 =
                        i128::from(before_slice.start_tick) + i128::from(request.delta_ticks);
                    if expected_i128 < 0 {
                        total_ripple_mismatch_count += 1;
                        push_finding(
                            &mut findings,
                            &mut finding_counts_by_kind,
                            Some(&mut summary),
                            AuditFinding {
                                severity: AuditFindingSeverity::Critical,
                                kind: AuditFindingKind::RippleUnderflow,
                                track_id,
                                group_id: after_track.group_id,
                                primary_slice_id: Some(*slice_id),
                                secondary_slice_id: None,
                                seam_key: None,
                                detail_zh: format!(
                                    "轨道 {} 切片 {} 波纹偏移后将低于零时刻",
                                    track_id.0, slice_id.0
                                ),
                            },
                        );
                    } else if start_delta != i128::from(request.delta_ticks) {
                        let drift_abs =
                            (start_delta - i128::from(request.delta_ticks)).unsigned_abs();
                        let drift = u64::try_from(drift_abs).unwrap_or(u64::MAX);
                        summary.max_offset_drift_ticks = summary.max_offset_drift_ticks.max(drift);
                        total_ripple_mismatch_count += 1;
                        push_finding(
                            &mut findings,
                            &mut finding_counts_by_kind,
                            Some(&mut summary),
                            AuditFinding {
                                severity: AuditFindingSeverity::Critical,
                                kind: AuditFindingKind::RippleDisplacementMismatch,
                                track_id,
                                group_id: after_track.group_id,
                                primary_slice_id: Some(*slice_id),
                                secondary_slice_id: None,
                                seam_key: None,
                                detail_zh: format!(
                                    "轨道 {} 切片 {} 实际位移 {} 刻度，预期为 {} 刻度",
                                    track_id.0, slice_id.0, start_delta, request.delta_ticks
                                ),
                            },
                        );
                    }
                }
            }

            if let Some(group_id) = after_track.group_id {
                track_offset_records.sort_by_key(|entry| (entry.0, entry.1));
                group_offsets
                    .entry(group_id)
                    .or_default()
                    .insert(track_id, track_offset_records);
            }
        }

        track_summaries.insert(track_id, summary);
    }

    let mut group_summaries = BTreeMap::new();
    let mut total_group_mismatch_count = 0usize;

    for (group_id, mut track_ids) in group_members {
        track_ids.sort();
        let mut mismatch_count = 0usize;
        let mut max_boundary_drift_ticks = 0u64;

        if track_ids.len() >= 2 {
            let ref_track_id = track_ids[0];
            if let Some(ref_records) = group_offsets
                .get(&group_id)
                .and_then(|map| map.get(&ref_track_id))
            {
                let mut idx = 1usize;
                while idx < track_ids.len() {
                    let member_id = track_ids[idx];
                    if let Some(member_records) = group_offsets
                        .get(&group_id)
                        .and_then(|map| map.get(&member_id))
                    {
                        if member_records.len() != ref_records.len() {
                            mismatch_count += 1;
                            total_group_mismatch_count += 1;
                            push_finding(
                                &mut findings,
                                &mut finding_counts_by_kind,
                                track_summaries.get_mut(&member_id),
                                AuditFinding {
                                    severity: AuditFindingSeverity::Critical,
                                    kind: AuditFindingKind::GroupLockCountMismatch,
                                    track_id: member_id,
                                    group_id: Some(group_id),
                                    primary_slice_id: None,
                                    secondary_slice_id: None,
                                    seam_key: None,
                                    detail_zh: format!(
                                        "编辑组 {} 中轨道 {} 切片数量 {} 与基准轨 {} 数量 {} 不一致",
                                        group_id.0,
                                        member_id.0,
                                        member_records.len(),
                                        ref_track_id.0,
                                        ref_records.len()
                                    ),
                                },
                            );
                        } else {
                            let mut pos = 0usize;
                            while pos < ref_records.len() {
                                let (ref_start, ref_end, ref_delta) = ref_records[pos];
                                let (mem_start, mem_end, mem_delta) = member_records[pos];
                                if ref_delta != mem_delta {
                                    let drift_abs = (mem_delta - ref_delta).unsigned_abs();
                                    let drift = u64::try_from(drift_abs).unwrap_or(u64::MAX);
                                    max_boundary_drift_ticks = max_boundary_drift_ticks.max(drift);
                                    mismatch_count += 1;
                                    total_group_mismatch_count += 1;
                                    push_finding(
                                        &mut findings,
                                        &mut finding_counts_by_kind,
                                        track_summaries.get_mut(&member_id),
                                        AuditFinding {
                                            severity: AuditFindingSeverity::Critical,
                                            kind: AuditFindingKind::GroupLockOffsetMismatch,
                                            track_id: member_id,
                                            group_id: Some(group_id),
                                            primary_slice_id: None,
                                            secondary_slice_id: None,
                                            seam_key: None,
                                            detail_zh: format!(
                                                "编辑组 {} 中轨道 {} 第 {} 段位移 {} 与基准轨位移 {} 不一致",
                                                group_id.0,
                                                member_id.0,
                                                pos + 1,
                                                mem_delta,
                                                ref_delta
                                            ),
                                        },
                                    );
                                }
                                if ref_start != mem_start || ref_end != mem_end {
                                    let start_drift = ref_start.abs_diff(mem_start);
                                    let end_drift = ref_end.abs_diff(mem_end);
                                    let drift = start_drift.max(end_drift);
                                    max_boundary_drift_ticks = max_boundary_drift_ticks.max(drift);
                                    mismatch_count += 1;
                                    total_group_mismatch_count += 1;
                                    push_finding(
                                        &mut findings,
                                        &mut finding_counts_by_kind,
                                        track_summaries.get_mut(&member_id),
                                        AuditFinding {
                                            severity: AuditFindingSeverity::Warning,
                                            kind: AuditFindingKind::GroupLockBoundaryMismatch,
                                            track_id: member_id,
                                            group_id: Some(group_id),
                                            primary_slice_id: None,
                                            secondary_slice_id: None,
                                            seam_key: None,
                                            detail_zh: format!(
                                                "编辑组 {} 中轨道 {} 第 {} 段边界与基准轨偏差 {} 刻度",
                                                group_id.0,
                                                member_id.0,
                                                pos + 1,
                                                drift
                                            ),
                                        },
                                    );
                                }
                                pos += 1;
                            }
                        }
                    }
                    idx += 1;
                }
            }
        }

        group_summaries.insert(
            group_id,
            GroupLockAuditSummary {
                group_id,
                track_ids,
                aligned: mismatch_count == 0,
                mismatch_count,
                max_boundary_drift_ticks,
            },
        );
    }

    let digest_fnv1a64 = compute_report_digest(
        request,
        &track_summaries,
        &group_summaries,
        &finding_counts_by_kind,
        &findings,
    );
    let digest_hex = format_digest_hex(digest_fnv1a64);

    Ok(TimelineCompingRippleAuditReport {
        spec_key: TIMELINE_COMPING_RIPPLE_AUDIT_SPEC_KEY.to_owned(),
        edit_mode: request.edit_mode,
        scope: request.scope,
        anchor_tick: request.anchor_tick,
        delta_ticks: request.delta_ticks,
        track_summaries,
        group_summaries,
        finding_counts_by_kind,
        findings,
        total_overlap_count,
        total_gap_count,
        total_crossfade_issue_count,
        total_group_mismatch_count,
        total_ripple_mismatch_count,
        digest_fnv1a64,
        digest_hex,
    })
}
