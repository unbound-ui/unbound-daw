use std::collections::{BTreeMap, BTreeSet};

use super::error::RippleEditError;
use super::types::{
    MAX_RIPPLE_CLIPS_PER_TRACK, MAX_UNDO_JOURNAL_ENTRIES, RippleClipDelta, RippleClipId,
    RippleClipRecord, RippleEditCommand, RippleModelState, RippleScope, RippleTrackId,
    RippleTrackState, RippleTransaction, SampleSpan,
};

fn checked_end(span: SampleSpan) -> Result<u64, RippleEditError> {
    span.start_samples
        .checked_add(span.len_samples)
        .ok_or(RippleEditError::SampleOverflow)
}

fn validate_nonzero_range(span: SampleSpan) -> Result<u64, RippleEditError> {
    if span.len_samples == 0 {
        return Err(RippleEditError::InvalidRange {
            start: span.start_samples,
            len: span.len_samples,
        });
    }
    checked_end(span)
}

fn shift_start_checked(start: u64, len: u64, delta_samples: i128) -> Result<u64, RippleEditError> {
    let shifted = i128::from(start)
        .checked_add(delta_samples)
        .ok_or(RippleEditError::SampleOverflow)?;
    if shifted < 0 {
        return Err(RippleEditError::InvalidRange { start: 0, len });
    }
    let new_start = u64::try_from(shifted).map_err(|_| RippleEditError::SampleOverflow)?;
    let _ = new_start
        .checked_add(len)
        .ok_or(RippleEditError::SampleOverflow)?;
    Ok(new_start)
}

fn apply_deltas(
    tracks: &mut BTreeMap<RippleTrackId, RippleTrackState>,
    deltas: &[RippleClipDelta],
) -> Result<(), RippleEditError> {
    for delta in deltas {
        let track = tracks
            .get_mut(&delta.track_id)
            .ok_or(RippleEditError::TrackNotFound(delta.track_id))?;
        match &delta.after {
            Some(after_clip) => {
                track.clips.insert(delta.clip_id, after_clip.clone());
            }
            None => {
                track.clips.remove(&delta.clip_id);
            }
        }
    }
    Ok(())
}

impl RippleModelState {
    pub fn new(scope: RippleScope) -> Self {
        Self {
            scope,
            tracks: BTreeMap::new(),
            journal: Vec::new(),
            next_seq: 1,
        }
    }

    pub fn set_scope(&mut self, scope: RippleScope) {
        self.scope = scope;
    }

    pub fn upsert_track(&mut self, track: RippleTrackState) {
        self.tracks.insert(track.track_id, track);
    }

    pub fn resolve_affected_tracks(
        &self,
        anchor: RippleTrackId,
    ) -> Result<BTreeSet<RippleTrackId>, RippleEditError> {
        let anchor_track = self
            .tracks
            .get(&anchor)
            .ok_or(RippleEditError::TrackNotFound(anchor))?;
        let mut affected = BTreeSet::new();
        match self.scope {
            RippleScope::Off => {}
            RippleScope::SingleTrack => {
                if !anchor_track.ripple_protected {
                    affected.insert(anchor);
                }
            }
            RippleScope::LockedGroup(group_id) => {
                for (track_id, track) in &self.tracks {
                    if track.group_id == Some(group_id) && !track.ripple_protected {
                        affected.insert(*track_id);
                    }
                }
            }
            RippleScope::AllUnlockedTracks => {
                for (track_id, track) in &self.tracks {
                    if !track.ripple_protected {
                        affected.insert(*track_id);
                    }
                }
            }
        }
        Ok(affected)
    }

