use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SUB_SCALE_I64: i64 = 1_000_000;
const SUB_SCALE_I128: i128 = 1_000_000;
const PPM_ONE_I64: i64 = 1_000_000;
const PPM_ONE_I128: i128 = 1_000_000;
const Q_REF_TIER_BONUS: u64 = 1_000_000_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransientId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumRole {
    Kick,
    Snare,
    HiHat,
    Tom,
    Overhead,
    Room,
    Auxiliary,
}

impl DrumRole {
    pub fn default_priority(self) -> u32 {
        match self {
            Self::Kick => 900,
            Self::Snare => 880,
            Self::Overhead => 700,
            Self::Tom => 600,
            Self::HiHat => 500,
            Self::Room => 400,
            Self::Auxiliary => 200,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Tom => "通鼓",
            Self::Overhead => "顶部话筒",
            Self::Room => "房间话筒",
            Self::Auxiliary => "辅助轨",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SamplePos {
    pub whole: i64,
    pub frac_sub: i64,
}

impl SamplePos {
    pub fn zero() -> Self {
        Self {
            whole: 0,
            frac_sub: 0,
        }
    }

    pub fn from_whole(whole: i64) -> Self {
        Self { whole, frac_sub: 0 }
    }

    pub fn from_sub_total(total_sub: i128) -> Self {
        let whole = total_sub.div_euclid(SUB_SCALE_I128) as i64;
        let frac_sub = total_sub.rem_euclid(SUB_SCALE_I128) as i64;
        Self { whole, frac_sub }
    }

    pub fn from_parts(whole: i64, frac_sub: i64) -> Self {
        let total = i128::from(whole) * SUB_SCALE_I128 + i128::from(frac_sub);
        Self::from_sub_total(total)
    }

    pub fn to_sub_total(self) -> i128 {
        i128::from(self.whole) * SUB_SCALE_I128 + i128::from(self.frac_sub)
    }

    pub fn add(self, other: Self) -> Self {
        Self::from_sub_total(self.to_sub_total() + other.to_sub_total())
    }

    pub fn sub(self, other: Self) -> Self {
        Self::from_sub_total(self.to_sub_total() - other.to_sub_total())
    }

    pub fn is_negative(self) -> bool {
        self.to_sub_total() < 0
    }

    pub fn is_zero_or_negative(self) -> bool {
        self.to_sub_total() <= 0
    }

    pub fn abs_diff_sub(self, other: Self) -> i128 {
        (self.to_sub_total() - other.to_sub_total()).abs()
    }

    pub fn scale_ppm(self, ratio_ppm: i64) -> Self {
        let num = self.to_sub_total() * i128::from(ratio_ppm);
        let scaled = if num >= 0 {
            (num + PPM_ONE_I128 / 2) / PPM_ONE_I128
        } else {
            (num - PPM_ONE_I128 / 2) / PPM_ONE_I128
        };
        Self::from_sub_total(scaled)
    }

    pub fn scale_around(self, anchor: Self, ratio_ppm: i64) -> Self {
        let delta = self.sub(anchor);
        anchor.add(delta.scale_ppm(ratio_ppm))
    }

    pub fn sub_scale() -> i64 {
        SUB_SCALE_I64
    }
}

impl Ord for SamplePos {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.to_sub_total().cmp(&other.to_sub_total())
    }
}

impl PartialOrd for SamplePos {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Default for SamplePos {
    fn default() -> Self {
        Self::zero()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhaseLockError {
    InvalidSampleRate(u32),
    InvalidClipDuration(ClipId),
    InvalidStretchRatio(i64),
    GroupNotFound(GroupId),
    TrackNotFound(TrackId),
    TrackNotInGroup(TrackId, GroupId),
    DuplicateTrack(TrackId),
    DuplicateClip(ClipId),
    DuplicateTransient(TransientId),
    EmptyGroup(GroupId),
    NoReferenceTrack(GroupId),
    PhaseDriftExceeded {
        track_id: TrackId,
        drift_sub: i128,
        max_allowed_sub: i64,
    },
    SplitOutOfBounds {
        clip_id: ClipId,
        split_pos: SamplePos,
    },
    TempUngroupNotActive(GroupId),
    TempUngroupAlreadyActive(GroupId),
    TempUngroupTrackNotPermitted(TrackId),
    ReferenceTrackLocked(TrackId),
    NegativeTimelinePosition(SamplePos),
    InvalidWindowSize(i64),
}

impl PhaseLockError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(sr) => {
                format!("采样率无效：{sr} Hz，必须大于 0。")
            }
            Self::InvalidClipDuration(cid) => {
                format!("片段 {} 的时长必须为正数。", cid.0)
            }
            Self::InvalidStretchRatio(ratio) => {
                format!("伸缩比例无效（百万分比 {ratio}），超出允许范围。")
            }
            Self::GroupNotFound(gid) => {
                format!("未找到编组 {}。", gid.0)
            }
            Self::TrackNotFound(tid) => {
                format!("未找到轨道 {}。", tid.0)
            }
            Self::TrackNotInGroup(tid, gid) => {
                format!("轨道 {} 不属于编组 {}。", tid.0, gid.0)
            }
            Self::DuplicateTrack(tid) => {
                format!("编组中已存在重复轨道 {}。", tid.0)
            }
            Self::DuplicateClip(cid) => {
                format!("编组中已存在重复片段 {}。", cid.0)
            }
            Self::DuplicateTransient(mid) => {
                format!("编组中已存在重复瞬态标记 {}。", mid.0)
            }
            Self::EmptyGroup(gid) => {
                format!("编组 {} 为空，无法执行相位锁定操作。", gid.0)
            }
            Self::NoReferenceTrack(gid) => {
                format!(
                    "编组 {} 未指定主参考轨，无法执行瞬态对齐或相位校验。",
                    gid.0
                )
            }
            Self::PhaseDriftExceeded {
                track_id,
                drift_sub,
                max_allowed_sub,
            } => {
                format!(
                    "轨道 {} 相位偏移超限：实测偏差 {drift_sub} 纳采样，最大允许 {max_allowed_sub} 纳采样。",
                    track_id.0
                )
            }
            Self::SplitOutOfBounds { clip_id, split_pos } => {
                format!(
                    "片段 {} 的剪切位置超出范围：{}.{:06} 采样。",
                    clip_id.0, split_pos.whole, split_pos.frac_sub
                )
            }
            Self::TempUngroupNotActive(gid) => {
                format!("编组 {} 当前未处于临时解组编辑状态。", gid.0)
            }
            Self::TempUngroupAlreadyActive(gid) => {
                format!("编组 {} 已处于临时解组编辑状态，禁止重复开启。", gid.0)
            }
            Self::TempUngroupTrackNotPermitted(tid) => {
                format!("轨道 {} 未获授权在当前临时解组会话中单独编辑。", tid.0)
            }
            Self::ReferenceTrackLocked(tid) => {
                format!(
                    "主参考轨 {} 已锁定，禁止在临时解组中破坏性单独移动。",
                    tid.0
                )
            }
            Self::NegativeTimelinePosition(pos) => {
                format!(
                    "编辑结果产生负时间轴位置：{}.{:06} 采样。",
                    pos.whole, pos.frac_sub
                )
            }
            Self::InvalidWindowSize(win) => {
                format!("瞬态仲裁窗口无效：{win} 纳采样，必须大于等于 0。")
            }
        }
    }
}

impl fmt::Display for PhaseLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for PhaseLockError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransientMarker {
    pub id: TransientId,
    pub clip_id: ClipId,
    pub position: SamplePos,
    pub strength: u16,
    pub confidence: u16,
    pub is_q_ref: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start: SamplePos,
    pub duration: SamplePos,
    pub source_offset: SamplePos,
    pub stretch_ratio_ppm: i64,
    pub phase_anchor: SamplePos,
    pub transients: BTreeMap<TransientId, TransientMarker>,
}

impl TrackClip {
    pub fn end(&self) -> SamplePos {
        self.start.add(self.duration)
    }

    pub fn contains_strictly(&self, pos: SamplePos) -> bool {
        pos > self.start && pos < self.end()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupTrack {
    pub id: TrackId,
    pub name: String,
    pub role: DrumRole,
    pub is_q_reference: bool,
    pub priority_weight: u32,
    pub expected_phase_offset: SamplePos,
    pub muted: bool,
    pub clips: BTreeMap<ClipId, TrackClip>,
}

impl GroupTrack {
    pub fn new(id: TrackId, name: String, role: DrumRole) -> Self {
        Self {
            id,
            name,
            role,
            is_q_reference: false,
            priority_weight: role.default_priority(),
            expected_phase_offset: SamplePos::zero(),
            muted: false,
            clips: BTreeMap::new(),
        }
    }

    pub fn primary_anchor(&self) -> Option<SamplePos> {
        self.clips.values().next().map(|c| c.phase_anchor)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseLockPolicy {
    pub sample_rate: u32,
    pub max_phase_drift_sub: i64,
    pub require_q_reference: bool,
    pub auto_align_to_q_ref: bool,
    pub min_transient_strength: u16,
    pub min_stretch_ratio_ppm: i64,
    pub max_stretch_ratio_ppm: i64,
    pub snap_back_on_regroup: bool,
    pub lock_reference_during_ungroup: bool,
}

impl PhaseLockPolicy {
    pub fn drum_bus_default(sample_rate: u32) -> Result<Self, PhaseLockError> {
        if sample_rate == 0 {
            return Err(PhaseLockError::InvalidSampleRate(sample_rate));
        }
        Ok(Self {
            sample_rate,
            max_phase_drift_sub: 100_000,
            require_q_reference: true,
            auto_align_to_q_ref: true,
            min_transient_strength: 120,
            min_stretch_ratio_ppm: 250_000,
            max_stretch_ratio_ppm: 4_000_000,
            snap_back_on_regroup: true,
            lock_reference_during_ungroup: true,
        })
    }

    pub fn validate(&self) -> Result<(), PhaseLockError> {
        if self.sample_rate == 0 {
            return Err(PhaseLockError::InvalidSampleRate(self.sample_rate));
        }
        if self.min_stretch_ratio_ppm <= 0
            || self.max_stretch_ratio_ppm < self.min_stretch_ratio_ppm
        {
            return Err(PhaseLockError::InvalidStretchRatio(
                self.min_stretch_ratio_ppm,
            ));
        }
        Ok(())
    }

    pub fn validate_ratio(&self, ratio_ppm: i64) -> Result<(), PhaseLockError> {
        if ratio_ppm < self.min_stretch_ratio_ppm || ratio_ppm > self.max_stretch_ratio_ppm {
            return Err(PhaseLockError::InvalidStretchRatio(ratio_ppm));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TempUngroupSnapshot {
    pub group_id: GroupId,
    pub permitted_tracks: BTreeSet<TrackId>,
    pub baseline_tracks: BTreeMap<TrackId, GroupTrack>,
    pub baseline_fingerprint: u64,
    pub reason: String,
    pub dirty_tracks: BTreeSet<TrackId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseAuditFinding {
    pub track_id: TrackId,
    pub clip_id: Option<ClipId>,
    pub measured_offset: SamplePos,
    pub expected_offset: SamplePos,
    pub drift_sub: i128,
    pub within_tolerance: bool,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseAuditReport {
    pub group_id: GroupId,
    pub reference_track: Option<TrackId>,
    pub checked_pairs: usize,
    pub violations: usize,
    pub max_abs_drift_sub: i128,
    pub findings: Vec<PhaseAuditFinding>,
    pub fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArbitratedTransient {
    pub source_track: TrackId,
    pub marker_id: TransientId,
    pub position: SamplePos,
    pub effective_score: u64,
    pub role: DrumRole,
    pub is_q_reference: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupEditSummary {
    pub operation: String,
    pub affected_tracks: BTreeSet<TrackId>,
    pub affected_clips: BTreeSet<ClipId>,
    pub created_clips: BTreeSet<ClipId>,
    pub restored_tracks: BTreeSet<TrackId>,
    pub phase_violations_after: usize,
    pub fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditGroupState {
    pub id: GroupId,
    pub name: String,
    pub phase_locked: bool,
    pub policy: PhaseLockPolicy,
    pub tracks: BTreeMap<TrackId, GroupTrack>,
    pub temp_ungroup: Option<TempUngroupSnapshot>,
    next_clip_id: u64,
    next_transient_id: u64,
    pub edit_history: Vec<GroupEditSummary>,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_tracks_fingerprint(group_id: GroupId, tracks: &BTreeMap<TrackId, GroupTrack>) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &group_id.0.to_le_bytes());
    for (tid, track) in tracks {
        fnv1a_update(&mut hash, &tid.0.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(track.is_q_reference)]);
        fnv1a_update(&mut hash, &track.expected_phase_offset.whole.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &track.expected_phase_offset.frac_sub.to_le_bytes(),
        );
        for (cid, clip) in &track.clips {
            fnv1a_update(&mut hash, &cid.0.to_le_bytes());
            fnv1a_update(&mut hash, &clip.start.whole.to_le_bytes());
            fnv1a_update(&mut hash, &clip.start.frac_sub.to_le_bytes());
            fnv1a_update(&mut hash, &clip.duration.whole.to_le_bytes());
            fnv1a_update(&mut hash, &clip.duration.frac_sub.to_le_bytes());
            fnv1a_update(&mut hash, &clip.source_offset.whole.to_le_bytes());
            fnv1a_update(&mut hash, &clip.source_offset.frac_sub.to_le_bytes());
            fnv1a_update(&mut hash, &clip.stretch_ratio_ppm.to_le_bytes());
            fnv1a_update(&mut hash, &clip.phase_anchor.whole.to_le_bytes());
            fnv1a_update(&mut hash, &clip.phase_anchor.frac_sub.to_le_bytes());
            for (mid, marker) in &clip.transients {
                fnv1a_update(&mut hash, &mid.0.to_le_bytes());
                fnv1a_update(&mut hash, &marker.position.whole.to_le_bytes());
                fnv1a_update(&mut hash, &marker.position.frac_sub.to_le_bytes());
                fnv1a_update(&mut hash, &marker.strength.to_le_bytes());
                fnv1a_update(&mut hash, &marker.confidence.to_le_bytes());
            }
        }
    }
    hash
}

fn score_transient(track: &GroupTrack, marker: &TransientMarker) -> u64 {
    let tier = if track.is_q_reference || marker.is_q_ref {
        Q_REF_TIER_BONUS
    } else {
        0
    };
    tier + u64::from(track.priority_weight) * 1000
        + u64::from(marker.strength) * 10
        + u64::from(marker.confidence)
}

impl EditGroupState {
    pub fn new(id: GroupId, name: String, policy: PhaseLockPolicy) -> Result<Self, PhaseLockError> {
        policy.validate()?;
        Ok(Self {
            id,
            name,
            phase_locked: true,
            policy,
            tracks: BTreeMap::new(),
            temp_ungroup: None,
            next_clip_id: 1,
            next_transient_id: 1,
            edit_history: Vec::new(),
        })
    }

    pub fn fingerprint(&self) -> u64 {
        compute_tracks_fingerprint(self.id, &self.tracks)
    }

    pub fn add_track(&mut self, track: GroupTrack) -> Result<(), PhaseLockError> {
        if self.tracks.contains_key(&track.id) {
            return Err(PhaseLockError::DuplicateTrack(track.id));
        }
        for clip in track.clips.values() {
            if clip.duration.is_zero_or_negative() {
                return Err(PhaseLockError::InvalidClipDuration(clip.id));
            }
            if clip.id.0 >= self.next_clip_id {
                self.next_clip_id = clip.id.0 + 1;
            }
            for mid in clip.transients.keys() {
                if mid.0 >= self.next_transient_id {
                    self.next_transient_id = mid.0 + 1;
                }
            }
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_clip(&mut self, track_id: TrackId, clip: TrackClip) -> Result<(), PhaseLockError> {
        if clip.duration.is_zero_or_negative() {
            return Err(PhaseLockError::InvalidClipDuration(clip.id));
        }
        self.policy.validate_ratio(clip.stretch_ratio_ppm)?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(PhaseLockError::TrackNotInGroup(track_id, self.id))?;
        if track.clips.contains_key(&clip.id) {
            return Err(PhaseLockError::DuplicateClip(clip.id));
        }
        if clip.id.0 >= self.next_clip_id {
            self.next_clip_id = clip.id.0 + 1;
        }
        for mid in clip.transients.keys() {
            if mid.0 >= self.next_transient_id {
                self.next_transient_id = mid.0 + 1;
            }
        }
        track.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn set_q_reference(
        &mut self,
        track_id: TrackId,
        enabled: bool,
    ) -> Result<(), PhaseLockError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(PhaseLockError::TrackNotInGroup(track_id, self.id))?;
        track.is_q_reference = enabled;
        for clip in track.clips.values_mut() {
            for marker in clip.transients.values_mut() {
                marker.is_q_ref = enabled;
            }
        }
        Ok(())
    }

    pub fn primary_q_reference_id(&self) -> Option<TrackId> {
        self.tracks
            .values()
            .filter(|t| t.is_q_reference)
            .max_by(|a, b| {
                a.priority_weight
                    .cmp(&b.priority_weight)
                    .then(b.id.cmp(&a.id))
            })
            .map(|t| t.id)
    }

    pub fn sync_translate(&mut self, delta: SamplePos) -> Result<GroupEditSummary, PhaseLockError> {
        if self.tracks.is_empty() {
            return Err(PhaseLockError::EmptyGroup(self.id));
        }
        if let Some(snap) = &self.temp_ungroup {
            return Err(PhaseLockError::TempUngroupAlreadyActive(snap.group_id));
        }

        for track in self.tracks.values() {
            for clip in track.clips.values() {
                let next_start = clip.start.add(delta);
                if next_start.is_negative() {
                    return Err(PhaseLockError::NegativeTimelinePosition(next_start));
                }
            }
        }

        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        for (tid, track) in &mut self.tracks {
            affected_tracks.insert(*tid);
            for (cid, clip) in &mut track.clips {
                affected_clips.insert(*cid);
                clip.start = clip.start.add(delta);
                clip.phase_anchor = clip.phase_anchor.add(delta);
                for marker in clip.transients.values_mut() {
                    marker.position = marker.position.add(delta);
                }
            }
        }

        let violations = self.count_violations_quiet();
        let summary = GroupEditSummary {
            operation: "同步平移".to_string(),
            affected_tracks,
            affected_clips,
            created_clips: BTreeSet::new(),
            restored_tracks: BTreeSet::new(),
            phase_violations_after: violations,
            fingerprint: self.fingerprint(),
        };
        self.edit_history.push(summary.clone());
        Ok(summary)
    }

    pub fn sync_split(&mut self, split_pos: SamplePos) -> Result<GroupEditSummary, PhaseLockError> {
        if self.tracks.is_empty() {
            return Err(PhaseLockError::EmptyGroup(self.id));
        }
        if let Some(snap) = &self.temp_ungroup {
            return Err(PhaseLockError::TempUngroupAlreadyActive(snap.group_id));
        }

        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut created_clips = BTreeSet::new();

        for (tid, track) in &mut self.tracks {
            let split_targets: Vec<ClipId> = track
                .clips
                .values()
                .filter(|c| c.contains_strictly(split_pos))
                .map(|c| c.id)
                .collect();

            if split_targets.is_empty() {
                continue;
            }
            affected_tracks.insert(*tid);

            for cid in split_targets {
                let mut left = match track.clips.get(&cid) {
                    Some(c) => c.clone(),
                    None => continue,
                };
                if !left.contains_strictly(split_pos) {
                    return Err(PhaseLockError::SplitOutOfBounds {
                        clip_id: cid,
                        split_pos,
                    });
                }
                let left_dur = split_pos.sub(left.start);
                let right_dur = left.end().sub(split_pos);
                let inv_ratio_ppm = if left.stretch_ratio_ppm > 0 {
                    (PPM_ONE_I128 * PPM_ONE_I128 / i128::from(left.stretch_ratio_ppm)) as i64
                } else {
                    PPM_ONE_I64
                };
                let src_delta = left_dur.scale_ppm(inv_ratio_ppm);
                let right_source_offset = left.source_offset.add(src_delta);

                let new_cid = ClipId(self.next_clip_id);
                self.next_clip_id += 1;

                let mut left_transients = BTreeMap::new();
                let mut right_transients = BTreeMap::new();
                for (mid, mut marker) in left.transients {
                    if marker.position < split_pos {
                        left_transients.insert(mid, marker);
                    } else {
                        marker.clip_id = new_cid;
                        right_transients.insert(mid, marker);
                    }
                }

                let right = TrackClip {
                    id: new_cid,
                    track_id: *tid,
                    start: split_pos,
                    duration: right_dur,
                    source_offset: right_source_offset,
                    stretch_ratio_ppm: left.stretch_ratio_ppm,
                    phase_anchor: split_pos,
                    transients: right_transients,
                };

                left.duration = left_dur;
                left.transients = left_transients;

                track.clips.insert(cid, left);
                track.clips.insert(new_cid, right);
                affected_clips.insert(cid);
                created_clips.insert(new_cid);
            }
        }

        let violations = self.count_violations_quiet();
        let summary = GroupEditSummary {
            operation: "同步剪切".to_string(),
            affected_tracks,
            affected_clips,
            created_clips,
            restored_tracks: BTreeSet::new(),
            phase_violations_after: violations,
            fingerprint: self.fingerprint(),
        };
        self.edit_history.push(summary.clone());
        Ok(summary)
    }

    pub fn sync_stretch(
        &mut self,
        anchor: SamplePos,
        ratio_ppm: i64,
    ) -> Result<GroupEditSummary, PhaseLockError> {
        if self.tracks.is_empty() {
            return Err(PhaseLockError::EmptyGroup(self.id));
        }
        if let Some(snap) = &self.temp_ungroup {
            return Err(PhaseLockError::TempUngroupAlreadyActive(snap.group_id));
        }
        self.policy.validate_ratio(ratio_ppm)?;

        for track in self.tracks.values() {
            for clip in track.clips.values() {
                let next_start = clip.start.scale_around(anchor, ratio_ppm);
                if next_start.is_negative() {
                    return Err(PhaseLockError::NegativeTimelinePosition(next_start));
                }
                let next_dur = clip.duration.scale_ppm(ratio_ppm);
                if next_dur.is_zero_or_negative() {
                    return Err(PhaseLockError::InvalidClipDuration(clip.id));
                }
                let combined_ratio = (i128::from(clip.stretch_ratio_ppm) * i128::from(ratio_ppm)
                    / PPM_ONE_I128) as i64;
                self.policy.validate_ratio(combined_ratio)?;
            }
        }

        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        for (tid, track) in &mut self.tracks {
            affected_tracks.insert(*tid);
            for (cid, clip) in &mut track.clips {
                affected_clips.insert(*cid);
                clip.start = clip.start.scale_around(anchor, ratio_ppm);
                clip.duration = clip.duration.scale_ppm(ratio_ppm);
                clip.phase_anchor = clip.phase_anchor.scale_around(anchor, ratio_ppm);
                clip.stretch_ratio_ppm = (i128::from(clip.stretch_ratio_ppm)
                    * i128::from(ratio_ppm)
                    / PPM_ONE_I128) as i64;
                for marker in clip.transients.values_mut() {
                    marker.position = marker.position.scale_around(anchor, ratio_ppm);
                }
            }
        }

        let violations = self.count_violations_quiet();
        let summary = GroupEditSummary {
            operation: "同步伸缩".to_string(),
            affected_tracks,
            affected_clips,
            created_clips: BTreeSet::new(),
            restored_tracks: BTreeSet::new(),
            phase_violations_after: violations,
            fingerprint: self.fingerprint(),
        };
        self.edit_history.push(summary.clone());
        Ok(summary)
    }

    pub fn arbitrate_transients(
        &self,
        window_sub: i64,
    ) -> Result<Vec<ArbitratedTransient>, PhaseLockError> {
        if window_sub < 0 {
            return Err(PhaseLockError::InvalidWindowSize(window_sub));
        }
        if self.tracks.is_empty() {
            return Err(PhaseLockError::EmptyGroup(self.id));
        }

        let mut candidates = Vec::new();
        for track in self.tracks.values() {
            if track.muted {
                continue;
            }
            for clip in track.clips.values() {
                for marker in clip.transients.values() {
                    if marker.strength < self.policy.min_transient_strength {
                        continue;
                    }
                    candidates.push(ArbitratedTransient {
                        source_track: track.id,
                        marker_id: marker.id,
                        position: marker.position,
                        effective_score: score_transient(track, marker),
                        role: track.role,
                        is_q_reference: track.is_q_reference || marker.is_q_ref,
                    });
                }
            }
        }

        candidates.sort_by(|a, b| {
            a.position
                .cmp(&b.position)
                .then(b.effective_score.cmp(&a.effective_score))
                .then(a.source_track.cmp(&b.source_track))
                .then(a.marker_id.cmp(&b.marker_id))
        });

        let mut winners: Vec<ArbitratedTransient> = Vec::new();
        for cand in candidates {
            if let Some(last) = winners.last_mut()
                && cand.position.abs_diff_sub(last.position) <= i128::from(window_sub)
            {
                let replace = cand.effective_score > last.effective_score
                    || (cand.effective_score == last.effective_score
                        && cand.source_track < last.source_track);
                if replace {
                    *last = cand;
                }
                continue;
            }
            winners.push(cand);
        }

        Ok(winners)
    }

    pub fn align_group_to_q_reference(
        &mut self,
        window_sub: i64,
    ) -> Result<GroupEditSummary, PhaseLockError> {
        if window_sub < 0 {
            return Err(PhaseLockError::InvalidWindowSize(window_sub));
        }
        let ref_id = self
            .primary_q_reference_id()
            .ok_or(PhaseLockError::NoReferenceTrack(self.id))?;

        let ref_anchor = self
            .tracks
            .get(&ref_id)
            .and_then(GroupTrack::primary_anchor)
            .ok_or(PhaseLockError::NoReferenceTrack(self.id))?;
        let ref_expected = self
            .tracks
            .get(&ref_id)
            .map(|t| t.expected_phase_offset)
            .unwrap_or_default();

        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();

        for (tid, track) in &mut self.tracks {
            if *tid == ref_id {
                continue;
            }
            let Some(current_anchor) = track.primary_anchor() else {
                continue;
            };
            let target_anchor = ref_anchor.add(track.expected_phase_offset.sub(ref_expected));
            let diff = target_anchor.sub(current_anchor);
            if diff.to_sub_total() == 0 {
                continue;
            }
            if diff.to_sub_total().abs() > i128::from(window_sub) {
                continue;
            }
            affected_tracks.insert(*tid);
            for (cid, clip) in &mut track.clips {
                let next_start = clip.start.add(diff);
                if next_start.is_negative() {
                    return Err(PhaseLockError::NegativeTimelinePosition(next_start));
                }
                clip.start = next_start;
                clip.phase_anchor = clip.phase_anchor.add(diff);
                for marker in clip.transients.values_mut() {
                    marker.position = marker.position.add(diff);
                }
                affected_clips.insert(*cid);
            }
        }

        let violations = self.count_violations_quiet();
        let summary = GroupEditSummary {
            operation: "主参考轨瞬态对齐".to_string(),
            affected_tracks,
            affected_clips,
            created_clips: BTreeSet::new(),
            restored_tracks: BTreeSet::new(),
            phase_violations_after: violations,
            fingerprint: self.fingerprint(),
        };
        self.edit_history.push(summary.clone());
        Ok(summary)
    }

    pub fn verify_phase_consistency(&self) -> Result<PhaseAuditReport, PhaseLockError> {
        if self.tracks.is_empty() {
            return Err(PhaseLockError::EmptyGroup(self.id));
        }
        let ref_id = match self.primary_q_reference_id() {
            Some(id) => id,
            None => {
                if self.policy.require_q_reference {
                    return Err(PhaseLockError::NoReferenceTrack(self.id));
                }
                return Ok(PhaseAuditReport {
                    group_id: self.id,
                    reference_track: None,
                    checked_pairs: 0,
                    violations: 0,
                    max_abs_drift_sub: 0,
                    findings: Vec::new(),
                    fingerprint: self.fingerprint(),
                });
            }
        };

        let ref_track = self
            .tracks
            .get(&ref_id)
            .ok_or(PhaseLockError::TrackNotFound(ref_id))?;
        if ref_track.clips.is_empty() {
            return Ok(PhaseAuditReport {
                group_id: self.id,
                reference_track: Some(ref_id),
                checked_pairs: 0,
                violations: 0,
                max_abs_drift_sub: 0,
                findings: Vec::new(),
                fingerprint: self.fingerprint(),
            });
        }

        let mut findings = Vec::new();
        let mut checked_pairs = 0usize;
        let mut violations = 0usize;
        let mut max_abs_drift_sub = 0i128;

        for track in self.tracks.values() {
            if track.id == ref_id {
                continue;
            }
            for clip in track.clips.values() {
                let Some(ref_clip) = ref_track
                    .clips
                    .values()
                    .min_by_key(|rc| clip.phase_anchor.abs_diff_sub(rc.phase_anchor))
                else {
                    continue;
                };
                checked_pairs += 1;
                let measured_offset = clip.phase_anchor.sub(ref_clip.phase_anchor);
                let expected_offset = track
                    .expected_phase_offset
                    .sub(ref_track.expected_phase_offset);
                let drift_sub = measured_offset.to_sub_total() - expected_offset.to_sub_total();
                let abs_drift = drift_sub.abs();
                if abs_drift > max_abs_drift_sub {
                    max_abs_drift_sub = abs_drift;
                }
                let within_tolerance = abs_drift <= i128::from(self.policy.max_phase_drift_sub);
                if !within_tolerance {
                    violations += 1;
                }
                let description = if within_tolerance {
                    format!("轨道 {} 片段 {} 相位一致。", track.id.0, clip.id.0)
                } else {
                    format!(
                        "轨道 {} 片段 {} 相位偏移 {drift_sub} 纳采样，超出阈值。",
                        track.id.0, clip.id.0
                    )
                };
                findings.push(PhaseAuditFinding {
                    track_id: track.id,
                    clip_id: Some(clip.id),
                    measured_offset,
                    expected_offset,
                    drift_sub,
                    within_tolerance,
                    description,
                });
            }
        }

        Ok(PhaseAuditReport {
            group_id: self.id,
            reference_track: Some(ref_id),
            checked_pairs,
            violations,
            max_abs_drift_sub,
            findings,
            fingerprint: self.fingerprint(),
        })
    }

    pub fn enforce_phase_consistency(&self) -> Result<PhaseAuditReport, PhaseLockError> {
        let report = self.verify_phase_consistency()?;
        for finding in &report.findings {
            if !finding.within_tolerance {
                return Err(PhaseLockError::PhaseDriftExceeded {
                    track_id: finding.track_id,
                    drift_sub: finding.drift_sub,
                    max_allowed_sub: self.policy.max_phase_drift_sub,
                });
            }
        }
        Ok(report)
    }

    pub fn begin_temp_ungroup(
        &mut self,
        permitted_tracks: BTreeSet<TrackId>,
        reason: String,
    ) -> Result<(), PhaseLockError> {
        if self.temp_ungroup.is_some() {
            return Err(PhaseLockError::TempUngroupAlreadyActive(self.id));
        }
        if self.tracks.is_empty() {
            return Err(PhaseLockError::EmptyGroup(self.id));
        }
        for tid in &permitted_tracks {
            let track = self
                .tracks
                .get(tid)
                .ok_or(PhaseLockError::TrackNotInGroup(*tid, self.id))?;
            if self.policy.lock_reference_during_ungroup && track.is_q_reference {
                return Err(PhaseLockError::ReferenceTrackLocked(*tid));
            }
        }
        let baseline_fingerprint = self.fingerprint();
        self.temp_ungroup = Some(TempUngroupSnapshot {
            group_id: self.id,
            permitted_tracks,
            baseline_tracks: self.tracks.clone(),
            baseline_fingerprint,
            reason,
            dirty_tracks: BTreeSet::new(),
        });
        Ok(())
    }

    pub fn edit_ungrouped_translate(
        &mut self,
        track_id: TrackId,
        delta: SamplePos,
    ) -> Result<(), PhaseLockError> {
        let snap = self
            .temp_ungroup
            .as_mut()
            .ok_or(PhaseLockError::TempUngroupNotActive(self.id))?;
        if !snap.permitted_tracks.contains(&track_id) {
            return Err(PhaseLockError::TempUngroupTrackNotPermitted(track_id));
        }
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(PhaseLockError::TrackNotInGroup(track_id, self.id))?;
        for clip in track.clips.values() {
            let next_start = clip.start.add(delta);
            if next_start.is_negative() {
                return Err(PhaseLockError::NegativeTimelinePosition(next_start));
            }
        }
        for clip in track.clips.values_mut() {
            clip.start = clip.start.add(delta);
            clip.phase_anchor = clip.phase_anchor.add(delta);
            for marker in clip.transients.values_mut() {
                marker.position = marker.position.add(delta);
            }
        }
        snap.dirty_tracks.insert(track_id);
        Ok(())
    }

    pub fn end_temp_ungroup_regroup(
        &mut self,
        force_snap_back: bool,
    ) -> Result<GroupEditSummary, PhaseLockError> {
        let snap = self
            .temp_ungroup
            .take()
            .ok_or(PhaseLockError::TempUngroupNotActive(self.id))?;

        let should_snap_back = force_snap_back || self.policy.snap_back_on_regroup;
        let mut restored_tracks = BTreeSet::new();

        if should_snap_back {
            for tid in &snap.dirty_tracks {
                if let Some(baseline) = snap.baseline_tracks.get(tid) {
                    self.tracks.insert(*tid, baseline.clone());
                    restored_tracks.insert(*tid);
                }
            }
        } else if let Err(err) = self.enforce_phase_consistency() {
            self.temp_ungroup = Some(snap);
            return Err(err);
        }

        let violations = self.count_violations_quiet();
        let summary = GroupEditSummary {
            operation: if should_snap_back {
                "结束临时解组并回弹保护".to_string()
            } else {
                "结束临时解组并保留编辑".to_string()
            },
            affected_tracks: snap.dirty_tracks,
            affected_clips: BTreeSet::new(),
            created_clips: BTreeSet::new(),
            restored_tracks,
            phase_violations_after: violations,
            fingerprint: self.fingerprint(),
        };
        self.edit_history.push(summary.clone());
        Ok(summary)
    }

    pub fn abort_temp_ungroup_revert(&mut self) -> Result<GroupEditSummary, PhaseLockError> {
        let snap = self
            .temp_ungroup
            .take()
            .ok_or(PhaseLockError::TempUngroupNotActive(self.id))?;
        let restored_tracks = snap.dirty_tracks.clone();
        self.tracks = snap.baseline_tracks;
        let summary = GroupEditSummary {
            operation: "中止临时解组并全量回滚".to_string(),
            affected_tracks: snap.dirty_tracks,
            affected_clips: BTreeSet::new(),
            created_clips: BTreeSet::new(),
            restored_tracks,
            phase_violations_after: self.count_violations_quiet(),
            fingerprint: self.fingerprint(),
        };
        self.edit_history.push(summary.clone());
        Ok(summary)
    }

    fn count_violations_quiet(&self) -> usize {
        self.verify_phase_consistency()
            .map(|r| r.violations)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests;
