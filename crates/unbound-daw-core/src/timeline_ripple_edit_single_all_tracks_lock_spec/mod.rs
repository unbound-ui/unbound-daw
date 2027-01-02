use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleEditError {
    EmptyTrackName,
    DuplicateTrackId(u64),
    TrackNotFound(u64),
    DuplicateClipId(u64),
    ClipNotFound(u64),
    InvalidClipRange {
        clip_id: u64,
        start: u64,
        end: u64,
    },
    InvalidFadeDuration {
        clip_id: u64,
    },
    DuplicateMarkerId(u64),
    InvalidEditRange {
        start: u64,
        end: u64,
    },
    ZeroDelta,
    SourceTrackLocked(u64),
    AnchorTrackMissing(u64),
    LockedTrackConflict(u64),
    TimeOverflow,
    TimeUnderflow,
    OverlapDetected {
        track_id: u64,
        left_clip: u64,
        right_clip: u64,
    },
}

impl fmt::Display for RippleEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackName => write!(f, "轨道名称不能为空"),
            Self::DuplicateTrackId(id) => write!(f, "轨道编号重复: {id}"),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道: {id}"),
            Self::DuplicateClipId(id) => write!(f, "片段编号重复: {id}"),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段: {id}"),
            Self::InvalidClipRange {
                clip_id,
                start,
                end,
            } => write!(f, "片段 {clip_id} 时间区间无效: [{start}, {end})"),
            Self::InvalidFadeDuration { clip_id } => {
                write!(f, "片段 {clip_id} 淡入淡出时长超过片段总长度")
            }
            Self::DuplicateMarkerId(id) => write!(f, "标记编号重复: {id}"),
            Self::InvalidEditRange { start, end } => {
                write!(f, "波纹编辑时间区间无效: [{start}, {end})")
            }
            Self::ZeroDelta => write!(f, "波纹编辑位移不能为零"),
            Self::SourceTrackLocked(id) => write!(f, "锚点轨道 {id} 已锁定，禁止执行波纹编辑"),
            Self::AnchorTrackMissing(id) => write!(f, "锚点轨道 {id} 不存在"),
            Self::LockedTrackConflict(id) => {
                write!(f, "轨道 {id} 已锁定，当前策略拒绝全轨波纹编辑")
            }
            Self::TimeOverflow => write!(f, "波纹编辑导致时间刻度上溢"),
            Self::TimeUnderflow => write!(f, "波纹编辑导致时间刻度下溢"),
            Self::OverlapDetected {
                track_id,
                left_clip,
                right_clip,
            } => write!(
                f,
                "轨道 {track_id} 存在片段重叠: {left_clip} 与 {right_clip}"
            ),
        }
    }
}