    pub fn apply_command(
        &mut self,
        cmd: RippleEditCommand,
    ) -> Result<RippleTransaction, RippleEditError> {
        let (deltas, affected_tracks) = match cmd {
            RippleEditCommand::InsertGap {
                anchor_track,
                at_samples,
                gap_samples,
            } => self.plan_insert_gap(anchor_track, at_samples, gap_samples)?,
            RippleEditCommand::DeleteRange {
                anchor_track,
                range,
            } => self.plan_delete_range(anchor_track, range)?,
            RippleEditCommand::SlipTrimEnd {
                track_id,
                clip_id,
                delta_samples,
            } => self.plan_slip_trim_end(track_id, clip_id, delta_samples)?,
            RippleEditCommand::MoveClip {
                track_id,
                clip_id,
                new_start_samples,
            } => self.plan_move_clip(track_id, clip_id, new_start_samples)?,
            RippleEditCommand::SplitClipAt {
                track_id,
                clip_id,
                split_at_samples,
                right_clip_id,
            } => self.plan_split_clip_at(track_id, clip_id, split_at_samples, right_clip_id)?,
        };

        apply_deltas(&mut self.tracks, &deltas)?;

        let seq = self.next_seq;
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .ok_or(RippleEditError::SampleOverflow)?;

        let tx = RippleTransaction {
            seq,
            scope: self.scope,
            deltas,
            affected_tracks,
        };

        if self.journal.len() >= MAX_UNDO_JOURNAL_ENTRIES {
            self.journal.remove(0);
        }
        self.journal.push(tx.clone());
        Ok(tx)
    }

    pub fn undo_last(&mut self) -> Result<RippleTransaction, RippleEditError> {
        let tx = self.journal.pop().ok_or(RippleEditError::EmptyJournal)?;
        for delta in tx.deltas.iter().rev() {
            let track = self
                .tracks
                .get_mut(&delta.track_id)
                .ok_or(RippleEditError::TrackNotFound(delta.track_id))?;
            match &delta.before {
                Some(before_clip) => {
                    track.clips.insert(delta.clip_id, before_clip.clone());
                }
                None => {
                    track.clips.remove(&delta.clip_id);
                }
            }
        }
        self.next_seq = tx.seq;
        Ok(tx)
    }

    pub fn validate_no_overlaps(&self) -> Result<(), RippleEditError> {
        for track in self.tracks.values() {
            let mut spans = Vec::with_capacity(track.clips.len());
            for clip in track.clips.values() {
                let end = checked_end(clip.span)?;
                spans.push((clip.span.start_samples, end));
            }
            spans.sort_unstable();
            for pair in spans.windows(2) {
                let prev_end = pair[0].1;
                let curr_start = pair[1].0;
                if prev_end > curr_start {
                    return Err(RippleEditError::InvalidRange {
                        start: curr_start,
                        len: prev_end - curr_start,
                    });
                }
            }
        }
        Ok(())
    }

    fn plan_insert_gap(
        &self,
        anchor_track: RippleTrackId,
        at_samples: u64,
        gap_samples: u64,
    ) -> Result<(Vec<RippleClipDelta>, BTreeSet<RippleTrackId>), RippleEditError> {
        let _ = validate_nonzero_range(SampleSpan {
            start_samples: at_samples,
            len_samples: gap_samples,
        })?;
        let affected = self.resolve_affected_tracks(anchor_track)?;
        let mut deltas = Vec::new();
        for track_id in &affected {
            let track = self
                .tracks
                .get(track_id)
                .ok_or(RippleEditError::TrackNotFound(*track_id))?;
            for clip in track.clips.values() {
                if clip.span.start_samples >= at_samples {
                    if clip.locked {
                        return Err(RippleEditError::ClipLocked(clip.clip_id));
                    }
                    let new_start = shift_start_checked(
                        clip.span.start_samples,
                        clip.span.len_samples,
                        i128::from(gap_samples),
                    )?;
                    let mut after_clip = clip.clone();
                    after_clip.span.start_samples = new_start;
                    deltas.push(RippleClipDelta {
                        track_id: *track_id,
                        clip_id: clip.clip_id,
                        before: Some(clip.clone()),
                        after: Some(after_clip),
                    });
                }
            }
        }
        Ok((deltas, affected))
    }

