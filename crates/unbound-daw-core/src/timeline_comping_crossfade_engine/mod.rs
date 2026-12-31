use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

pub const COMP_CROSSFADE_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_COMP_CROSSFADE_MS: f64 = 10.0;
pub const MIN_COMP_CROSSFADE_MS: f64 = 2.0;
pub const MAX_COMP_CROSSFADE_MS: f64 = 50.0;
pub const DEFAULT_ZERO_CROSS_RADIUS_MS: f64 = 5.0;
pub const MAX_ZERO_CROSS_RADIUS_MS: f64 = 20.0;
pub const MAX_COMP_UNDO_DEPTH: usize = 256;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const ZERO_EPSILON: f32 = 1e-6;
const CURVE_SAMPLE_POINTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompSliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeamCurveKind {
    #[default]
    EqualPower,
    EqualGain,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamCrossfadeSpec {
    pub duration_ms: f64,
    pub center_bias: f64,
    pub curve: SeamCurveKind,
    pub zero_cross_snap: bool,
    pub snap_radius_ms: f64,
}

impl Default for SeamCrossfadeSpec {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_COMP_CROSSFADE_MS,
            center_bias: 0.0,
            curve: SeamCurveKind::EqualPower,
            zero_cross_snap: true,
            snap_radius_ms: DEFAULT_ZERO_CROSS_RADIUS_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSliceRecord {
    pub slice_id: CompSliceId,
    pub take_lane_id: TakeLaneId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub gain_linear: f64,
    pub muted: bool,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
}

impl CompSliceRecord {
    pub fn length_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeWaveformBuffer {
    pub take_lane_id: TakeLaneId,
    pub sample_rate_hz: u32,
    pub samples: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedCrossfadeSeam {
    pub seam_key: u64,
    pub left_slice_id: CompSliceId,
    pub right_slice_id: CompSliceId,
    pub left_take_id: TakeLaneId,
    pub right_take_id: TakeLaneId,
    pub nominal_boundary_frame: u64,
    pub snapped_boundary_frame: u64,
    pub fade_start_frame: u64,
    pub fade_end_frame: u64,
    pub fade_frames: u32,
    pub curve: SeamCurveKind,
    pub zero_cross_adjusted: bool,
    pub snap_shift_frames: i64,
    pub power_sum_max_error: f64,
    pub gain_sum_max_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompCrossfadePlan {
    pub track_id: TimelineTrackId,
    pub sample_rate_hz: u32,
    pub revision: u64,
    pub slices: Vec<CompSliceRecord>,
    pub seams: Vec<PlannedCrossfadeSeam>,
    pub digest: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSnapshot {
    pub track_id: TimelineTrackId,
    pub sample_rate_hz: u32,
    pub revision: u64,
    pub default_spec: SeamCrossfadeSpec,
    pub slices: BTreeMap<CompSliceId, CompSliceRecord>,
    pub seam_overrides: BTreeMap<u64, SeamCrossfadeSpec>,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompUndoEntry {
    pub tx_id: u64,
    pub label_zh: String,
    pub before: CompSnapshot,
    pub after: CompSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompCrossfadeError {
    InvalidSampleRate,
    InvalidSliceRange,
    SliceNotFound(u64),
    TakeNotFound(u64),
    DuplicateSliceId(u64),
    SplitOutOfRange,
    InvalidCrossfadeDuration,
    InvalidCenterBias,
    InvalidSnapRadius,
    NonFiniteParameter,
    InvalidGain,
    InvalidSelectionRange,
    SeamNotAdjacent,
    NothingToUndo,
    NothingToRedo,
    SnapshotCorrupted,
    TrackMismatch,
    ArithmeticOverflow,
}

impl fmt::Display for CompCrossfadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidSliceRange => write!(f, "切片起止帧范围无效"),
            Self::SliceNotFound(id) => write!(f, "找不到指定切片编号：{id}"),
            Self::TakeNotFound(id) => write!(f, "找不到指定 Take 泳道编号：{id}"),
            Self::DuplicateSliceId(id) => write!(f, "切片编号重复：{id}"),
            Self::SplitOutOfRange => write!(f, "切分点不在切片有效区间内部"),
            Self::InvalidCrossfadeDuration => {
                write!(f, "交叉淡化时长超出允许范围（2 至 50 毫秒）")
            }
            Self::InvalidCenterBias => write!(f, "交叉淡化偏移必须在 -1.0 至 1.0 之间"),
            Self::InvalidSnapRadius => write!(f, "过零点吸附半径超出允许范围（0 至 20 毫秒）"),
            Self::NonFiniteParameter => write!(f, "参数包含非有限数值"),
            Self::InvalidGain => write!(f, "片段增益必须大于等于零且为有限数值"),
            Self::InvalidSelectionRange => write!(f, "选区起止范围无效"),
            Self::SeamNotAdjacent => write!(f, "指定切片不相邻，无法滑移接缝"),
            Self::NothingToUndo => write!(f, "撤销栈已空，无可撤销记录"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做记录"),
            Self::SnapshotCorrupted => write!(f, "撤销快照或确定性摘要校验失败"),
            Self::TrackMismatch => write!(f, "目标轨道与当前规划器不匹配"),
            Self::ArithmeticOverflow => write!(f, "帧位置或时间计算发生溢出"),
        }
    }
}

impl Error for CompCrossfadeError {}

pub fn validate_crossfade_spec(spec: SeamCrossfadeSpec) -> Result<(), CompCrossfadeError> {
    if !spec.duration_ms.is_finite()
        || !spec.center_bias.is_finite()
        || !spec.snap_radius_ms.is_finite()
    {
        return Err(CompCrossfadeError::NonFiniteParameter);
    }
    if !(MIN_COMP_CROSSFADE_MS..=MAX_COMP_CROSSFADE_MS).contains(&spec.duration_ms) {
        return Err(CompCrossfadeError::InvalidCrossfadeDuration);
    }
    if !(-1.0..=1.0).contains(&spec.center_bias) {
        return Err(CompCrossfadeError::InvalidCenterBias);
    }
    if !(0.0..=MAX_ZERO_CROSS_RADIUS_MS).contains(&spec.snap_radius_ms) {
        return Err(CompCrossfadeError::InvalidSnapRadius);
    }
    Ok(())
}

pub fn validate_slice_record(slice: &CompSliceRecord) -> Result<(), CompCrossfadeError> {
    if slice.end_frame <= slice.start_frame {
        return Err(CompCrossfadeError::InvalidSliceRange);
    }
    if !slice.gain_linear.is_finite() {
        return Err(CompCrossfadeError::NonFiniteParameter);
    }
    if slice.gain_linear < 0.0 {
        return Err(CompCrossfadeError::InvalidGain);
    }
    Ok(())
}

pub fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> Result<u32, CompCrossfadeError> {
    if sample_rate_hz == 0 {
        return Err(CompCrossfadeError::InvalidSampleRate);
    }
    if !ms.is_finite() || ms < 0.0 {
        return Err(CompCrossfadeError::NonFiniteParameter);
    }
    let raw = (ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !raw.is_finite() || raw < 0.0 || raw > f64::from(u32::MAX) {
        return Err(CompCrossfadeError::ArithmeticOverflow);
    }
    Ok(raw as u32)
}

pub fn evaluate_crossfade_gains(
    curve: SeamCurveKind,
    t: f64,
) -> Result<(f64, f64), CompCrossfadeError> {
    if !t.is_finite() {
        return Err(CompCrossfadeError::NonFiniteParameter);
    }
    let clamped = t.clamp(0.0, 1.0);
    let pair = match curve {
        SeamCurveKind::EqualPower => {
            let angle = clamped * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        SeamCurveKind::EqualGain => (1.0 - clamped, clamped),
        SeamCurveKind::SCurve => {
            let fade_out = 0.5 * (1.0 + (PI * clamped).cos());
            let fade_in = 0.5 * (1.0 - (PI * clamped).cos());
            (fade_out, fade_in)
        }
        SeamCurveKind::Logarithmic => {
            let k = 9.0;
            let denom = (1.0_f64 + k).ln();
            let fade_in = (1.0 + k * clamped).ln() / denom;
            let fade_out = (1.0 + k * (1.0 - clamped)).ln() / denom;
            (fade_out, fade_in)
        }
    };
    Ok(pair)
}

pub fn find_nearest_zero_crossing(
    samples: &[f32],
    target_index: usize,
    radius_frames: usize,
) -> (usize, bool) {
    if samples.is_empty() {
        return (target_index, false);
    }
    let max_idx = samples.len().saturating_sub(1);
    let center = target_index.min(max_idx);
    for distance in 0..=radius_frames {
        let left = center.saturating_sub(distance);
        let right = center.saturating_add(distance).min(max_idx);
        if is_zero_crossing_at(samples, left) {
            return (left, true);
        }
        if right != left && is_zero_crossing_at(samples, right) {
            return (right, true);
        }
    }
    (center, false)
}

fn is_zero_crossing_at(samples: &[f32], index: usize) -> bool {
    let Some(&curr) = samples.get(index) else {
        return false;
    };
    if !curr.is_finite() {
        return false;
    }
    if curr.abs() <= ZERO_EPSILON {
        return true;
    }
    if index == 0 {
        return false;
    }
    let Some(&prev) = samples.get(index - 1) else {
        return false;
    };
    if !prev.is_finite() {
        return false;
    }
    (prev < 0.0 && curr > 0.0) || (prev > 0.0 && curr < 0.0)
}

pub fn seam_key_for_pair(left_slice_id: CompSliceId, right_slice_id: CompSliceId) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    hash_u64(&mut state, left_slice_id.0);
    hash_u64(&mut state, right_slice_id.0);
    state
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn hash_u32(state: &mut u64, value: u32) {
    hash_bytes(state, &value.to_le_bytes());
}

fn hash_u64(state: &mut u64, value: u64) {
    hash_bytes(state, &value.to_le_bytes());
}

fn hash_i64(state: &mut u64, value: i64) {
    hash_bytes(state, &value.to_le_bytes());
}

fn hash_f64(state: &mut u64, value: f64) {
    let canonical = if value == 0.0 { 0.0 } else { value };
    hash_bytes(state, &canonical.to_bits().to_le_bytes());
}

fn hash_bool(state: &mut u64, value: bool) {
    hash_bytes(state, &[u8::from(value)]);
}

fn hash_curve(state: &mut u64, curve: SeamCurveKind) {
    let tag: u8 = match curve {
        SeamCurveKind::EqualPower => 1,
        SeamCurveKind::EqualGain => 2,
        SeamCurveKind::SCurve => 3,
        SeamCurveKind::Logarithmic => 4,
    };
    hash_bytes(state, &[tag]);
}

fn hash_spec(state: &mut u64, spec: &SeamCrossfadeSpec) {
    hash_f64(state, spec.duration_ms);
    hash_f64(state, spec.center_bias);
    hash_curve(state, spec.curve);
    hash_bool(state, spec.zero_cross_snap);
    hash_f64(state, spec.snap_radius_ms);
}

fn hash_slice(state: &mut u64, slice: &CompSliceRecord) {
    hash_u64(state, slice.slice_id.0);
    hash_u64(state, slice.take_lane_id.0);
    hash_u64(state, slice.start_frame);
    hash_u64(state, slice.end_frame);
    hash_u64(state, slice.source_offset_frames);
    hash_u64(state, slice.pre_handle_frames);
    hash_u64(state, slice.post_handle_frames);
    hash_f64(state, slice.gain_linear);
    hash_bool(state, slice.muted);
    hash_u32(state, slice.fade_in_frames);
    hash_u32(state, slice.fade_out_frames);
}

pub fn format_digest_hex(digest: u64) -> String {
    format!("{digest:016x}")
}

fn compute_snapshot_digest(
    track_id: TimelineTrackId,
    sample_rate_hz: u32,
    revision: u64,
    default_spec: &SeamCrossfadeSpec,
    slices: &BTreeMap<CompSliceId, CompSliceRecord>,
    seam_overrides: &BTreeMap<u64, SeamCrossfadeSpec>,
) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    hash_u32(&mut state, COMP_CROSSFADE_SCHEMA_VERSION);
    hash_u64(&mut state, track_id.0);
    hash_u32(&mut state, sample_rate_hz);
    hash_u64(&mut state, revision);
    hash_spec(&mut state, default_spec);
    hash_u64(&mut state, slices.len() as u64);
    for (id, slice) in slices {
        hash_u64(&mut state, id.0);
        hash_slice(&mut state, slice);
    }
    hash_u64(&mut state, seam_overrides.len() as u64);
    for (key, spec) in seam_overrides {
        hash_u64(&mut state, *key);
        hash_spec(&mut state, spec);
    }
    state
}

fn compute_plan_digest(
    track_id: TimelineTrackId,
    sample_rate_hz: u32,
    revision: u64,
    slices: &[CompSliceRecord],
    seams: &[PlannedCrossfadeSeam],
) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    hash_u32(&mut state, COMP_CROSSFADE_SCHEMA_VERSION);
    hash_u64(&mut state, track_id.0);
    hash_u32(&mut state, sample_rate_hz);
    hash_u64(&mut state, revision);
    hash_u64(&mut state, slices.len() as u64);
    for slice in slices {
        hash_slice(&mut state, slice);
    }
    hash_u64(&mut state, seams.len() as u64);
    for seam in seams {
        hash_u64(&mut state, seam.seam_key);
        hash_u64(&mut state, seam.left_slice_id.0);
        hash_u64(&mut state, seam.right_slice_id.0);
        hash_u64(&mut state, seam.left_take_id.0);
        hash_u64(&mut state, seam.right_take_id.0);
        hash_u64(&mut state, seam.nominal_boundary_frame);
        hash_u64(&mut state, seam.snapped_boundary_frame);
        hash_u64(&mut state, seam.fade_start_frame);
        hash_u64(&mut state, seam.fade_end_frame);
        hash_u32(&mut state, seam.fade_frames);
        hash_curve(&mut state, seam.curve);
        hash_bool(&mut state, seam.zero_cross_adjusted);
        hash_i64(&mut state, seam.snap_shift_frames);
        hash_f64(&mut state, seam.power_sum_max_error);
        hash_f64(&mut state, seam.gain_sum_max_error);
    }
    state
}

pub fn verify_snapshot_digest(snapshot: &CompSnapshot) -> bool {
    let recomputed = compute_snapshot_digest(
        snapshot.track_id,
        snapshot.sample_rate_hz,
        snapshot.revision,
        &snapshot.default_spec,
        &snapshot.slices,
        &snapshot.seam_overrides,
    );
    recomputed == snapshot.digest
}

pub fn verify_plan_digest(plan: &CompCrossfadePlan) -> bool {
    let recomputed = compute_plan_digest(
        plan.track_id,
        plan.sample_rate_hz,
        plan.revision,
        &plan.slices,
        &plan.seams,
    );
    recomputed == plan.digest && format_digest_hex(recomputed) == plan.digest_hex
}

fn measure_curve_errors(curve: SeamCurveKind) -> (f64, f64) {
    let mut power_err = 0.0_f64;
    let mut gain_err = 0.0_f64;
    for idx in 0..=CURVE_SAMPLE_POINTS {
        let t = idx as f64 / CURVE_SAMPLE_POINTS as f64;
        if let Ok((fade_out, fade_in)) = evaluate_crossfade_gains(curve, t) {
            let p_err = ((fade_out * fade_out) + (fade_in * fade_in) - 1.0).abs();
            let g_err = (fade_out + fade_in - 1.0).abs();
            if p_err > power_err {
                power_err = p_err;
            }
            if g_err > gain_err {
                gain_err = g_err;
            }
        }
    }
    (power_err, gain_err)
}

#[derive(Debug, Clone)]
pub struct CompCrossfadePlanner {
    track_id: TimelineTrackId,
    sample_rate_hz: u32,
    revision: u64,
    next_tx_id: u64,
    default_spec: SeamCrossfadeSpec,
    slices: BTreeMap<CompSliceId, CompSliceRecord>,
    seam_overrides: BTreeMap<u64, SeamCrossfadeSpec>,
    waveforms: BTreeMap<TakeLaneId, TakeWaveformBuffer>,
    undo_stack: Vec<CompUndoEntry>,
    redo_stack: Vec<CompUndoEntry>,
}

impl CompCrossfadePlanner {
    pub fn new(
        track_id: TimelineTrackId,
        sample_rate_hz: u32,
        default_spec: SeamCrossfadeSpec,
    ) -> Result<Self, CompCrossfadeError> {
        if sample_rate_hz == 0 {
            return Err(CompCrossfadeError::InvalidSampleRate);
        }
        validate_crossfade_spec(default_spec)?;
        Ok(Self {
            track_id,
            sample_rate_hz,
            revision: 0,
            next_tx_id: 1,
            default_spec,
            slices: BTreeMap::new(),
            seam_overrides: BTreeMap::new(),
            waveforms: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn track_id(&self) -> TimelineTrackId {
        self.track_id
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn slice_count(&self) -> usize {
        self.slices.len()
    }

    pub fn sorted_slices(&self) -> Vec<CompSliceRecord> {
        let mut items: Vec<CompSliceRecord> = self.slices.values().cloned().collect();
        items.sort_by_key(|item| (item.start_frame, item.slice_id));
        items
    }

    pub fn register_take_waveform(
        &mut self,
        waveform: TakeWaveformBuffer,
    ) -> Result<(), CompCrossfadeError> {
        if waveform.sample_rate_hz == 0 || waveform.sample_rate_hz != self.sample_rate_hz {
            return Err(CompCrossfadeError::InvalidSampleRate);
        }
        self.waveforms.insert(waveform.take_lane_id, waveform);
        Ok(())
    }

    pub fn capture_snapshot(&self) -> CompSnapshot {
        let digest = compute_snapshot_digest(
            self.track_id,
            self.sample_rate_hz,
            self.revision,
            &self.default_spec,
            &self.slices,
            &self.seam_overrides,
        );
        CompSnapshot {
            track_id: self.track_id,
            sample_rate_hz: self.sample_rate_hz,
            revision: self.revision,
            default_spec: self.default_spec,
            slices: self.slices.clone(),
            seam_overrides: self.seam_overrides.clone(),
            digest,
        }
    }

    pub fn deterministic_digest(&self) -> u64 {
        self.capture_snapshot().digest
    }

    pub fn deterministic_digest_hex(&self) -> String {
        format_digest_hex(self.deterministic_digest())
    }

    pub fn restore_snapshot(&mut self, snapshot: &CompSnapshot) -> Result<(), CompCrossfadeError> {
        if snapshot.track_id != self.track_id {
            return Err(CompCrossfadeError::TrackMismatch);
        }
        if snapshot.sample_rate_hz != self.sample_rate_hz {
            return Err(CompCrossfadeError::InvalidSampleRate);
        }
        if !verify_snapshot_digest(snapshot) {
            return Err(CompCrossfadeError::SnapshotCorrupted);
        }
        self.revision = snapshot.revision;
        self.default_spec = snapshot.default_spec;
        self.slices = snapshot.slices.clone();
        self.seam_overrides = snapshot.seam_overrides.clone();
        self.undo_stack.clear();
        self.redo_stack.clear();
        Ok(())
    }

    fn commit_mutation(
        &mut self,
        label_zh: &str,
        before: CompSnapshot,
    ) -> Result<u64, CompCrossfadeError> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
        let tx_id = self.next_tx_id;
        self.next_tx_id = self
            .next_tx_id
            .checked_add(1)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
        let after = self.capture_snapshot();
        if self.undo_stack.len() >= MAX_COMP_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(CompUndoEntry {
            tx_id,
            label_zh: label_zh.to_string(),
            before,
            after,
        });
        self.redo_stack.clear();
        Ok(tx_id)
    }

    pub fn insert_slice(
        &mut self,
        slice: CompSliceRecord,
        label_zh: &str,
    ) -> Result<u64, CompCrossfadeError> {
        validate_slice_record(&slice)?;
        if self.slices.contains_key(&slice.slice_id) {
            return Err(CompCrossfadeError::DuplicateSliceId(slice.slice_id.0));
        }
        let before = self.capture_snapshot();
        self.slices.insert(slice.slice_id, slice);
        self.commit_mutation(label_zh, before)
    }

    pub fn split_slice_at(
        &mut self,
        slice_id: CompSliceId,
        split_frame: u64,
        right_slice_id: CompSliceId,
    ) -> Result<u64, CompCrossfadeError> {
        if self.slices.contains_key(&right_slice_id) {
            return Err(CompCrossfadeError::DuplicateSliceId(right_slice_id.0));
        }
        let existing = self
            .slices
            .get(&slice_id)
            .cloned()
            .ok_or(CompCrossfadeError::SliceNotFound(slice_id.0))?;
        if split_frame <= existing.start_frame || split_frame >= existing.end_frame {
            return Err(CompCrossfadeError::SplitOutOfRange);
        }
        let left_len = split_frame
            .checked_sub(existing.start_frame)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
        let right_len = existing
            .end_frame
            .checked_sub(split_frame)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
        let right_source_offset = existing
            .source_offset_frames
            .checked_add(left_len)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
        let right_pre_handle = existing
            .pre_handle_frames
            .checked_add(left_len)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
        let left_post_handle = existing
            .post_handle_frames
            .checked_add(right_len)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;

        let left = CompSliceRecord {
            slice_id: existing.slice_id,
            take_lane_id: existing.take_lane_id,
            start_frame: existing.start_frame,
            end_frame: split_frame,
            source_offset_frames: existing.source_offset_frames,
            pre_handle_frames: existing.pre_handle_frames,
            post_handle_frames: left_post_handle,
            gain_linear: existing.gain_linear,
            muted: existing.muted,
            fade_in_frames: existing.fade_in_frames,
            fade_out_frames: 0,
        };
        let right = CompSliceRecord {
            slice_id: right_slice_id,
            take_lane_id: existing.take_lane_id,
            start_frame: split_frame,
            end_frame: existing.end_frame,
            source_offset_frames: right_source_offset,
            pre_handle_frames: right_pre_handle,
            post_handle_frames: existing.post_handle_frames,
            gain_linear: existing.gain_linear,
            muted: existing.muted,
            fade_in_frames: 0,
            fade_out_frames: existing.fade_out_frames,
        };

        let before = self.capture_snapshot();
        self.slices.insert(left.slice_id, left);
        self.slices.insert(right.slice_id, right);
        self.commit_mutation("切分 Take 片段", before)
    }

    pub fn quick_swipe_assign(
        &mut self,
        take_lane_id: TakeLaneId,
        start_frame: u64,
        end_frame: u64,
        next_slice_id: &mut u64,
        source_offset_frames: u64,
        handle_frames: u64,
    ) -> Result<u64, CompCrossfadeError> {
        if end_frame <= start_frame {
            return Err(CompCrossfadeError::InvalidSelectionRange);
        }
        let before = self.capture_snapshot();
        let existing_keys: Vec<CompSliceId> = self.slices.keys().copied().collect();
        let mut updated: BTreeMap<CompSliceId, CompSliceRecord> = BTreeMap::new();
        let mut used_ids: BTreeSet<CompSliceId> = BTreeSet::new();

        for key in existing_keys {
            let Some(item) = self.slices.get(&key).cloned() else {
                continue;
            };
            if item.end_frame <= start_frame || item.start_frame >= end_frame {
                used_ids.insert(item.slice_id);
                updated.insert(item.slice_id, item);
                continue;
            }
            if item.start_frame < start_frame {
                let trimmed_right = item
                    .end_frame
                    .checked_sub(start_frame)
                    .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
                let left_item = CompSliceRecord {
                    end_frame: start_frame,
                    post_handle_frames: item
                        .post_handle_frames
                        .checked_add(trimmed_right)
                        .ok_or(CompCrossfadeError::ArithmeticOverflow)?,
                    fade_out_frames: 0,
                    ..item.clone()
                };
                used_ids.insert(left_item.slice_id);
                updated.insert(left_item.slice_id, left_item);
            }
            if item.end_frame > end_frame {
                let delta = end_frame
                    .checked_sub(item.start_frame)
                    .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
                let right_id = if item.start_frame < start_frame {
                    allocate_unique_slice_id(next_slice_id, &used_ids)?
                } else {
                    item.slice_id
                };
                let right_item = CompSliceRecord {
                    slice_id: right_id,
                    start_frame: end_frame,
                    source_offset_frames: item
                        .source_offset_frames
                        .checked_add(delta)
                        .ok_or(CompCrossfadeError::ArithmeticOverflow)?,
                    pre_handle_frames: item
                        .pre_handle_frames
                        .checked_add(delta)
                        .ok_or(CompCrossfadeError::ArithmeticOverflow)?,
                    fade_in_frames: 0,
                    ..item
                };
                used_ids.insert(right_item.slice_id);
                updated.insert(right_item.slice_id, right_item);
            }
        }

        let new_id = allocate_unique_slice_id(next_slice_id, &used_ids)?;
        updated.insert(
            new_id,
            CompSliceRecord {
                slice_id: new_id,
                take_lane_id,
                start_frame,
                end_frame,
                source_offset_frames,
                pre_handle_frames: handle_frames,
                post_handle_frames: handle_frames,
                gain_linear: 1.0,
                muted: false,
                fade_in_frames: 0,
                fade_out_frames: 0,
            },
        );
        self.slices = updated;
        self.commit_mutation("划选并替换 Comping 区间", before)
    }

    pub fn slide_seam(
        &mut self,
        left_slice_id: CompSliceId,
        right_slice_id: CompSliceId,
        new_boundary_frame: u64,
    ) -> Result<u64, CompCrossfadeError> {
        let left = self
            .slices
            .get(&left_slice_id)
            .cloned()
            .ok_or(CompCrossfadeError::SliceNotFound(left_slice_id.0))?;
        let right = self
            .slices
            .get(&right_slice_id)
            .cloned()
            .ok_or(CompCrossfadeError::SliceNotFound(right_slice_id.0))?;
        if left.end_frame != right.start_frame {
            return Err(CompCrossfadeError::SeamNotAdjacent);
        }
        if new_boundary_frame <= left.start_frame || new_boundary_frame >= right.end_frame {
            return Err(CompCrossfadeError::SplitOutOfRange);
        }

        let shift = new_boundary_frame as i128 - left.end_frame as i128;
        let updated_left_post = if shift >= 0 {
            let ext = shift as u64;
            left.post_handle_frames.saturating_sub(ext)
        } else {
            let shrink = (-shift) as u64;
            left.post_handle_frames
                .checked_add(shrink)
                .ok_or(CompCrossfadeError::ArithmeticOverflow)?
        };
        let (updated_right_offset, updated_right_pre) = if shift >= 0 {
            let shrink = shift as u64;
            (
                right
                    .source_offset_frames
                    .checked_add(shrink)
                    .ok_or(CompCrossfadeError::ArithmeticOverflow)?,
                right
                    .pre_handle_frames
                    .checked_add(shrink)
                    .ok_or(CompCrossfadeError::ArithmeticOverflow)?,
            )
        } else {
            let ext = (-shift) as u64;
            (
                right.source_offset_frames.saturating_sub(ext),
                right.pre_handle_frames.saturating_sub(ext),
            )
        };

        let before = self.capture_snapshot();
        self.slices.insert(
            left.slice_id,
            CompSliceRecord {
                end_frame: new_boundary_frame,
                post_handle_frames: updated_left_post,
                ..left
            },
        );
        self.slices.insert(
            right.slice_id,
            CompSliceRecord {
                start_frame: new_boundary_frame,
                source_offset_frames: updated_right_offset,
                pre_handle_frames: updated_right_pre,
                ..right
            },
        );
        self.commit_mutation("滑移拼轨接缝边界", before)
    }

    pub fn set_seam_crossfade(
        &mut self,
        seam_key: u64,
        spec: SeamCrossfadeSpec,
    ) -> Result<u64, CompCrossfadeError> {
        validate_crossfade_spec(spec)?;
        let before = self.capture_snapshot();
        self.seam_overrides.insert(seam_key, spec);
        self.commit_mutation("更新接缝交叉淡化参数", before)
    }

    pub fn set_default_crossfade_spec(
        &mut self,
        spec: SeamCrossfadeSpec,
    ) -> Result<u64, CompCrossfadeError> {
        validate_crossfade_spec(spec)?;
        let before = self.capture_snapshot();
        self.default_spec = spec;
        self.commit_mutation("更新默认交叉淡化参数", before)
    }

    pub fn undo(&mut self) -> Result<u64, CompCrossfadeError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(CompCrossfadeError::NothingToUndo)?;
        if !verify_snapshot_digest(&entry.before) {
            return Err(CompCrossfadeError::SnapshotCorrupted);
        }
        self.revision = entry.before.revision;
        self.default_spec = entry.before.default_spec;
        self.slices = entry.before.slices.clone();
        self.seam_overrides = entry.before.seam_overrides.clone();
        let tx_id = entry.tx_id;
        self.redo_stack.push(entry);
        Ok(tx_id)
    }

    pub fn redo(&mut self) -> Result<u64, CompCrossfadeError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(CompCrossfadeError::NothingToRedo)?;
        if !verify_snapshot_digest(&entry.after) {
            return Err(CompCrossfadeError::SnapshotCorrupted);
        }
        self.revision = entry.after.revision;
        self.default_spec = entry.after.default_spec;
        self.slices = entry.after.slices.clone();
        self.seam_overrides = entry.after.seam_overrides.clone();
        let tx_id = entry.tx_id;
        self.undo_stack.push(entry);
        Ok(tx_id)
    }

    pub fn build_plan(&self) -> Result<CompCrossfadePlan, CompCrossfadeError> {
        let sorted = self.sorted_slices();
        let mut seams = Vec::new();
        for pair in sorted.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.end_frame != right.start_frame || left.take_lane_id == right.take_lane_id {
                continue;
            }
            if left.muted || right.muted {
                continue;
            }
            let key = seam_key_for_pair(left.slice_id, right.slice_id);
            let spec = self
                .seam_overrides
                .get(&key)
                .copied()
                .unwrap_or(self.default_spec);
            validate_crossfade_spec(spec)?;

            let requested_frames = ms_to_frames(spec.duration_ms, self.sample_rate_hz)?;
            let max_by_left = left.length_frames() / 2;
            let max_by_right = right.length_frames() / 2;
            let max_allowed_u64 = max_by_left.min(max_by_right);
            let max_allowed = max_allowed_u64.min(u64::from(u32::MAX)) as u32;
            let fade_frames = requested_frames.min(max_allowed);

            let nominal = left.end_frame;
            let (snapped, adjusted) = if spec.zero_cross_snap {
                self.snap_boundary_to_zero_crossing(left, right, nominal, spec.snap_radius_ms)?
            } else {
                (nominal, false)
            };

            let bias_factor = (spec.center_bias + 1.0) * 0.5;
            let pre_frames = ((f64::from(fade_frames) * (1.0 - bias_factor)).round()) as u64;
            let post_frames = u64::from(fade_frames).saturating_sub(pre_frames);

            let raw_start = snapped.saturating_sub(pre_frames).max(left.start_frame);
            let raw_end = snapped.saturating_add(post_frames).min(right.end_frame);
            let effective_fade_frames =
                raw_end.saturating_sub(raw_start).min(u64::from(u32::MAX)) as u32;
            let snap_shift = snapped as i64 - nominal as i64;
            let (power_sum_max_error, gain_sum_max_error) = measure_curve_errors(spec.curve);

            seams.push(PlannedCrossfadeSeam {
                seam_key: key,
                left_slice_id: left.slice_id,
                right_slice_id: right.slice_id,
                left_take_id: left.take_lane_id,
                right_take_id: right.take_lane_id,
                nominal_boundary_frame: nominal,
                snapped_boundary_frame: snapped,
                fade_start_frame: raw_start,
                fade_end_frame: raw_end,
                fade_frames: effective_fade_frames,
                curve: spec.curve,
                zero_cross_adjusted: adjusted,
                snap_shift_frames: snap_shift,
                power_sum_max_error,
                gain_sum_max_error,
            });
        }

        let digest = compute_plan_digest(
            self.track_id,
            self.sample_rate_hz,
            self.revision,
            &sorted,
            &seams,
        );
        let digest_hex = format_digest_hex(digest);
        Ok(CompCrossfadePlan {
            track_id: self.track_id,
            sample_rate_hz: self.sample_rate_hz,
            revision: self.revision,
            slices: sorted,
            seams,
            digest,
            digest_hex,
        })
    }

    fn snap_boundary_to_zero_crossing(
        &self,
        left: &CompSliceRecord,
        right: &CompSliceRecord,
        nominal_frame: u64,
        radius_ms: f64,
    ) -> Result<(u64, bool), CompCrossfadeError> {
        let radius = ms_to_frames(radius_ms, self.sample_rate_hz)? as usize;
        if radius == 0 {
            return Ok((nominal_frame, false));
        }

        let left_wave = self.waveforms.get(&left.take_lane_id);
        let right_wave = self.waveforms.get(&right.take_lane_id);
        let mut best_shift: Option<i64> = None;
        let mut best_score = f64::MAX;

        for shift in -(radius as i64)..=(radius as i64) {
            let candidate_i128 = nominal_frame as i128 + shift as i128;
            if candidate_i128 <= left.start_frame as i128
                || candidate_i128 >= right.end_frame as i128
            {
                continue;
            }
            let candidate = candidate_i128 as u64;
            let mut is_cross = false;
            let mut score = (shift.abs() as f64) * 1e-4;

            if let Some(wave) = left_wave {
                let src_idx = left
                    .source_offset_frames
                    .saturating_add(candidate.saturating_sub(left.start_frame))
                    as usize;
                if let Some(&amp) = wave.samples.get(src_idx) {
                    if is_zero_crossing_at(&wave.samples, src_idx) {
                        is_cross = true;
                    }
                    score += f64::from(amp.abs());
                }
            }
            if let Some(wave) = right_wave {
                let src_idx = right
                    .source_offset_frames
                    .saturating_add(candidate.saturating_sub(right.start_frame))
                    as usize;
                if let Some(&amp) = wave.samples.get(src_idx) {
                    if is_zero_crossing_at(&wave.samples, src_idx) {
                        is_cross = true;
                    }
                    score += f64::from(amp.abs());
                }
            }

            if is_cross && score < best_score {
                best_score = score;
                best_shift = Some(shift);
            }
        }

        match best_shift {
            Some(shift) => Ok(((nominal_frame as i128 + shift as i128) as u64, true)),
            None => Ok((nominal_frame, false)),
        }
    }

    pub fn render_comp_block(
        &self,
        plan: &CompCrossfadePlan,
        start_frame: u64,
        frame_count: usize,
    ) -> Result<Vec<f32>, CompCrossfadeError> {
        if plan.track_id != self.track_id {
            return Err(CompCrossfadeError::TrackMismatch);
        }
        if !verify_plan_digest(plan) {
            return Err(CompCrossfadeError::SnapshotCorrupted);
        }
        let mut out = vec![0.0_f32; frame_count];
        for (offset, slot) in out.iter_mut().enumerate() {
            let abs_frame = start_frame
                .checked_add(offset as u64)
                .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
            let mut mixed = 0.0_f64;
            let mut in_seam = false;

            for seam in &plan.seams {
                if seam.fade_frames == 0
                    || abs_frame < seam.fade_start_frame
                    || abs_frame >= seam.fade_end_frame
                {
                    continue;
                }
                let span = seam.fade_end_frame.saturating_sub(seam.fade_start_frame);
                if span == 0 {
                    continue;
                }
                let t = abs_frame.saturating_sub(seam.fade_start_frame) as f64 / span as f64;
                let (fade_out, fade_in) = evaluate_crossfade_gains(seam.curve, t)?;
                let left_sample = self
                    .sample_for_slice_id(&plan.slices, seam.left_slice_id, abs_frame)
                    .unwrap_or(0.0);
                let right_sample = self
                    .sample_for_slice_id(&plan.slices, seam.right_slice_id, abs_frame)
                    .unwrap_or(0.0);
                mixed += left_sample * fade_out + right_sample * fade_in;
                in_seam = true;
                break;
            }

            if !in_seam {
                for slice in &plan.slices {
                    if slice.muted || abs_frame < slice.start_frame || abs_frame >= slice.end_frame
                    {
                        continue;
                    }
                    mixed += self.read_slice_sample(slice, abs_frame);
                    break;
                }
            }
            *slot = mixed as f32;
        }
        Ok(out)
    }

    fn sample_for_slice_id(
        &self,
        slices: &[CompSliceRecord],
        slice_id: CompSliceId,
        abs_frame: u64,
    ) -> Option<f64> {
        let slice = slices.iter().find(|item| item.slice_id == slice_id)?;
        if slice.muted {
            return Some(0.0);
        }
        Some(self.read_slice_sample(slice, abs_frame))
    }

    fn read_slice_sample(&self, slice: &CompSliceRecord, abs_frame: u64) -> f64 {
        let Some(wave) = self.waveforms.get(&slice.take_lane_id) else {
            return 0.0;
        };
        let src_frame = if abs_frame >= slice.start_frame {
            slice
                .source_offset_frames
                .saturating_add(abs_frame.saturating_sub(slice.start_frame))
        } else {
            let back = slice.start_frame.saturating_sub(abs_frame);
            slice.source_offset_frames.saturating_sub(back)
        };
        let raw = wave.samples.get(src_frame as usize).copied().unwrap_or(0.0);
        if raw.is_finite() {
            f64::from(raw) * slice.gain_linear
        } else {
            0.0
        }
    }
}

fn allocate_unique_slice_id(
    next_slice_id: &mut u64,
    used_ids: &BTreeSet<CompSliceId>,
) -> Result<CompSliceId, CompCrossfadeError> {
    loop {
        let candidate = CompSliceId(*next_slice_id);
        *next_slice_id = next_slice_id
            .checked_add(1)
            .ok_or(CompCrossfadeError::ArithmeticOverflow)?;
        if !used_ids.contains(&candidate) {
            return Ok(candidate);
        }
    }
}

#[cfg(test)]
mod tests;