impl Error for RippleEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RippleScope {
    Off,
    SingleTrack,
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockedTrackPolicy {
    SkipLocked,
    AbortOnLockedConflict,
    ShiftUnlockedOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerLinkMode {
    Ignore,
    FollowEdit,
    FollowIfAfterAnchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    Cue,
    Section,
    TempoAnchor,
    TimeSignatureAnchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerProtection {
    Movable,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditOperationKind {
    InsertGap,
    DeleteRange,
    MoveRipple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    ClipShifted,
    ClipTrimmed,
    ClipRemoved,
    ClipSkippedLocked,
    MarkerShifted,
    MarkerRemoved,
    MarkerSkippedLocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleClip {
    pub clip_id: u64,
    pub track_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub locked: bool,
    pub group_id: Option<u64>,
}

impl RippleClip {
    pub fn new(
        clip_id: u64,
        track_id: u64,
        start_tick: u64,
        end_tick: u64,
        locked: bool,
    ) -> Result<Self, RippleEditError> {
        let clip = Self {
            clip_id,
            track_id,
            start_tick,
            end_tick,
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            locked,
            group_id: None,
        };
        clip.validate()?;
        Ok(clip)
    }

    pub fn with_fades(
        mut self,
        fade_in_ticks: u64,
        fade_out_ticks: u64,
    ) -> Result<Self, RippleEditError> {
        self.fade_in_ticks = fade_in_ticks;
        self.fade_out_ticks = fade_out_ticks;
        self.validate()?;
        Ok(self)
    }

    pub fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn validate(&self) -> Result<(), RippleEditError> {
        if self.end_tick <= self.start_tick {
            return Err(RippleEditError::InvalidClipRange {
                clip_id: self.clip_id,
                start: self.start_tick,
                end: self.end_tick,
            });
        }
        let dur = self.duration();
        let total_fade = self.fade_in_ticks.saturating_add(self.fade_out_ticks);
        if total_fade > dur {
            return Err(RippleEditError::InvalidFadeDuration {
                clip_id: self.clip_id,
            });
        }
        Ok(())
    }

    fn clamp_fades(&mut self) {
        let dur = self.duration();
        if self.fade_in_ticks > dur {
            self.fade_in_ticks = dur;
        }
        let remain = dur.saturating_sub(self.fade_in_ticks);
        if self.fade_out_ticks > remain {
            self.fade_out_ticks = remain;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleTrack {
    pub track_id: u64,
    pub name: String,
    pub locked: bool,
    pub ripple_enabled: bool,
    pub clips: BTreeMap<u64, RippleClip>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub marker_id: u64,
    pub position_tick: u64,
    pub kind: MarkerKind,
    pub protection: MarkerProtection,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditConfig {
    pub scope: RippleScope,
    pub locked_policy: LockedTrackPolicy,
    pub marker_mode: MarkerLinkMode,
    pub allow_tempo_marker_shift: bool,
    pub enforce_no_overlap: bool,
    pub preserve_clip_fade_clamping: bool,
}

impl Default for RippleEditConfig {
    fn default() -> Self {
        Self {
            scope: RippleScope::AllTracks,
            locked_policy: LockedTrackPolicy::SkipLocked,
            marker_mode: MarkerLinkMode::FollowIfAfterAnchor,
            allow_tempo_marker_shift: false,
            enforce_no_overlap: true,
            preserve_clip_fade_clamping: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditCommand {
    pub kind: EditOperationKind,
    pub anchor_track_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub delta_ticks: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub action: AuditAction,
    pub entity_id: u64,
    pub old_tick: u64,
    pub new_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditReport {
    pub shifted_clips: usize,
    pub trimmed_clips: usize,
    pub removed_clips: usize,
    pub skipped_locked_clips: usize,
    pub shifted_markers: usize,
    pub removed_markers: usize,
    pub skipped_locked_markers: usize,
    pub skipped_locked_tracks: BTreeSet<u64>,
    pub affected_tracks: BTreeSet<u64>,
    pub entries: Vec<AuditEntry>,
    pub checksum: u64,
}

impl RippleEditReport {
    fn empty() -> Self {
        Self {
            shifted_clips: 0,
            trimmed_clips: 0,
            removed_clips: 0,
            skipped_locked_clips: 0,
            shifted_markers: 0,
            removed_markers: 0,
            skipped_locked_markers: 0,
            skipped_locked_tracks: BTreeSet::new(),
            affected_tracks: BTreeSet::new(),
            entries: Vec::new(),
            checksum: 0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RippleTimeline {
    tracks: BTreeMap<u64, RippleTrack>,
    markers: BTreeMap<u64, TimelineMarker>,
    next_audit_seq: u64,
}

impl RippleTimeline {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            markers: BTreeMap::new(),
            next_audit_seq: 1,
        }
    }

    pub fn add_track(
        &mut self,
        track_id: u64,
        name: &str,
        locked: bool,
        ripple_enabled: bool,
    ) -> Result<(), RippleEditError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(RippleEditError::EmptyTrackName);
        }
        if self.tracks.contains_key(&track_id) {
            return Err(RippleEditError::DuplicateTrackId(track_id));
        }
        self.tracks.insert(
            track_id,
            RippleTrack {
                track_id,
                name: trimmed.to_owned(),
                locked,
                ripple_enabled,
                clips: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn set_track_locked(&mut self, track_id: u64, locked: bool) -> Result<(), RippleEditError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleEditError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn set_track_ripple_enabled(
        &mut self,
        track_id: u64,
        enabled: bool,
    ) -> Result<(), RippleEditError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleEditError::TrackNotFound(track_id))?;
        track.ripple_enabled = enabled;
        Ok(())
    }

    pub fn add_clip(&mut self, clip: RippleClip) -> Result<(), RippleEditError> {
        clip.validate()?;
        for existing_track in self.tracks.values() {
            if existing_track.clips.contains_key(&clip.clip_id) {
                return Err(RippleEditError::DuplicateClipId(clip.clip_id));
            }
        }
        let track = self
            .tracks
            .get_mut(&clip.track_id)
            .ok_or(RippleEditError::TrackNotFound(clip.track_id))?;
        track.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), RippleEditError> {
        if self.markers.contains_key(&marker.marker_id) {
            return Err(RippleEditError::DuplicateMarkerId(marker.marker_id));
        }
        self.markers.insert(marker.marker_id, marker);
        Ok(())
    }

    pub fn track(&self, track_id: u64) -> Option<&RippleTrack> {
        self.tracks.get(&track_id)
    }

    pub fn clip(&self, track_id: u64, clip_id: u64) -> Option<&RippleClip> {
        self.tracks.get(&track_id)?.clips.get(&clip_id)
    }

    pub fn marker(&self, marker_id: u64) -> Option<&TimelineMarker> {
        self.markers.get(&marker_id)
    }

    pub fn total_clips(&self) -> usize {
        self.tracks.values().map(|t| t.clips.len()).sum()
    }

    pub fn total_markers(&self) -> usize {
        self.markers.len()
    }

    pub fn validate_track_overlaps(&self, track_id: u64) -> Result<(), RippleEditError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(RippleEditError::TrackNotFound(track_id))?;
        let mut ordered: Vec<&RippleClip> = track.clips.values().collect();
        ordered.sort_by_key(|c| (c.start_tick, c.end_tick, c.clip_id));
        let mut idx = 1usize;
        while idx < ordered.len() {
            let left = ordered[idx - 1];
            let right = ordered[idx];
            if right.start_tick < left.end_tick {
                return Err(RippleEditError::OverlapDetected {
                    track_id,
                    left_clip: left.clip_id,
                    right_clip: right.clip_id,
                });
            }
            idx += 1;
        }
        Ok(())
    }

    pub fn apply_edit(
        &mut self,
        cmd: &RippleEditCommand,
        config: &RippleEditConfig,
    ) -> Result<RippleEditReport, RippleEditError> {
        let anchor = self
            .tracks
            .get(&cmd.anchor_track_id)
            .ok_or(RippleEditError::AnchorTrackMissing(cmd.anchor_track_id))?;
        if anchor.locked {
            return Err(RippleEditError::SourceTrackLocked(cmd.anchor_track_id));
        }

        match cmd.kind {
            EditOperationKind::InsertGap => {
                if cmd.delta_ticks <= 0 {
                    return Err(RippleEditError::ZeroDelta);
                }
            }
            EditOperationKind::DeleteRange => {
                if cmd.end_tick <= cmd.start_tick {
                    return Err(RippleEditError::InvalidEditRange {
                        start: cmd.start_tick,
                        end: cmd.end_tick,
                    });
                }
            }
            EditOperationKind::MoveRipple => {
                if cmd.delta_ticks == 0 {
                    return Err(RippleEditError::ZeroDelta);
                }
            }
        }

        let mut report = RippleEditReport::empty();
        if config.scope == RippleScope::Off {
            report.checksum = self.state_checksum();
            return Ok(report);
        }

        let target_track_ids =
            self.collect_target_tracks(cmd.anchor_track_id, config, &mut report)?;
        let mut staging_tracks = self.tracks.clone();
        let mut staging_markers = self.markers.clone();
        let mut seq = self.next_audit_seq;

        let signed_delta = match cmd.kind {
            EditOperationKind::InsertGap => cmd.delta_ticks,
            EditOperationKind::DeleteRange => {
                let width = cmd.end_tick.saturating_sub(cmd.start_tick);
                let neg = i64::try_from(width).map_err(|_| RippleEditError::TimeUnderflow)?;
                neg.checked_neg().ok_or(RippleEditError::TimeUnderflow)?
            }
            EditOperationKind::MoveRipple => cmd.delta_ticks,
        };

        for track_id in &target_track_ids {
            let track = match staging_tracks.get_mut(track_id) {
                Some(t) => t,
                None => continue,
            };
            let clip_ids: Vec<u64> = track.clips.keys().copied().collect();
            let mut track_changed = false;

            for clip_id in clip_ids {
                let mut clip = match track.clips.get(&clip_id).cloned() {
                    Some(c) => c,
                    None => continue,
                };
                match cmd.kind {
                    EditOperationKind::InsertGap => {
                        if clip.start_tick >= cmd.start_tick {
                            if clip.locked {
                                if config.locked_policy == LockedTrackPolicy::AbortOnLockedConflict
                                {
                                    return Err(RippleEditError::LockedTrackConflict(*track_id));
                                }
                                report.skipped_locked_clips += 1;
                                report.entries.push(push_entry(
                                    &mut seq,
                                    AuditAction::ClipSkippedLocked,
                                    clip_id,
                                    clip.start_tick,
                                    clip.start_tick,
                                ));
                                continue;
                            }
                            let old_start = clip.start_tick;
                            let new_start = apply_delta(clip.start_tick, signed_delta)?;
                            let new_end = apply_delta(clip.end_tick, signed_delta)?;
                            clip.start_tick = new_start;
                            clip.end_tick = new_end;
                            track.clips.insert(clip_id, clip);
                            track_changed = true;
                            report.shifted_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipShifted,
                                clip_id,
                                old_start,
                                new_start,
                            ));
                        }
                    }
                    EditOperationKind::DeleteRange => {
                        let range_start = cmd.start_tick;
                        let range_end = cmd.end_tick;
                        if clip.end_tick <= range_start {
                            continue;
                        }
                        if clip.locked {
                            if config.locked_policy == LockedTrackPolicy::AbortOnLockedConflict {
                                return Err(RippleEditError::LockedTrackConflict(*track_id));
                            }
                            report.skipped_locked_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipSkippedLocked,
                                clip_id,
                                clip.start_tick,
                                clip.start_tick,
                            ));
                            continue;
                        }
                        let old_start = clip.start_tick;
                        if clip.start_tick >= range_end {
                            let new_start = apply_delta(clip.start_tick, signed_delta)?;
                            let new_end = apply_delta(clip.end_tick, signed_delta)?;
                            clip.start_tick = new_start;
                            clip.end_tick = new_end;
                            track.clips.insert(clip_id, clip);
                            track_changed = true;
                            report.shifted_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipShifted,
                                clip_id,
                                old_start,
                                new_start,
                            ));
                        } else if clip.start_tick >= range_start && clip.end_tick <= range_end {
                            track.clips.remove(&clip_id);
                            track_changed = true;
                            report.removed_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipRemoved,
                                clip_id,
                                old_start,
                                range_start,
                            ));
                        } else if clip.start_tick < range_start && clip.end_tick > range_end {
                            let width = range_end.saturating_sub(range_start);
                            clip.end_tick = clip.end_tick.saturating_sub(width);
                            if config.preserve_clip_fade_clamping {
                                clip.clamp_fades();
                            }
                            track.clips.insert(clip_id, clip);
                            track_changed = true;
                            report.trimmed_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipTrimmed,
                                clip_id,
                                old_start,
                                old_start,
                            ));
                        } else if clip.start_tick < range_start {
                            clip.end_tick = range_start;
                            if config.preserve_clip_fade_clamping {
                                clip.clamp_fades();
                            }
                            track.clips.insert(clip_id, clip);
                            track_changed = true;
                            report.trimmed_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipTrimmed,
                                clip_id,
                                old_start,
                                old_start,
                            ));
                        } else {
                            let new_end = apply_delta(clip.end_tick, signed_delta)?;
                            clip.start_tick = range_start;
                            clip.end_tick = new_end;
                            if config.preserve_clip_fade_clamping {
                                clip.clamp_fades();
                            }
                            track.clips.insert(clip_id, clip);
                            track_changed = true;
                            report.trimmed_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipTrimmed,
                                clip_id,
                                old_start,
                                range_start,
                            ));
                        }
                    }
                    EditOperationKind::MoveRipple => {
                        if clip.start_tick >= cmd.start_tick {
                            if clip.locked {
                                if config.locked_policy == LockedTrackPolicy::AbortOnLockedConflict
                                {
                                    return Err(RippleEditError::LockedTrackConflict(*track_id));
                                }
                                report.skipped_locked_clips += 1;
                                report.entries.push(push_entry(
                                    &mut seq,
                                    AuditAction::ClipSkippedLocked,
                                    clip_id,
                                    clip.start_tick,
                                    clip.start_tick,
                                ));
                                continue;
                            }
                            let old_start = clip.start_tick;
                            let new_start = apply_delta(clip.start_tick, signed_delta)?;
                            let new_end = apply_delta(clip.end_tick, signed_delta)?;
                            clip.start_tick = new_start;
                            clip.end_tick = new_end;
                            track.clips.insert(clip_id, clip);
                            track_changed = true;
                            report.shifted_clips += 1;
                            report.entries.push(push_entry(
                                &mut seq,
                                AuditAction::ClipShifted,
                                clip_id,
                                old_start,
                                new_start,
                            ));
                        }
                    }
                }
            }