    fn plan_delete_range(
        &self,
        anchor_track: RippleTrackId,
        range: SampleSpan,
    ) -> Result<(Vec<RippleClipDelta>, BTreeSet<RippleTrackId>), RippleEditError> {
        let range_end = validate_nonzero_range(range)?;
        let affected = self.resolve_affected_tracks(anchor_track)?;
        let mut deltas = Vec::new();
        for track_id in &affected {
            let track = self
                .tracks
                .get(track_id)
                .ok_or(RippleEditError::TrackNotFound(*track_id))?;
            for clip in track.clips.values() {
                let clip_start = clip.span.start_samples;
                let clip_end = checked_end(clip.span)?;
                if clip_end <= range.start_samples {
                    continue;
                }
                if clip.locked {
                    return Err(RippleEditError::ClipLocked(clip.clip_id));
                }
                if clip_start >= range_end {
                    let mut after_clip = clip.clone();
                    after_clip.span.start_samples = clip_start - range.len_samples;
                    deltas.push(RippleClipDelta {
                        track_id: *track_id,
                        clip_id: clip.clip_id,
                        before: Some(clip.clone()),
                        after: Some(after_clip),
                    });
                } else if clip_start >= range.start_samples && clip_end <= range_end {
                    deltas.push(RippleClipDelta {
                        track_id: *track_id,
                        clip_id: clip.clip_id,
                        before: Some(clip.clone()),
                        after: None,
                    });
                } else {
                    let (new_start, new_len) =
                        if clip_start < range.start_samples && clip_end > range_end {
                            (clip_start, clip.span.len_samples - range.len_samples)
                        } else if clip_start < range.start_samples {
                            (clip_start, range.start_samples - clip_start)
                        } else {
                            (range.start_samples, clip_end - range_end)
                        };
                    let mut after_clip = clip.clone();
                    after_clip.span = SampleSpan {
                        start_samples: new_start,
                        len_samples: new_len,
                    };
                    after_clip.fade_in_samples = after_clip.fade_in_samples.min(new_len);
                    after_clip.fade_out_samples = after_clip.fade_out_samples.min(new_len);
                    deltas.push(RippleClipDelta {
                        track_id: *track_id,
                        clip_id: clip.clip_id,
                        before: Some(clip.clone()),
                        after: Some(after_clip),
                    });
                }
            }
        }
        Ok((deltas, affected))
    }

    fn plan_slip_trim_end(
        &self,
        track_id: RippleTrackId,
        clip_id: RippleClipId,
        delta_samples: i64,
    ) -> Result<(Vec<RippleClipDelta>, BTreeSet<RippleTrackId>), RippleEditError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(RippleEditError::TrackNotFound(track_id))?;
        let clip = track
            .clips
            .get(&clip_id)
            .ok_or(RippleEditError::ClipNotFound(clip_id))?;
        if clip.locked {
            return Err(RippleEditError::ClipLocked(clip_id));
        }

        let old_end = checked_end(clip.span)?;
        let new_len = if delta_samples >= 0 {
            clip.span
                .len_samples
                .checked_add(delta_samples.unsigned_abs())
                .ok_or(RippleEditError::SampleOverflow)?
        } else {
            clip.span
                .len_samples
                .checked_sub(delta_samples.unsigned_abs())
                .ok_or(RippleEditError::InvalidRange {
                    start: clip.span.start_samples,
                    len: 0,
                })?
        };
        if new_len == 0 {
            return Err(RippleEditError::InvalidRange {
                start: clip.span.start_samples,
                len: 0,
            });
        }
        let _ = clip
            .span
            .start_samples
            .checked_add(new_len)
            .ok_or(RippleEditError::SampleOverflow)?;

        let mut after_clip = clip.clone();
        after_clip.span.len_samples = new_len;
        after_clip.fade_in_samples = after_clip.fade_in_samples.min(new_len);
        after_clip.fade_out_samples = after_clip.fade_out_samples.min(new_len);

        let mut affected = self.resolve_affected_tracks(track_id)?;
        let mut deltas = vec![RippleClipDelta {
            track_id,
            clip_id,
            before: Some(clip.clone()),
            after: Some(after_clip),
        }];

