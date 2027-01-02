use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_FADER_DB: f64 = 12.0;
const NEG_INF_FLOOR_DB: f64 = -144.0;
const DEFAULT_RESIDUAL_TOLERANCE_DB: f64 = 0.001;
const MAX_VCA_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoalesceCurveKind {
    Linear,
    Step,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub db: f64,
    pub curve: CoalesceCurveKind,
}

impl AutomationPoint {
    pub fn new(tick: u64, db: f64, curve: CoalesceCurveKind) -> Result<Self, CoalesceError> {
        validate_db(db)?;
        let normalized = if is_effective_neg_inf(db) {
            f64::NEG_INFINITY
        } else {
            db
        };
        Ok(Self {
            tick,
            db: normalized,
            curve,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationLane {
    pub points: Vec<AutomationPoint>,
}

impl AutomationLane {
    pub fn unity() -> Self {
        Self { points: Vec::new() }
    }

    pub fn from_points(mut points: Vec<AutomationPoint>) -> Result<Self, CoalesceError> {
        for point in &mut points {
            validate_db(point.db)?;
            if is_effective_neg_inf(point.db) {
                point.db = f64::NEG_INFINITY;
            }
        }
        points.sort_by_key(|item| item.tick);
        let mut deduped: Vec<AutomationPoint> = Vec::with_capacity(points.len());
        for point in points {
            if let Some(last) = deduped.last_mut()
                && last.tick == point.tick
            {
                *last = point;
                continue;
            }
            deduped.push(point);
        }
        Ok(Self { points: deduped })
    }

    pub fn breakpoints(&self) -> BTreeSet<u64> {
        self.points.iter().map(|point| point.tick).collect()
    }

    pub fn is_unity(&self) -> bool {
        self.points.iter().all(|point| point.db.abs() <= 1e-12)
    }

    pub fn sample_db(&self, tick: u64) -> f64 {
        let Some(first) = self.points.first() else {
            return 0.0;
        };
        if tick <= first.tick {
            return first.db;
        }
        let Some(last) = self.points.last() else {
            return 0.0;
        };
        if tick >= last.tick {
            return last.db;
        }
        let mut index = 0usize;
        while index + 1 < self.points.len() {
            let left = self.points[index];
            let right = self.points[index + 1];
            if tick == left.tick {
                return left.db;
            }
            if tick == right.tick {
                return right.db;
            }
            if tick > left.tick && tick < right.tick {
                if left.curve == CoalesceCurveKind::Step {
                    return left.db;
                }
                if is_effective_neg_inf(left.db) || is_effective_neg_inf(right.db) {
                    return f64::NEG_INFINITY;
                }
                let span = (right.tick - left.tick) as f64;
                let ratio = (tick - left.tick) as f64 / span;
                return left.db + (right.db - left.db) * ratio;
            }
            index += 1;
        }
        last.db
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MuteSegment {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl MuteSegment {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, CoalesceError> {
        if start_tick >= end_tick {
            return Err(CoalesceError::InvalidMuteSegment {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn contains(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MuteLane {
    pub static_muted: bool,
    pub segments: Vec<MuteSegment>,
}

impl MuteLane {
    pub fn unmuted() -> Self {
        Self {
            static_muted: false,
            segments: Vec::new(),
        }
    }

    pub fn new(static_muted: bool, mut segments: Vec<MuteSegment>) -> Result<Self, CoalesceError> {
        for segment in &segments {
            if segment.start_tick >= segment.end_tick {
                return Err(CoalesceError::InvalidMuteSegment {
                    start_tick: segment.start_tick,
                    end_tick: segment.end_tick,
                });
            }
        }
        segments.sort_by_key(|segment| (segment.start_tick, segment.end_tick));
        let merged = merge_sorted_segments(segments);
        Ok(Self {
            static_muted,
            segments: merged,
        })
    }

    pub fn is_muted_at(&self, tick: u64) -> bool {
        if self.static_muted {
            return true;
        }
        self.segments.iter().any(|segment| segment.contains(tick))
    }

    pub fn breakpoints(&self) -> BTreeSet<u64> {
        let mut ticks = BTreeSet::new();
        for segment in &self.segments {
            ticks.insert(segment.start_tick);
            ticks.insert(segment.end_tick);
        }
        ticks
    }

    pub fn merge_with(&self, other: &Self) -> Self {
        if self.static_muted || other.static_muted {
            return Self {
                static_muted: true,
                segments: Vec::new(),
            };
        }
        let mut combined = Vec::with_capacity(self.segments.len() + other.segments.len());
        combined.extend_from_slice(&self.segments);
        combined.extend_from_slice(&other.segments);
        combined.sort_by_key(|segment| (segment.start_tick, segment.end_tick));
        Self {
            static_muted: false,
            segments: merge_sorted_segments(combined),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaNode {
    pub id: String,
    pub parent_vca_id: Option<String>,
    pub static_db: f64,
    pub lane: AutomationLane,
    pub mute: MuteLane,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlaveTrack {
    pub id: String,
    pub parent_vca_id: Option<String>,
    pub static_db: f64,
    pub lane: AutomationLane,
    pub mute: MuteLane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClampKind {
    UpperCeiling,
    NegInfFloor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResidualSample {
    pub track_id: String,
    pub tick: u64,
    pub expected_db: f64,
    pub coalesced_db: f64,
    pub residual_db: f64,
    pub clamp: Option<ClampKind>,
    pub mute_mismatch: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackCoalesceReport {
    pub track_id: String,
    pub vca_chain: Vec<String>,
    pub sampled_ticks: usize,
    pub clamped_upper_count: usize,
    pub clamped_neginf_count: usize,
    pub max_abs_residual_db: f64,
    pub mute_mismatch_count: usize,
    pub residuals: Vec<ResidualSample>,
    pub passed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalesceAuditSummary {
    pub total_tracks: usize,
    pub total_vcas_reset: usize,
    pub total_sampled_ticks: usize,
    pub total_clamped_upper: usize,
    pub total_clamped_neginf: usize,
    pub total_mute_mismatches: usize,
    pub max_abs_residual_db: f64,
    pub tolerance_db: f64,
    pub all_passed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalescePlan {
    pub vcas: BTreeMap<String, VcaNode>,
    pub tracks: BTreeMap<String, SlaveTrack>,
    pub track_reports: BTreeMap<String, TrackCoalesceReport>,
    pub summary: CoalesceAuditSummary,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CoalesceError {
    EmptyId,
    InvalidDbValue { value: f64 },
    DuplicateVcaId { id: String },
    DuplicateTrackId { id: String },
    MissingParentVca { child_id: String, parent_id: String },
    VcaCycleDetected { id: String },
    VcaDepthExceeded { id: String, max_depth: usize },
    InvalidMuteSegment { start_tick: u64, end_tick: u64 },
    InvalidTolerance { value: f64 },
}

impl fmt::Display for CoalesceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId => write!(f, "节点标识不能为空"),
            Self::InvalidDbValue { value } => write!(f, "非法的分贝值：{value}"),
            Self::DuplicateVcaId { id } => write!(f, "存在重复的 VCA 标识：{id}"),
            Self::DuplicateTrackId { id } => write!(f, "存在重复的从属音轨标识：{id}"),
            Self::MissingParentVca {
                child_id,
                parent_id,
            } => write!(f, "节点 {child_id} 引用的父级 VCA 不存在：{parent_id}"),
            Self::VcaCycleDetected { id } => write!(f, "检测到 VCA 嵌套循环引用：{id}"),
            Self::VcaDepthExceeded { id, max_depth } => {
                write!(f, "VCA 嵌套层级超过上限（{max_depth}）：{id}")
            }
            Self::InvalidMuteSegment {
                start_tick,
                end_tick,
            } => write!(f, "静音区间非法：起点 {start_tick} 必须小于终点 {end_tick}"),
            Self::InvalidTolerance { value } => write!(f, "残差容忍阈值非法：{value}"),
        }
    }
}

impl Error for CoalesceError {}

pub fn fader_ceiling_db() -> f64 {
    MAX_FADER_DB
}

pub fn neg_inf_floor_db() -> f64 {
    NEG_INF_FLOOR_DB
}

pub fn default_residual_tolerance_db() -> f64 {
    DEFAULT_RESIDUAL_TOLERANCE_DB
}

pub fn is_effective_neg_inf(db: f64) -> bool {
    (db.is_infinite() && db.is_sign_negative()) || db <= NEG_INF_FLOOR_DB
}

pub fn sum_db(a: f64, b: f64) -> f64 {
    if is_effective_neg_inf(a) || is_effective_neg_inf(b) {
        return f64::NEG_INFINITY;
    }
    a + b
}

pub fn clamp_fader_db(db: f64) -> (f64, Option<ClampKind>) {
    if is_effective_neg_inf(db) {
        return (f64::NEG_INFINITY, Some(ClampKind::NegInfFloor));
    }
    if db > MAX_FADER_DB {
        return (MAX_FADER_DB, Some(ClampKind::UpperCeiling));
    }
    (db, None)
}

pub fn coalesce_vca_automation(
    vcas: &[VcaNode],
    tracks: &[SlaveTrack],
    tolerance_db: f64,
) -> Result<CoalescePlan, CoalesceError> {
    validate_tolerance(tolerance_db)?;
    let vca_map = index_and_validate_vcas(vcas)?;
    let track_map = index_and_validate_tracks(tracks, &vca_map)?;

    let mut reset_vcas = BTreeMap::new();
    for (id, node) in &vca_map {
        reset_vcas.insert(
            id.clone(),
            VcaNode {
                id: id.clone(),
                parent_vca_id: node.parent_vca_id.clone(),
                static_db: 0.0,
                lane: AutomationLane::unity(),
                mute: MuteLane::unmuted(),
            },
        );
    }

    let mut coalesced_tracks = BTreeMap::new();
    let mut track_reports = BTreeMap::new();
    let mut total_sampled_ticks = 0usize;
    let mut total_clamped_upper = 0usize;
    let mut total_clamped_neginf = 0usize;
    let mut total_mute_mismatches = 0usize;
    let mut global_max_residual = 0.0f64;
    let mut all_passed = true;

    for (track_id, track) in &track_map {
        let vca_chain = resolve_vca_chain(track.parent_vca_id.as_deref(), &vca_map, track_id)?;
        let union_ticks = collect_union_ticks(track, &vca_chain, &vca_map);

        let mut merged_mute = track.mute.clone();
        for vca_id in &vca_chain {
            if let Some(vca) = vca_map.get(vca_id) {
                merged_mute = merged_mute.merge_with(&vca.mute);
            }
        }

        let mut new_points = Vec::with_capacity(union_ticks.len());
        let mut residuals = Vec::with_capacity(union_ticks.len());
        let mut clamped_upper_count = 0usize;
        let mut clamped_neginf_count = 0usize;
        let mut mute_mismatch_count = 0usize;
        let mut track_max_residual = 0.0f64;

        for tick in &union_ticks {
            let expected_db = evaluate_expected_db(track, &vca_chain, &vca_map, *tick);
            let (clamped_db, clamp_kind) = clamp_fader_db(expected_db);
            let curve = choose_curve_at(track, &vca_chain, &vca_map, *tick);
            new_points.push(AutomationPoint {
                tick: *tick,
                db: clamped_db,
                curve,
            });

            if clamp_kind == Some(ClampKind::UpperCeiling) {
                clamped_upper_count += 1;
            } else if clamp_kind == Some(ClampKind::NegInfFloor) {
                clamped_neginf_count += 1;
            }

            let expected_muted = evaluate_expected_mute(track, &vca_chain, &vca_map, *tick);
            let actual_muted = merged_mute.is_muted_at(*tick);
            let mute_mismatch = expected_muted != actual_muted;
            if mute_mismatch {
                mute_mismatch_count += 1;
            }

            let residual_db = compute_residual_db(expected_db, clamped_db);
            let abs_residual = residual_db.abs();
            if abs_residual > track_max_residual {
                track_max_residual = abs_residual;
            }

            residuals.push(ResidualSample {
                track_id: track_id.clone(),
                tick: *tick,
                expected_db,
                coalesced_db: clamped_db,
                residual_db,
                clamp: clamp_kind,
                mute_mismatch,
            });
        }

        let new_lane = AutomationLane::from_points(new_points)?;
        let passed = track_max_residual <= tolerance_db && mute_mismatch_count == 0;
        if !passed {
            all_passed = false;
        }
        total_sampled_ticks += union_ticks.len();
        total_clamped_upper += clamped_upper_count;
        total_clamped_neginf += clamped_neginf_count;
        total_mute_mismatches += mute_mismatch_count;
        if track_max_residual > global_max_residual {
            global_max_residual = track_max_residual;
        }

        coalesced_tracks.insert(
            track_id.clone(),
            SlaveTrack {
                id: track_id.clone(),
                parent_vca_id: None,
                static_db: 0.0,
                lane: new_lane,
                mute: merged_mute,
            },
        );
        track_reports.insert(
            track_id.clone(),
            TrackCoalesceReport {
                track_id: track_id.clone(),
                vca_chain,
                sampled_ticks: union_ticks.len(),
                clamped_upper_count,
                clamped_neginf_count,
                max_abs_residual_db: track_max_residual,
                mute_mismatch_count,
                residuals,
                passed,
            },
        );
    }

    let summary = CoalesceAuditSummary {
        total_tracks: coalesced_tracks.len(),
        total_vcas_reset: reset_vcas.len(),
        total_sampled_ticks,
        total_clamped_upper,
        total_clamped_neginf,
        total_mute_mismatches,
        max_abs_residual_db: global_max_residual,
        tolerance_db,
        all_passed,
    };

    Ok(CoalescePlan {
        vcas: reset_vcas,
        tracks: coalesced_tracks,
        track_reports,
        summary,
    })
}

pub fn verify_unbound_residuals(
    plan: &CoalescePlan,
    input_vcas: &[VcaNode],
    input_tracks: &[SlaveTrack],
    tolerance_db: f64,
) -> Result<CoalesceAuditSummary, CoalesceError> {
    validate_tolerance(tolerance_db)?;
    let vca_map = index_and_validate_vcas(input_vcas)?;
    let track_map = index_and_validate_tracks(input_tracks, &vca_map)?;

    let mut total_sampled_ticks = 0usize;
    let mut total_clamped_upper = 0usize;
    let mut total_clamped_neginf = 0usize;
    let mut total_mute_mismatches = 0usize;
    let mut max_abs_residual = 0.0f64;
    let mut all_passed = true;

    for (track_id, src_track) in &track_map {
        let Some(dst_track) = plan.tracks.get(track_id) else {
            all_passed = false;
            continue;
        };
        if dst_track.parent_vca_id.is_some() {
            all_passed = false;
        }
        let vca_chain = resolve_vca_chain(src_track.parent_vca_id.as_deref(), &vca_map, track_id)?;
        let union_ticks = collect_union_ticks(src_track, &vca_chain, &vca_map);
        total_sampled_ticks += union_ticks.len();

        for tick in union_ticks {
            let expected_db = evaluate_expected_db(src_track, &vca_chain, &vca_map, tick);
            let (_, clamp_kind) = clamp_fader_db(expected_db);
            if clamp_kind == Some(ClampKind::UpperCeiling) {
                total_clamped_upper += 1;
            } else if clamp_kind == Some(ClampKind::NegInfFloor) {
                total_clamped_neginf += 1;
            }
            let actual_db = sum_db(dst_track.static_db, dst_track.lane.sample_db(tick));
            let residual = compute_residual_db(expected_db, actual_db).abs();
            if residual > max_abs_residual {
                max_abs_residual = residual;
            }
            if residual > tolerance_db {
                all_passed = false;
            }
            let expected_muted = evaluate_expected_mute(src_track, &vca_chain, &vca_map, tick);
            let actual_muted = dst_track.mute.is_muted_at(tick);
            if expected_muted != actual_muted {
                total_mute_mismatches += 1;
                all_passed = false;
            }
        }
    }

    for vca in plan.vcas.values() {
        if vca.static_db.abs() > tolerance_db || !vca.lane.is_unity() || vca.mute.static_muted {
            all_passed = false;
        }
    }

    Ok(CoalesceAuditSummary {
        total_tracks: track_map.len(),
        total_vcas_reset: plan.vcas.len(),
        total_sampled_ticks,
        total_clamped_upper,
        total_clamped_neginf,
        total_mute_mismatches,
        max_abs_residual_db: max_abs_residual,
        tolerance_db,
        all_passed,
    })
}

pub fn format_audit_report(plan: &CoalescePlan) -> String {
    let s = &plan.summary;
    let status = if s.all_passed {
        "通过"
    } else {
        "存在残差"
    };
    format!(
        "VCA 合并审计结果：{status}；音轨数：{}；归零 VCA 数：{}；采样点：{}；上限钳位：{}；负无穷钳位：{}；静音不一致：{}；最大绝对残差：{:.6} dB（阈值：{:.6} dB）",
        s.total_tracks,
        s.total_vcas_reset,
        s.total_sampled_ticks,
        s.total_clamped_upper,
        s.total_clamped_neginf,
        s.total_mute_mismatches,
        s.max_abs_residual_db,
        s.tolerance_db
    )
}

fn validate_db(db: f64) -> Result<(), CoalesceError> {
    if db.is_nan() || (db.is_infinite() && db.is_sign_positive()) {
        return Err(CoalesceError::InvalidDbValue { value: db });
    }
    Ok(())
}

fn validate_tolerance(value: f64) -> Result<(), CoalesceError> {
    if !value.is_finite() || value < 0.0 {
        return Err(CoalesceError::InvalidTolerance { value });
    }
    Ok(())
}

fn merge_sorted_segments(segments: Vec<MuteSegment>) -> Vec<MuteSegment> {
    let mut merged: Vec<MuteSegment> = Vec::with_capacity(segments.len());
    for segment in segments {
        if let Some(last) = merged.last_mut()
            && segment.start_tick <= last.end_tick
        {
            if segment.end_tick > last.end_tick {
                last.end_tick = segment.end_tick;
            }
            continue;
        }
        merged.push(segment);
    }
    merged
}

fn index_and_validate_vcas(vcas: &[VcaNode]) -> Result<BTreeMap<String, VcaNode>, CoalesceError> {
    let mut map = BTreeMap::new();
    for vca in vcas {
        if vca.id.trim().is_empty() {
            return Err(CoalesceError::EmptyId);
        }
        validate_db(vca.static_db)?;
        if map.contains_key(&vca.id) {
            return Err(CoalesceError::DuplicateVcaId { id: vca.id.clone() });
        }
        map.insert(vca.id.clone(), vca.clone());
    }
    for (id, vca) in &map {
        if let Some(parent_id) = &vca.parent_vca_id
            && !map.contains_key(parent_id)
        {
            return Err(CoalesceError::MissingParentVca {
                child_id: id.clone(),
                parent_id: parent_id.clone(),
            });
        }
    }
    for id in map.keys() {
        let _ = resolve_vca_chain(Some(id.as_str()), &map, id)?;
    }
    Ok(map)
}

fn index_and_validate_tracks(
    tracks: &[SlaveTrack],
    vca_map: &BTreeMap<String, VcaNode>,
) -> Result<BTreeMap<String, SlaveTrack>, CoalesceError> {
    let mut map = BTreeMap::new();
    for track in tracks {
        if track.id.trim().is_empty() {
            return Err(CoalesceError::EmptyId);
        }
        validate_db(track.static_db)?;
        if map.contains_key(&track.id) {
            return Err(CoalesceError::DuplicateTrackId {
                id: track.id.clone(),
            });
        }
        if let Some(parent_id) = &track.parent_vca_id
            && !vca_map.contains_key(parent_id)
        {
            return Err(CoalesceError::MissingParentVca {
                child_id: track.id.clone(),
                parent_id: parent_id.clone(),
            });
        }
        map.insert(track.id.clone(), track.clone());
    }
    Ok(map)
}

fn resolve_vca_chain(
    start_parent: Option<&str>,
    vca_map: &BTreeMap<String, VcaNode>,
    owner_id: &str,
) -> Result<Vec<String>, CoalesceError> {
    let mut chain = Vec::new();
    let mut visited = BTreeSet::new();
    let mut current = start_parent;
    while let Some(vca_id) = current {
        if !visited.insert(vca_id.to_string()) {
            return Err(CoalesceError::VcaCycleDetected {
                id: vca_id.to_string(),
            });
        }
        if chain.len() >= MAX_VCA_DEPTH {
            return Err(CoalesceError::VcaDepthExceeded {
                id: owner_id.to_string(),
                max_depth: MAX_VCA_DEPTH,
            });
        }
        let Some(node) = vca_map.get(vca_id) else {
            return Err(CoalesceError::MissingParentVca {
                child_id: owner_id.to_string(),
                parent_id: vca_id.to_string(),
            });
        };
        chain.push(vca_id.to_string());
        current = node.parent_vca_id.as_deref();
    }
    Ok(chain)
}

fn collect_union_ticks(
    track: &SlaveTrack,
    vca_chain: &[String],
    vca_map: &BTreeMap<String, VcaNode>,
) -> BTreeSet<u64> {
    let mut ticks = BTreeSet::new();
    ticks.insert(0);
    ticks.extend(track.lane.breakpoints());
    ticks.extend(track.mute.breakpoints());
    for vca_id in vca_chain {
        if let Some(vca) = vca_map.get(vca_id) {
            ticks.extend(vca.lane.breakpoints());
            ticks.extend(vca.mute.breakpoints());
        }
    }
    ticks
}

fn evaluate_expected_db(
    track: &SlaveTrack,
    vca_chain: &[String],
    vca_map: &BTreeMap<String, VcaNode>,
    tick: u64,
) -> f64 {
    let mut total = sum_db(track.static_db, track.lane.sample_db(tick));
    for vca_id in vca_chain {
        if let Some(vca) = vca_map.get(vca_id) {
            total = sum_db(total, vca.static_db);
            total = sum_db(total, vca.lane.sample_db(tick));
        }
    }
    total
}

fn evaluate_expected_mute(
    track: &SlaveTrack,
    vca_chain: &[String],
    vca_map: &BTreeMap<String, VcaNode>,
    tick: u64,
) -> bool {
    if track.mute.is_muted_at(tick) {
        return true;
    }
    for vca_id in vca_chain {
        if let Some(vca) = vca_map.get(vca_id)
            && vca.mute.is_muted_at(tick)
        {
            return true;
        }
    }
    false
}

fn choose_curve_at(
    track: &SlaveTrack,
    vca_chain: &[String],
    vca_map: &BTreeMap<String, VcaNode>,
    tick: u64,
) -> CoalesceCurveKind {
    if let Some(point) = track.lane.points.iter().find(|item| item.tick == tick)
        && point.curve == CoalesceCurveKind::Step
    {
        return CoalesceCurveKind::Step;
    }
    for vca_id in vca_chain {
        if let Some(vca) = vca_map.get(vca_id)
            && let Some(point) = vca.lane.points.iter().find(|item| item.tick == tick)
            && point.curve == CoalesceCurveKind::Step
        {
            return CoalesceCurveKind::Step;
        }
    }
    CoalesceCurveKind::Linear
}

fn compute_residual_db(expected_db: f64, actual_db: f64) -> f64 {
    if is_effective_neg_inf(expected_db) && is_effective_neg_inf(actual_db) {
        return 0.0;
    }
    expected_db - actual_db
}

#[cfg(test)]
mod tests;