            if track_changed {
                report.affected_tracks.insert(*track_id);
            }
        }

        if config.enforce_no_overlap {
            for track_id in &target_track_ids {
                if let Some(track) = staging_tracks.get(track_id) {
                    let mut ordered: Vec<&RippleClip> = track.clips.values().collect();
                    ordered.sort_by_key(|c| (c.start_tick, c.end_tick, c.clip_id));
                    let mut idx = 1usize;
                    while idx < ordered.len() {
                        let left = ordered[idx - 1];
                        let right = ordered[idx];
                        if right.start_tick < left.end_tick {
                            return Err(RippleEditError::OverlapDetected {
                                track_id: *track_id,
                                left_clip: left.clip_id,
                                right_clip: right.clip_id,
                            });
                        }
                        idx += 1;
                    }
                }
            }
        }

        apply_marker_linkage(
            &mut staging_markers,
            cmd,
            config,
            signed_delta,
            &mut seq,
            &mut report,
        )?;

        self.tracks = staging_tracks;
        self.markers = staging_markers;
        self.next_audit_seq = seq;
        report.checksum = self.state_checksum();
        Ok(report)
    }

    fn collect_target_tracks(
        &self,
        anchor_track_id: u64,
        config: &RippleEditConfig,
        report: &mut RippleEditReport,
    ) -> Result<Vec<u64>, RippleEditError> {
        let mut ids = Vec::new();
        match config.scope {
            RippleScope::Off => {}
            RippleScope::SingleTrack => {
                ids.push(anchor_track_id);
            }
            RippleScope::AllTracks => {
                for (track_id, track) in &self.tracks {
                    if !track.ripple_enabled {
                        continue;
                    }
                    if track.locked {
                        match config.locked_policy {
                            LockedTrackPolicy::AbortOnLockedConflict => {
                                return Err(RippleEditError::LockedTrackConflict(*track_id));
                            }
                            LockedTrackPolicy::SkipLocked
                            | LockedTrackPolicy::ShiftUnlockedOnly => {
                                report.skipped_locked_tracks.insert(*track_id);
                                continue;
                            }
                        }
                    }
                    ids.push(*track_id);
                }
            }
        }
        Ok(ids)
    }

    pub fn state_checksum(&self) -> u64 {
        let mut hash: u64 = 14695981039346656037;
        for (track_id, track) in &self.tracks {
            hash = fnv1a_u64(hash, *track_id);
            hash = fnv1a_u64(hash, u64::from(track.locked));
            hash = fnv1a_u64(hash, u64::from(track.ripple_enabled));
            for (clip_id, clip) in &track.clips {
                hash = fnv1a_u64(hash, *clip_id);
                hash = fnv1a_u64(hash, clip.start_tick);
                hash = fnv1a_u64(hash, clip.end_tick);
                hash = fnv1a_u64(hash, clip.fade_in_ticks);
                hash = fnv1a_u64(hash, clip.fade_out_ticks);
                hash = fnv1a_u64(hash, u64::from(clip.locked));
            }
        }
        for (marker_id, marker) in &self.markers {
            hash = fnv1a_u64(hash, *marker_id);
            hash = fnv1a_u64(hash, marker.position_tick);
            hash = fnv1a_u64(hash, marker_protection_code(marker.protection));
        }
        hash
    }
}