        if delta_samples != 0 && !affected.is_empty() {
            self.collect_downstream_shifts(
                &affected,
                Some((track_id, clip_id)),
                old_end,
                i128::from(delta_samples),
                &mut deltas,
            )?;
        }
        affected.insert(track_id);
        Ok((deltas, affected))
    }

    fn plan_move_clip(
        &self,
        track_id: RippleTrackId,
        clip_id: RippleClipId,
        new_start_samples: u64,
    ) -> Result<(Vec<RippleClipDelta>, BTreeSet<RippleTrackId>), RippleEditError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(RippleEditError::TrackNotFound(track_id))?;
        let clip = track
            .clips
            .get(&clip_id)
            .ok_or(RippleEditError::ClipNotFound(clip_id))?;
        if clip.locked {
            return Err(RippleEditError::ClipLocked(clip_id));
        }

        let old_start = clip.span.start_samples;
        let old_end = checked_end(clip.span)?;
        let _ = new_start_samples
            .checked_add(clip.span.len_samples)
            .ok_or(RippleEditError::SampleOverflow)?;

        let mut after_clip = clip.clone();
        after_clip.span.start_samples = new_start_samples;

        let mut affected = self.resolve_affected_tracks(track_id)?;
        let mut deltas = vec![RippleClipDelta {
            track_id,
            clip_id,
            before: Some(clip.clone()),
            after: Some(after_clip),
        }];

        let shift = i128::from(new_start_samples) - i128::from(old_start);
        if shift != 0 && !affected.is_empty() {
            self.collect_downstream_shifts(
                &affected,
                Some((track_id, clip_id)),
                old_end,
                shift,
                &mut deltas,
            )?;
        }
        affected.insert(track_id);
        Ok((deltas, affected))
    }

    fn plan_split_clip_at(
        &self,
        track_id: RippleTrackId,
        clip_id: RippleClipId,
        split_at_samples: u64,
        right_clip_id: RippleClipId,
    ) -> Result<(Vec<RippleClipDelta>, BTreeSet<RippleTrackId>), RippleEditError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(RippleEditError::TrackNotFound(track_id))?;
        let clip = track
            .clips
            .get(&clip_id)
            .ok_or(RippleEditError::ClipNotFound(clip_id))?;
        if clip.locked {
            return Err(RippleEditError::ClipLocked(clip_id));
        }

        let clip_end = checked_end(clip.span)?;
        if split_at_samples <= clip.span.start_samples || split_at_samples >= clip_end {
            return Err(RippleEditError::SplitOutOfBounds(split_at_samples));
        }

        for existing_track in self.tracks.values() {
            if existing_track.clips.contains_key(&right_clip_id) {
                return Err(RippleEditError::DuplicateClipId(right_clip_id));
            }
        }
        if track.clips.len() >= MAX_RIPPLE_CLIPS_PER_TRACK {
            return Err(RippleEditError::TrackClipLimitExceeded(
                track.clips.len() + 1,
            ));
        }

        let left_len = split_at_samples - clip.span.start_samples;
        let right_len = clip_end - split_at_samples;

        let left_clip = RippleClipRecord {
            clip_id: clip.clip_id,
            track_id,
            span: SampleSpan {
                start_samples: clip.span.start_samples,
                len_samples: left_len,
            },
            fade_in_samples: clip.fade_in_samples.min(left_len),
            fade_out_samples: 0,
            locked: false,
            label: clip.label.clone(),
        };

        let right_clip = RippleClipRecord {
            clip_id: right_clip_id,
            track_id,
            span: SampleSpan {
                start_samples: split_at_samples,
                len_samples: right_len,
            },
            fade_in_samples: 0,
            fade_out_samples: clip.fade_out_samples.min(right_len),
            locked: false,
            label: clip.label.clone(),
        };

        let mut affected = BTreeSet::new();
        affected.insert(track_id);

        let deltas = vec![
            RippleClipDelta {
                track_id,
                clip_id,
                before: Some(clip.clone()),
                after: Some(left_clip),
            },
            RippleClipDelta {
                track_id,
                clip_id: right_clip_id,
                before: None,
                after: Some(right_clip),
            },
        ];

        Ok((deltas, affected))
    }

    fn collect_downstream_shifts(
        &self,
        affected: &BTreeSet<RippleTrackId>,
        skip: Option<(RippleTrackId, RippleClipId)>,
        threshold_samples: u64,
        delta_samples: i128,
        deltas: &mut Vec<RippleClipDelta>,
    ) -> Result<(), RippleEditError> {
        for tid in affected {
            let track = self
                .tracks
                .get(tid)
                .ok_or(RippleEditError::TrackNotFound(*tid))?;
            for clip in track.clips.values() {
                if skip == Some((*tid, clip.clip_id)) {
                    continue;
                }
                if clip.span.start_samples >= threshold_samples {
                    if clip.locked {
                        return Err(RippleEditError::ClipLocked(clip.clip_id));
                    }
                    let new_start = shift_start_checked(
                        clip.span.start_samples,
                        clip.span.len_samples,
                        delta_samples,
                    )?;
                    let mut after_clip = clip.clone();
                    after_clip.span.start_samples = new_start;
                    deltas.push(RippleClipDelta {
                        track_id: *tid,
                        clip_id: clip.clip_id,
                        before: Some(clip.clone()),
                        after: Some(after_clip),
                    });
                }
            }
        }
        Ok(())
    }
}
