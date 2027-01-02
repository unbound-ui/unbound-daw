use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeRange {
    pub start: u64,
    pub end: u64,
}

impl TimeRange {
    pub fn new(start: u64, end: u64) -> Result<Self, PromoteError> {
        if start >= end {
            return Err(PromoteError::InvalidRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn contains_point(self, pos: u64) -> bool {
        pos >= self.start && pos < self.end
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let start = self.start.max(other.start);
        let end = self.end.min(other.end);
        if start < end {
            Some(Self { start, end })
        } else {
            None
        }
    }

    pub fn subtract(self, cut: Self) -> Vec<Self> {
        let Some(hit) = self.intersection(cut) else {
            return vec![self];
        };
        let mut out = Vec::new();
        if self.start < hit.start {
            out.push(Self {
                start: self.start,
                end: hit.start,
            });
        }
        if hit.end < self.end {
            out.push(Self {
                start: hit.end,
                end: self.end,
            });
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaylistRole {
    Main,
    Alternate,
    CompDraft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictPolicy {
    TrimExisting,
    KeepExisting,
    OverwriteAndSplit,
    RejectOverlap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipSegment {
    pub clip_id: ClipId,
    pub source_id: u64,
    pub range: TimeRange,
    pub source_offset: u64,
    pub gain_db_milli: i32,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub muted: bool,
    pub locked: bool,
    pub label: String,
}

impl ClipSegment {
    pub fn slice_to(&self, target: TimeRange, new_id: ClipId) -> Option<Self> {
        let clipped = self.range.intersection(target)?;
        let delta = clipped.start.saturating_sub(self.range.start);
        let new_fade_in = if clipped.start == self.range.start {
            self.fade_in_samples.min(clipped.len())
        } else {
            0
        };
        let new_fade_out = if clipped.end == self.range.end {
            self.fade_out_samples.min(clipped.len())
        } else {
            0
        };
        Some(Self {
            clip_id: new_id,
            source_id: self.source_id,
            range: clipped,
            source_offset: self.source_offset.saturating_add(delta),
            gain_db_milli: self.gain_db_milli,
            fade_in_samples: new_fade_in,
            fade_out_samples: new_fade_out,
            muted: self.muted,
            locked: self.locked,
            label: self.label.clone(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistLane {
    pub id: PlaylistId,
    pub name: String,
    pub role: PlaylistRole,
    pub solo: bool,
    pub muted: bool,
    pub clips: BTreeMap<u64, ClipSegment>,
}

impl PlaylistLane {
    pub fn new(id: PlaylistId, name: String, role: PlaylistRole) -> Self {
        Self {
            id,
            name,
            role,
            solo: false,
            muted: false,
            clips: BTreeMap::new(),
        }
    }

    pub fn insert_clip(&mut self, clip: ClipSegment) {
        self.clips.insert(clip.clip_id.0, clip);
    }

    pub fn sorted_clips(&self) -> Vec<ClipSegment> {
        let mut items: Vec<ClipSegment> = self.clips.values().cloned().collect();
        items.sort_by_key(|c| (c.range.start, c.range.end, c.clip_id.0));
        items
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrossfadeSpec {
    pub length_samples: u64,
    pub curve: CrossfadeCurve,
    pub center_ratio_bps: u16,
    pub min_guard_samples: u64,
}

impl Default for CrossfadeSpec {
    fn default() -> Self {
        Self {
            length_samples: 256,
            curve: CrossfadeCurve::EqualPower,
            center_ratio_bps: 5000,
            min_guard_samples: 16,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompSelection {
    pub source_playlist: PlaylistId,
    pub range: TimeRange,
    pub priority: u32,
    pub crossfade_override: Option<CrossfadeSpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PromotePolicy {
    pub conflict_policy: ConflictPolicy,
    pub crossfade: CrossfadeSpec,
    pub allow_muted_source: bool,
    pub respect_locked_target: bool,
    pub min_clip_samples: u64,
    pub auto_backup_main: bool,
    pub max_selections: usize,
}

impl Default for PromotePolicy {
    fn default() -> Self {
        Self {
            conflict_policy: ConflictPolicy::TrimExisting,
            crossfade: CrossfadeSpec::default(),
            allow_muted_source: false,
            respect_locked_target: true,
            min_clip_samples: 8,
            auto_backup_main: true,
            max_selections: 256,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrossfadeSeam {
    pub boundary: u64,
    pub range: TimeRange,
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub curve: CrossfadeCurve,
    pub clamped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimKind {
    TrimHead,
    TrimTail,
    Split,
    Remove,
    SkippedLocked,
    PreservedExisting,
    DroppedTooShort,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrimAction {
    pub kind: TrimKind,
    pub clip_id: ClipId,
    pub original_range: TimeRange,
    pub remaining_ranges: Vec<TimeRange>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackPlaylists {
    pub track_id: TrackId,
    pub main_playlist_id: PlaylistId,
    pub playlists: BTreeMap<u64, PlaylistLane>,
    pub next_clip_id: u64,
    pub next_playlist_id: u64,
}

impl TrackPlaylists {
    pub fn new(track_id: TrackId, main_playlist_name: String) -> Self {
        let main_id = PlaylistId(1);
        let main_lane = PlaylistLane::new(main_id, main_playlist_name, PlaylistRole::Main);
        let mut playlists = BTreeMap::new();
        playlists.insert(main_id.0, main_lane);
        Self {
            track_id,
            main_playlist_id: main_id,
            playlists,
            next_clip_id: 1,
            next_playlist_id: 2,
        }
    }

    pub fn add_playlist(
        &mut self,
        name: String,
        role: PlaylistRole,
    ) -> Result<PlaylistId, PromoteError> {
        if role == PlaylistRole::Main {
            return Err(PromoteError::DuplicateMainPlaylist(self.track_id));
        }
        let id = PlaylistId(self.next_playlist_id);
        self.next_playlist_id = self.next_playlist_id.saturating_add(1);
        self.playlists
            .insert(id.0, PlaylistLane::new(id, name, role));
        Ok(id)
    }

    pub fn allocate_clip_id(&mut self) -> ClipId {
        let id = ClipId(self.next_clip_id);
        self.next_clip_id = self.next_clip_id.saturating_add(1);
        id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromotePlan {
    pub track_id: TrackId,
    pub target_main_playlist: PlaylistId,
    pub backup_playlist_id: Option<PlaylistId>,
    pub resolved_selections: Vec<CompSelection>,
    pub promoted_clips: Vec<ClipSegment>,
    pub seams: Vec<CrossfadeSeam>,
    pub trim_actions: Vec<TrimAction>,
    pub result_clips: Vec<ClipSegment>,
    pub total_promoted_samples: u64,
    pub total_crossfade_samples: u64,
    pub next_clip_id: u64,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromoteError {
    InvalidRange {
        start: u64,
        end: u64,
    },
    InvalidCrossfadeRatio(u16),
    EmptySelections,
    TooManySelections {
        count: usize,
        max: usize,
    },
    ZeroMinClipSamples,
    DuplicateMainPlaylist(TrackId),
    MainPlaylistMissing(PlaylistId),
    TargetNotMain(PlaylistId),
    SourcePlaylistMissing(PlaylistId),
    CannotPromoteMainToSelf(PlaylistId),
    OverlapRejected {
        incoming: TimeRange,
        existing_clip_id: ClipId,
    },
    LockedConflict {
        incoming: TimeRange,
        existing_clip_id: ClipId,
    },
}

impl fmt::Display for PromoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { start, end } => {
                write!(f, "时间范围无效：起点 {start} 必须小于终点 {end}")
            }
            Self::InvalidCrossfadeRatio(ratio) => {
                write!(f, "交叉淡化中心比例无效：{ratio}，有效范围为 0..=10000")
            }
            Self::EmptySelections => write!(f, "精选提升选区列表不能为空"),
            Self::TooManySelections { count, max } => {
                write!(f, "精选选区数量超出上限：当前 {count}，上限 {max}")
            }
            Self::ZeroMinClipSamples => write!(f, "最小保留切片采样数必须大于 0"),
            Self::DuplicateMainPlaylist(track_id) => {
                write!(f, "音轨 {} 已存在主播放列表，禁止重复创建", track_id.0)
            }
            Self::MainPlaylistMissing(id) => {
                write!(f, "未找到主播放列表 {}", id.0)
            }
            Self::TargetNotMain(id) => {
                write!(f, "目标播放列表 {} 的角色不是主轨", id.0)
            }
            Self::SourcePlaylistMissing(id) => {
                write!(f, "未找到源播放列表 {}", id.0)
            }
            Self::CannotPromoteMainToSelf(id) => {
                write!(f, "禁止将主播放列表 {} 自身提升到主轨", id.0)
            }
            Self::OverlapRejected {
                incoming,
                existing_clip_id,
            } => write!(
                f,
                "冲突策略拒绝重叠：选区 [{}, {}) 与主轨切片 {} 重叠",
                incoming.start, incoming.end, existing_clip_id.0
            ),
            Self::LockedConflict {
                incoming,
                existing_clip_id,
            } => write!(
                f,
                "主轨切片 {} 已锁定，拒绝覆盖选区 [{}, {})",
                existing_clip_id.0, incoming.start, incoming.end
            ),
        }
    }
}

impl std::error::Error for PromoteError {}

pub fn validate_crossfade_spec(spec: &CrossfadeSpec) -> Result<(), PromoteError> {
    if spec.center_ratio_bps > 10_000 {
        return Err(PromoteError::InvalidCrossfadeRatio(spec.center_ratio_bps));
    }
    Ok(())
}

pub fn validate_policy(policy: &PromotePolicy) -> Result<(), PromoteError> {
    validate_crossfade_spec(&policy.crossfade)?;
    if policy.min_clip_samples == 0 {
        return Err(PromoteError::ZeroMinClipSamples);
    }
    if policy.max_selections == 0 {
        return Err(PromoteError::TooManySelections { count: 1, max: 0 });
    }
    Ok(())
}

pub fn validate_selection(sel: &CompSelection) -> Result<(), PromoteError> {
    if sel.range.is_empty() {
        return Err(PromoteError::InvalidRange {
            start: sel.range.start,
            end: sel.range.end,
        });
    }
    if let Some(spec) = &sel.crossfade_override {
        validate_crossfade_spec(spec)?;
    }
    Ok(())
}

pub fn resolve_selection_overlaps(selections: &[CompSelection]) -> Vec<CompSelection> {
    if selections.is_empty() {
        return Vec::new();
    }
    let mut points = BTreeSet::new();
    for sel in selections {
        if !sel.range.is_empty() {
            points.insert(sel.range.start);
            points.insert(sel.range.end);
        }
    }
    let coords: Vec<u64> = points.into_iter().collect();
    if coords.len() < 2 {
        return Vec::new();
    }

    let mut pieces: Vec<CompSelection> = Vec::new();
    for pair in coords.windows(2) {
        let start = pair[0];
        let end = pair[1];
        if start >= end {
            continue;
        }
        let span = TimeRange { start, end };
        let mut best: Option<(u32, usize, &CompSelection)> = None;
        for (idx, sel) in selections.iter().enumerate() {
            if sel.range.start <= start && sel.range.end >= end {
                match best {
                    None => best = Some((sel.priority, idx, sel)),
                    Some((bp, bi, _)) => {
                        if sel.priority > bp || (sel.priority == bp && idx > bi) {
                            best = Some((sel.priority, idx, sel));
                        }
                    }
                }
            }
        }
        if let Some((_, _, winner)) = best {
            pieces.push(CompSelection {
                source_playlist: winner.source_playlist,
                range: span,
                priority: winner.priority,
                crossfade_override: winner.crossfade_override,
            });
        }
    }

    let mut merged: Vec<CompSelection> = Vec::new();
    for piece in pieces {
        match merged.last_mut() {
            Some(last)
                if last.source_playlist == piece.source_playlist
                    && last.priority == piece.priority
                    && last.crossfade_override == piece.crossfade_override
                    && last.range.end == piece.range.start =>
            {
                last.range.end = piece.range.end;
            }
            _ => merged.push(piece),
        }
    }
    merged
}

pub fn compute_crossfade_range(
    boundary: u64,
    left_len: u64,
    right_len: u64,
    spec: &CrossfadeSpec,
) -> Option<(TimeRange, bool)> {
    if spec.length_samples == 0 || left_len == 0 || right_len == 0 {
        return None;
    }
    let ratio = u128::from(spec.center_ratio_bps);
    let desired_len = u128::from(spec.length_samples);
    let desired_left = ((desired_len * ratio) / 10_000) as u64;
    let desired_right = spec.length_samples.saturating_sub(desired_left);

    let max_left = left_len
        .saturating_sub(spec.min_guard_samples)
        .min(left_len / 2);
    let max_right = right_len
        .saturating_sub(spec.min_guard_samples)
        .min(right_len / 2);

    let usable_left = if max_left > 0 { max_left } else { left_len / 2 };
    let usable_right = if max_right > 0 {
        max_right
    } else {
        right_len / 2
    };

    let actual_left = desired_left.min(usable_left).min(boundary);
    let actual_right = desired_right.min(usable_right);
    let start = boundary.saturating_sub(actual_left);
    let end = boundary.saturating_add(actual_right);
    if start >= end {
        return None;
    }
    let clamped = actual_left < desired_left || actual_right < desired_right;
    Some((TimeRange { start, end }, clamped))
}

pub fn evaluate_crossfade_gains(curve: CrossfadeCurve, progress_bps: u16) -> (u16, u16) {
    let p = f64::from(progress_bps.min(10_000)) / 10_000.0;
    let (fade_out, fade_in) = match curve {
        CrossfadeCurve::Linear => (1.0 - p, p),
        CrossfadeCurve::EqualPower => {
            let angle = p * std::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurve::SCurve => {
            let s = p * p * (3.0 - 2.0 * p);
            (1.0 - s, s)
        }
        CrossfadeCurve::Exponential => {
            let out = (1.0 - p).powf(2.0);
            let inn = p.powf(2.0);
            (out, inn)
        }
        CrossfadeCurve::Logarithmic => {
            let out = (1.0 - p).sqrt();
            let inn = p.sqrt();
            (out, inn)
        }
    };
    let out_bps = (fade_out * 10_000.0).round().clamp(0.0, 10_000.0) as u16;
    let in_bps = (fade_in * 10_000.0).round().clamp(0.0, 10_000.0) as u16;
    (out_bps, in_bps)
}

fn subtract_ranges(base: TimeRange, cuts: &[TimeRange]) -> Vec<TimeRange> {
    let mut current = vec![base];
    for cut in cuts {
        let mut next = Vec::new();
        for span in current {
            next.extend(span.subtract(*cut));
        }
        current = next;
        if current.is_empty() {
            break;
        }
    }
    current
}

fn classify_trim_kind(original: TimeRange, remaining: &[TimeRange]) -> TrimKind {
    if remaining.is_empty() {
        TrimKind::Remove
    } else if remaining.len() >= 2 {
        TrimKind::Split
    } else if remaining[0].start > original.start && remaining[0].end == original.end {
        TrimKind::TrimHead
    } else {
        TrimKind::TrimTail
    }
}

pub fn plan_promote(
    track: &TrackPlaylists,
    selections: &[CompSelection],
    policy: &PromotePolicy,
) -> Result<PromotePlan, PromoteError> {
    validate_policy(policy)?;
    if selections.is_empty() {
        return Err(PromoteError::EmptySelections);
    }
    if selections.len() > policy.max_selections {
        return Err(PromoteError::TooManySelections {
            count: selections.len(),
            max: policy.max_selections,
        });
    }

    let main_lane = track
        .playlists
        .get(&track.main_playlist_id.0)
        .ok_or(PromoteError::MainPlaylistMissing(track.main_playlist_id))?;
    if main_lane.role != PlaylistRole::Main {
        return Err(PromoteError::TargetNotMain(track.main_playlist_id));
    }

    for sel in selections {
        validate_selection(sel)?;
        if sel.source_playlist == track.main_playlist_id {
            return Err(PromoteError::CannotPromoteMainToSelf(sel.source_playlist));
        }
        if !track.playlists.contains_key(&sel.source_playlist.0) {
            return Err(PromoteError::SourcePlaylistMissing(sel.source_playlist));
        }
    }

    let resolved = resolve_selection_overlaps(selections);
    let mut next_id = track.next_clip_id;
    let mut alloc_id = || -> ClipId {
        let id = ClipId(next_id);
        next_id = next_id.saturating_add(1);
        id
    };

    let mut trim_actions = Vec::new();
    let mut diagnostics = Vec::new();
    let existing_sorted = main_lane.sorted_clips();

    let mut raw_incoming: Vec<(ClipSegment, Option<CrossfadeSpec>)> = Vec::new();
    for sel in &resolved {
        let Some(src_lane) = track.playlists.get(&sel.source_playlist.0) else {
            return Err(PromoteError::SourcePlaylistMissing(sel.source_playlist));
        };
        if src_lane.muted && !policy.allow_muted_source {
            diagnostics.push(format!(
                "源播放列表 {} 处于静音状态，已跳过选区 [{}, {})",
                src_lane.id.0, sel.range.start, sel.range.end
            ));
            continue;
        }
        for src_clip in src_lane.sorted_clips() {
            if src_clip.muted && !policy.allow_muted_source {
                continue;
            }
            if let Some(sliced) = src_clip.slice_to(sel.range, alloc_id()) {
                if sliced.range.len() < policy.min_clip_samples {
                    trim_actions.push(TrimAction {
                        kind: TrimKind::DroppedTooShort,
                        clip_id: sliced.clip_id,
                        original_range: sliced.range,
                        remaining_ranges: Vec::new(),
                    });
                    continue;
                }
                raw_incoming.push((sliced, sel.crossfade_override));
            }
        }
    }

    let mut protected_ranges = Vec::new();
    if policy.respect_locked_target {
        for ex in &existing_sorted {
            if ex.locked {
                for (inc, _) in &raw_incoming {
                    if ex.range.overlaps(inc.range) {
                        if policy.conflict_policy == ConflictPolicy::RejectOverlap {
                            return Err(PromoteError::LockedConflict {
                                incoming: inc.range,
                                existing_clip_id: ex.clip_id,
                            });
                        }
                    }
                }
                protected_ranges.push(ex.range);
            }
        }
    }

    let mut incoming_after_policy: Vec<(ClipSegment, Option<CrossfadeSpec>)> = Vec::new();
    match policy.conflict_policy {
        ConflictPolicy::RejectOverlap => {
            for ex in &existing_sorted {
                for (inc, _) in &raw_incoming {
                    if ex.range.overlaps(inc.range) {
                        return Err(PromoteError::OverlapRejected {
                            incoming: inc.range,
                            existing_clip_id: ex.clip_id,
                        });
                    }
                }
            }
            incoming_after_policy = raw_incoming;
        }
        ConflictPolicy::KeepExisting => {
            let ex_ranges: Vec<TimeRange> = existing_sorted.iter().map(|c| c.range).collect();
            for (inc, ov) in raw_incoming {
                let pieces = subtract_ranges(inc.range, &ex_ranges);
                if pieces.len() == 1 && pieces[0] == inc.range {
                    incoming_after_policy.push((inc, ov));
                } else {
                    for span in pieces {
                        if span.len() < policy.min_clip_samples {
                            trim_actions.push(TrimAction {
                                kind: TrimKind::DroppedTooShort,
                                clip_id: inc.clip_id,
                                original_range: span,
                                remaining_ranges: Vec::new(),
                            });
                            continue;
                        }
                        if let Some(sub) = inc.slice_to(span, alloc_id()) {
                            incoming_after_policy.push((sub, ov));
                        }
                    }
                }
            }
        }
        ConflictPolicy::TrimExisting | ConflictPolicy::OverwriteAndSplit => {
            if protected_ranges.is_empty() {
                incoming_after_policy = raw_incoming;
            } else {
                for (inc, ov) in raw_incoming {
                    let pieces = subtract_ranges(inc.range, &protected_ranges);
                    if pieces.len() == 1 && pieces[0] == inc.range {
                        incoming_after_policy.push((inc, ov));
                    } else {
                        trim_actions.push(TrimAction {
                            kind: TrimKind::SkippedLocked,
                            clip_id: inc.clip_id,
                            original_range: inc.range,
                            remaining_ranges: pieces.clone(),
                        });
                        for span in pieces {
                            if span.len() < policy.min_clip_samples {
                                continue;
                            }
                            if let Some(sub) = inc.slice_to(span, alloc_id()) {
                                incoming_after_policy.push((sub, ov));
                            }
                        }
                    }
                }
            }
        }
    }

    let incoming_ranges: Vec<TimeRange> =
        incoming_after_policy.iter().map(|(c, _)| c.range).collect();
    let mut surviving_existing: Vec<ClipSegment> = Vec::new();
    match policy.conflict_policy {
        ConflictPolicy::RejectOverlap => {
            surviving_existing = existing_sorted;
        }
        ConflictPolicy::KeepExisting => {
            for ex in existing_sorted {
                if incoming_ranges.iter().any(|r| r.overlaps(ex.range)) {
                    trim_actions.push(TrimAction {
                        kind: TrimKind::PreservedExisting,
                        clip_id: ex.clip_id,
                        original_range: ex.range,
                        remaining_ranges: vec![ex.range],
                    });
                }
                surviving_existing.push(ex);
            }
        }
        ConflictPolicy::TrimExisting | ConflictPolicy::OverwriteAndSplit => {
            for ex in existing_sorted {
                if ex.locked && policy.respect_locked_target {
                    surviving_existing.push(ex);
                    continue;
                }
                let overlaps_any = incoming_ranges.iter().any(|r| r.overlaps(ex.range));
                if !overlaps_any {
                    surviving_existing.push(ex);
                    continue;
                }
                let pieces = subtract_ranges(ex.range, &incoming_ranges);
                let kept_pieces: Vec<TimeRange> = pieces
                    .into_iter()
                    .filter(|p| p.len() >= policy.min_clip_samples)
                    .collect();
                let kind = classify_trim_kind(ex.range, &kept_pieces);
                trim_actions.push(TrimAction {
                    kind,
                    clip_id: ex.clip_id,
                    original_range: ex.range,
                    remaining_ranges: kept_pieces.clone(),
                });
                for (idx, span) in kept_pieces.into_iter().enumerate() {
                    let cid = if idx == 0 { ex.clip_id } else { alloc_id() };
                    if let Some(sub) = ex.slice_to(span, cid) {
                        surviving_existing.push(sub);
                    }
                }
            }
        }
    }

    let promoted_clips: Vec<ClipSegment> = incoming_after_policy
        .iter()
        .map(|(c, _)| c.clone())
        .collect();
    let total_promoted_samples: u64 = promoted_clips.iter().map(|c| c.range.len()).sum();

    let mut override_by_clip: BTreeMap<u64, CrossfadeSpec> = BTreeMap::new();
    for (clip, ov) in &incoming_after_policy {
        if let Some(spec) = ov {
            override_by_clip.insert(clip.clip_id.0, *spec);
        }
    }

    let mut result_clips = surviving_existing;
    result_clips.extend(promoted_clips.iter().cloned());
    result_clips.sort_by_key(|c| (c.range.start, c.range.end, c.clip_id.0));

    let mut seams = Vec::new();
    let mut total_crossfade_samples: u64 = 0;
    if result_clips.len() >= 2 {
        for idx in 0..(result_clips.len() - 1) {
            let left_end = result_clips[idx].range.end;
            let right_start = result_clips[idx + 1].range.start;
            if left_end != right_start {
                continue;
            }
            let left_id = result_clips[idx].clip_id;
            let right_id = result_clips[idx + 1].clip_id;
            let spec = match override_by_clip.get(&right_id.0) {
                Some(s) => *s,
                None => match override_by_clip.get(&left_id.0) {
                    Some(s) => *s,
                    None => policy.crossfade,
                },
            };
            let left_len = result_clips[idx].range.len();
            let right_len = result_clips[idx + 1].range.len();
            if let Some((xf_range, clamped)) =
                compute_crossfade_range(left_end, left_len, right_len, &spec)
            {
                let fade_out = left_end.saturating_sub(xf_range.start);
                let fade_in = xf_range.end.saturating_sub(right_start);
                result_clips[idx].fade_out_samples = result_clips[idx]
                    .fade_out_samples
                    .max(fade_out)
                    .min(left_len);
                result_clips[idx + 1].fade_in_samples = result_clips[idx + 1]
                    .fade_in_samples
                    .max(fade_in)
                    .min(right_len);
                total_crossfade_samples = total_crossfade_samples.saturating_add(xf_range.len());
                seams.push(CrossfadeSeam {
                    boundary: left_end,
                    range: xf_range,
                    left_clip_id: left_id,
                    right_clip_id: right_id,
                    curve: spec.curve,
                    clamped,
                });
            }
        }
    }

    let backup_playlist_id = if policy.auto_backup_main {
        Some(PlaylistId(track.next_playlist_id))
    } else {
        None
    };

    Ok(PromotePlan {
        track_id: track.track_id,
        target_main_playlist: track.main_playlist_id,
        backup_playlist_id,
        resolved_selections: resolved,
        promoted_clips,
        seams,
        trim_actions,
        result_clips,
        total_promoted_samples,
        total_crossfade_samples,
        next_clip_id: next_id,
        diagnostics,
    })
}

pub fn apply_promote(
    track: &mut TrackPlaylists,
    selections: &[CompSelection],
    policy: &PromotePolicy,
) -> Result<PromotePlan, PromoteError> {
    let plan = plan_promote(track, selections, policy)?;
    if policy.auto_backup_main {
        let backup_id = PlaylistId(track.next_playlist_id);
        track.next_playlist_id = track.next_playlist_id.saturating_add(1);
        if let Some(main_lane) = track.playlists.get(&track.main_playlist_id.0) {
            let mut backup_lane = PlaylistLane::new(
                backup_id,
                format!("{}（提升前备份 #{}）", main_lane.name, backup_id.0),
                PlaylistRole::Alternate,
            );
            backup_lane.clips = main_lane.clips.clone();
            track.playlists.insert(backup_id.0, backup_lane);
        }
    }
    if let Some(main_lane) = track.playlists.get_mut(&track.main_playlist_id.0) {
        main_lane.clips.clear();
        for clip in &plan.result_clips {
            main_lane.insert_clip(clip.clone());
        }
    }
    track.next_clip_id = plan.next_clip_id;
    Ok(plan)
}

pub fn audit_main_lane_integrity(lane: &PlaylistLane) -> Vec<String> {
    let mut issues = Vec::new();
    let sorted = lane.sorted_clips();
    for clip in &sorted {
        if clip.range.is_empty() {
            issues.push(format!("切片 {} 的时间范围为空", clip.clip_id.0));
        }
        let len = clip.range.len();
        if clip.fade_in_samples > len {
            issues.push(format!(
                "切片 {} 的淡入长度 {} 超过切片长度 {}",
                clip.clip_id.0, clip.fade_in_samples, len
            ));
        }
        if clip.fade_out_samples > len {
            issues.push(format!(
                "切片 {} 的淡出长度 {} 超过切片长度 {}",
                clip.clip_id.0, clip.fade_out_samples, len
            ));
        }
    }
    if sorted.len() >= 2 {
        for pair in sorted.windows(2) {
            if pair[0].range.overlaps(pair[1].range) {
                issues.push(format!(
                    "切片 {} 与切片 {} 存在未解决重叠",
                    pair[0].clip_id.0, pair[1].clip_id.0
                ));
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests;