fn apply_marker_linkage(
    markers: &mut BTreeMap<u64, TimelineMarker>,
    cmd: &RippleEditCommand,
    config: &RippleEditConfig,
    signed_delta: i64,
    seq: &mut u64,
    report: &mut RippleEditReport,
) -> Result<(), RippleEditError> {
    if config.marker_mode == MarkerLinkMode::Ignore {
        return Ok(());
    }
    if config.scope == RippleScope::SingleTrack
        && config.marker_mode == MarkerLinkMode::FollowIfAfterAnchor
    {
        return Ok(());
    }

    let marker_ids: Vec<u64> = markers.keys().copied().collect();
    for marker_id in marker_ids {
        let mut marker = match markers.get(&marker_id).cloned() {
            Some(m) => m,
            None => continue,
        };
        let is_tempo_kind = matches!(
            marker.kind,
            MarkerKind::TempoAnchor | MarkerKind::TimeSignatureAnchor
        );
        let is_protected = marker.protection == MarkerProtection::Locked
            || (is_tempo_kind && !config.allow_tempo_marker_shift);

        match cmd.kind {
            EditOperationKind::InsertGap | EditOperationKind::MoveRipple => {
                if marker.position_tick < cmd.start_tick {
                    continue;
                }
                if is_protected {
                    report.skipped_locked_markers += 1;
                    report.entries.push(push_entry(
                        seq,
                        AuditAction::MarkerSkippedLocked,
                        marker_id,
                        marker.position_tick,
                        marker.position_tick,
                    ));
                    continue;
                }
                let old_pos = marker.position_tick;
                let new_pos = apply_delta(marker.position_tick, signed_delta)?;
                marker.position_tick = new_pos;
                markers.insert(marker_id, marker);
                report.shifted_markers += 1;
                report.entries.push(push_entry(
                    seq,
                    AuditAction::MarkerShifted,
                    marker_id,
                    old_pos,
                    new_pos,
                ));
            }
            EditOperationKind::DeleteRange => {
                if marker.position_tick < cmd.start_tick {
                    continue;
                }
                if is_protected {
                    report.skipped_locked_markers += 1;
                    report.entries.push(push_entry(
                        seq,
                        AuditAction::MarkerSkippedLocked,
                        marker_id,
                        marker.position_tick,
                        marker.position_tick,
                    ));
                    continue;
                }
                let old_pos = marker.position_tick;
                if marker.position_tick < cmd.end_tick {
                    markers.remove(&marker_id);
                    report.removed_markers += 1;
                    report.entries.push(push_entry(
                        seq,
                        AuditAction::MarkerRemoved,
                        marker_id,
                        old_pos,
                        cmd.start_tick,
                    ));
                } else {
                    let new_pos = apply_delta(marker.position_tick, signed_delta)?;
                    marker.position_tick = new_pos;
                    markers.insert(marker_id, marker);
                    report.shifted_markers += 1;
                    report.entries.push(push_entry(
                        seq,
                        AuditAction::MarkerShifted,
                        marker_id,
                        old_pos,
                        new_pos,
                    ));
                }
            }
        }
    }
    Ok(())
}

fn apply_delta(base: u64, delta: i64) -> Result<u64, RippleEditError> {
    if delta >= 0 {
        base.checked_add(delta.unsigned_abs())
            .ok_or(RippleEditError::TimeOverflow)
    } else {
        base.checked_sub(delta.unsigned_abs())
            .ok_or(RippleEditError::TimeUnderflow)
    }
}

fn push_entry(
    seq: &mut u64,
    action: AuditAction,
    entity_id: u64,
    old_tick: u64,
    new_tick: u64,
) -> AuditEntry {
    let current = *seq;
    *seq = seq.saturating_add(1);
    AuditEntry {
        seq: current,
        action,
        entity_id,
        old_tick,
        new_tick,
    }
}

fn marker_protection_code(p: MarkerProtection) -> u64 {
    match p {
        MarkerProtection::Movable => 1,
        MarkerProtection::Locked => 2,
    }
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

#[cfg(test)]
mod tests;
