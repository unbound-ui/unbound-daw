use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    Logarithmic,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipFade {
    pub length_samples: u64,
    pub curve: FadeCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipProcessingParams {
    pub gain_millidb: i32,
    pub pitch_shift_cents: i32,
    pub playback_rate_ppm: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineClip {
    pub clip_id: u64,
    pub source_media_id: u64,
    pub timeline_start_samples: u64,
    pub length_samples: u64,
    pub source_offset_samples: u64,
    pub params: ClipProcessingParams,
    pub fade_in: Option<ClipFade>,
    pub fade_out: Option<ClipFade>,
}

impl TimelineClip {
    pub fn timeline_end_samples(&self) -> Result<u64, HealSeparationError> {
        self.timeline_start_samples
            .checked_add(self.length_samples)
            .ok_or(HealSeparationError::TimelineOverflow {
                clip_id: self.clip_id,
            })
    }

    pub fn source_end_samples(&self) -> Result<u64, HealSeparationError> {
        self.source_offset_samples
            .checked_add(self.length_samples)
            .ok_or(HealSeparationError::SourceOffsetOverflow {
                clip_id: self.clip_id,
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemovedFadeSide {
    FadeIn,
    FadeOut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedInternalFade {
    pub clip_id: u64,
    pub side: RemovedFadeSide,
    pub fade: ClipFade,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealSeparationUndoSnapshot {
    pub healed_clip_id: u64,
    pub original_clips: Vec<TimelineClip>,
    pub removed_internal_fades: Vec<RemovedInternalFade>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealSeparationOutcome {
    pub healed_clip: TimelineClip,
    pub removed_internal_fades: Vec<RemovedInternalFade>,
    pub undo_snapshot: HealSeparationUndoSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HealSeparationError {
    InsufficientClips {
        count: usize,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    ZeroLengthClip {
        clip_id: u64,
    },
    InvalidPlaybackRate {
        clip_id: u64,
        playback_rate_ppm: u32,
    },
    TimelineOverflow {
        clip_id: u64,
    },
    SourceOffsetOverflow {
        clip_id: u64,
    },
    DifferentSourceMedia {
        anchor_clip_id: u64,
        anchor_source_id: u64,
        actual_clip_id: u64,
        actual_source_id: u64,
    },
    MismatchedGain {
        anchor_clip_id: u64,
        anchor_millidb: i32,
        actual_clip_id: u64,
        actual_millidb: i32,
    },
    MismatchedPitchShift {
        anchor_clip_id: u64,
        anchor_cents: i32,
        actual_clip_id: u64,
        actual_cents: i32,
    },
    MismatchedPlaybackRate {
        anchor_clip_id: u64,
        anchor_ppm: u32,
        actual_clip_id: u64,
        actual_ppm: u32,
    },
    IdenticalStartPosition {
        prev_clip_id: u64,
        next_clip_id: u64,
        timeline_start_samples: u64,
    },
    NonContiguousTiming {
        prev_clip_id: u64,
        next_clip_id: u64,
        timeline_delta: i128,
        source_delta: i128,
    },
    BlockingForeignClip {
        blocking_clip_id: u64,
        blocking_source_id: u64,
        range_start: u64,
        range_end: u64,
    },
    OuterFadeExceedsHealedLength {
        fade_length: u64,
        healed_length: u64,
    },
    HealedClipIdCollision {
        clip_id: u64,
    },
    UndoStateMismatch {
        healed_clip_id: u64,
    },
    EmptyUndoSnapshot,
}

impl fmt::Display for HealSeparationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientClips { count } => {
                write!(f, "至少需要两个片段才能执行无损愈合，当前数量：{count}")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "检测到重复的片段标识：{clip_id}")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "时间轴上不存在指定片段：{clip_id}")
            }
            Self::ZeroLengthClip { clip_id } => {
                write!(f, "片段长度必须大于零：{clip_id}")
            }
            Self::InvalidPlaybackRate {
                clip_id,
                playback_rate_ppm,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 的变速比非法，必须大于零，当前值：{playback_rate_ppm}"
                )
            }
            Self::TimelineOverflow { clip_id } => {
                write!(f, "片段 {clip_id} 的时间轴结束采样位置发生溢出")
            }
            Self::SourceOffsetOverflow { clip_id } => {
                write!(f, "片段 {clip_id} 的源媒体结束采样偏移发生溢出")
            }
            Self::DifferentSourceMedia {
                anchor_clip_id,
                anchor_source_id,
                actual_clip_id,
                actual_source_id,
            } => {
                write!(
                    f,
                    "底层源媒体不一致：片段 {anchor_clip_id} 使用 {anchor_source_id}，片段 {actual_clip_id} 使用 {actual_source_id}"
                )
            }
            Self::MismatchedGain {
                anchor_clip_id,
                anchor_millidb,
                actual_clip_id,
                actual_millidb,
            } => {
                write!(
                    f,
                    "增益参数不一致：片段 {anchor_clip_id} 为 {anchor_millidb} 毫分贝，片段 {actual_clip_id} 为 {actual_millidb} 毫分贝"
                )
            }
            Self::MismatchedPitchShift {
                anchor_clip_id,
                anchor_cents,
                actual_clip_id,
                actual_cents,
            } => {
                write!(
                    f,
                    "移调参数不一致：片段 {anchor_clip_id} 为 {anchor_cents} 音分，片段 {actual_clip_id} 为 {actual_cents} 音分"
                )
            }
            Self::MismatchedPlaybackRate {
                anchor_clip_id,
                anchor_ppm,
                actual_clip_id,
                actual_ppm,
            } => {
                write!(
                    f,
                    "变速比不一致：片段 {anchor_clip_id} 为 {anchor_ppm} 百万分之一，片段 {actual_clip_id} 为 {actual_ppm} 百万分之一"
                )
            }
            Self::IdenticalStartPosition {
                prev_clip_id,
                next_clip_id,
                timeline_start_samples,
            } => {
                write!(
                    f,
                    "片段 {prev_clip_id} 与片段 {next_clip_id} 的时间轴起点相同：{timeline_start_samples}"
                )
            }
            Self::NonContiguousTiming {
                prev_clip_id,
                next_clip_id,
                timeline_delta,
                source_delta,
            } => {
                write!(
                    f,
                    "片段 {prev_clip_id} 与片段 {next_clip_id} 不满足连续性：时间轴差值 {timeline_delta} 不等于源媒体偏移差值 {source_delta}"
                )
            }
            Self::BlockingForeignClip {
                blocking_clip_id,
                blocking_source_id,
                range_start,
                range_end,
            } => {
                write!(
                    f,
                    "愈合区间 [{range_start}, {range_end}) 内存在遮挡片段 {blocking_clip_id}（源媒体 {blocking_source_id}）"
                )
            }
            Self::OuterFadeExceedsHealedLength {
                fade_length,
                healed_length,
            } => {
                write!(
                    f,
                    "保留的外侧淡变长度 {fade_length} 超过愈合后片段总长度 {healed_length}"
                )
            }
            Self::HealedClipIdCollision { clip_id } => {
                write!(f, "愈合后新片段标识与现有未参与愈合的片段冲突：{clip_id}")
            }
            Self::UndoStateMismatch { healed_clip_id } => {
                write!(f, "撤销失败：时间轴上未找到对应的愈合片段 {healed_clip_id}")
            }
            Self::EmptyUndoSnapshot => write!(f, "撤销快照不包含任何原始片段"),
        }
    }
}

impl Error for HealSeparationError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackClipTimeline {
    clips: BTreeMap<u64, TimelineClip>,
}

impl TrackClipTimeline {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
        }
    }

    pub fn insert_clip(&mut self, clip: TimelineClip) -> Result<(), HealSeparationError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(HealSeparationError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        if clip.length_samples == 0 {
            return Err(HealSeparationError::ZeroLengthClip {
                clip_id: clip.clip_id,
            });
        }
        if clip.params.playback_rate_ppm == 0 {
            return Err(HealSeparationError::InvalidPlaybackRate {
                clip_id: clip.clip_id,
                playback_rate_ppm: clip.params.playback_rate_ppm,
            });
        }
        let _ = clip.timeline_end_samples()?;
        let _ = clip.source_end_samples()?;
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: u64) -> Option<&TimelineClip> {
        self.clips.get(&clip_id)
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn clips_in_order(&self) -> Vec<TimelineClip> {
        let mut items: Vec<TimelineClip> = self.clips.values().cloned().collect();
        items.sort_by_key(|clip| (clip.timeline_start_samples, clip.clip_id));
        items
    }

    pub fn validate_heal_separation(
        &self,
        clip_ids: &[u64],
    ) -> Result<Vec<TimelineClip>, HealSeparationError> {
        if clip_ids.len() < 2 {
            return Err(HealSeparationError::InsufficientClips {
                count: clip_ids.len(),
            });
        }

        let mut selected_ids = BTreeSet::new();
        let mut ordered = Vec::with_capacity(clip_ids.len());
        for &clip_id in clip_ids {
            if !selected_ids.insert(clip_id) {
                return Err(HealSeparationError::DuplicateClipId { clip_id });
            }
            let clip = self
                .clips
                .get(&clip_id)
                .ok_or(HealSeparationError::ClipNotFound { clip_id })?;
            if clip.length_samples == 0 {
                return Err(HealSeparationError::ZeroLengthClip { clip_id });
            }
            if clip.params.playback_rate_ppm == 0 {
                return Err(HealSeparationError::InvalidPlaybackRate {
                    clip_id,
                    playback_rate_ppm: clip.params.playback_rate_ppm,
                });
            }
            let _ = clip.timeline_end_samples()?;
            let _ = clip.source_end_samples()?;
            ordered.push(clip.clone());
        }

        ordered.sort_by_key(|clip| (clip.timeline_start_samples, clip.clip_id));

        let anchor = &ordered[0];
        let mut max_end = anchor.timeline_end_samples()?;

        for window in ordered.windows(2) {
            let prev = &window[0];
            let next = &window[1];

            if next.source_media_id != anchor.source_media_id {
                return Err(HealSeparationError::DifferentSourceMedia {
                    anchor_clip_id: anchor.clip_id,
                    anchor_source_id: anchor.source_media_id,
                    actual_clip_id: next.clip_id,
                    actual_source_id: next.source_media_id,
                });
            }
            if next.params.gain_millidb != anchor.params.gain_millidb {
                return Err(HealSeparationError::MismatchedGain {
                    anchor_clip_id: anchor.clip_id,
                    anchor_millidb: anchor.params.gain_millidb,
                    actual_clip_id: next.clip_id,
                    actual_millidb: next.params.gain_millidb,
                });
            }
            if next.params.pitch_shift_cents != anchor.params.pitch_shift_cents {
                return Err(HealSeparationError::MismatchedPitchShift {
                    anchor_clip_id: anchor.clip_id,
                    anchor_cents: anchor.params.pitch_shift_cents,
                    actual_clip_id: next.clip_id,
                    actual_cents: next.params.pitch_shift_cents,
                });
            }
            if next.params.playback_rate_ppm != anchor.params.playback_rate_ppm {
                return Err(HealSeparationError::MismatchedPlaybackRate {
                    anchor_clip_id: anchor.clip_id,
                    anchor_ppm: anchor.params.playback_rate_ppm,
                    actual_clip_id: next.clip_id,
                    actual_ppm: next.params.playback_rate_ppm,
                });
            }
            if next.timeline_start_samples == prev.timeline_start_samples {
                return Err(HealSeparationError::IdenticalStartPosition {
                    prev_clip_id: prev.clip_id,
                    next_clip_id: next.clip_id,
                    timeline_start_samples: next.timeline_start_samples,
                });
            }

            let timeline_delta =
                i128::from(next.timeline_start_samples) - i128::from(prev.timeline_start_samples);
            let source_delta =
                i128::from(next.source_offset_samples) - i128::from(prev.source_offset_samples);
            if timeline_delta != source_delta {
                return Err(HealSeparationError::NonContiguousTiming {
                    prev_clip_id: prev.clip_id,
                    next_clip_id: next.clip_id,
                    timeline_delta,
                    source_delta,
                });
            }

            let next_end = next.timeline_end_samples()?;
            if next_end > max_end {
                max_end = next_end;
            }
        }

        let range_start = anchor.timeline_start_samples;
        let range_end = max_end;

        for clip in self.clips.values() {
            if selected_ids.contains(&clip.clip_id) {
                continue;
            }
            let clip_start = clip.timeline_start_samples;
            let clip_end = clip.timeline_end_samples()?;
            if clip_start < range_end && clip_end > range_start {
                return Err(HealSeparationError::BlockingForeignClip {
                    blocking_clip_id: clip.clip_id,
                    blocking_source_id: clip.source_media_id,
                    range_start,
                    range_end,
                });
            }
        }

        Ok(ordered)
    }

    pub fn heal_separation(
        &mut self,
        clip_ids: &[u64],
        healed_clip_id: u64,
    ) -> Result<HealSeparationOutcome, HealSeparationError> {
        let ordered = self.validate_heal_separation(clip_ids)?;

        let selected_ids: BTreeSet<u64> = ordered.iter().map(|clip| clip.clip_id).collect();
        if self.clips.contains_key(&healed_clip_id) && !selected_ids.contains(&healed_clip_id) {
            return Err(HealSeparationError::HealedClipIdCollision {
                clip_id: healed_clip_id,
            });
        }

        let first = &ordered[0];
        let mut furthest_end = first.timeline_end_samples()?;
        let mut outer_fade_out = first.fade_out;

        for clip in ordered.iter().skip(1) {
            let clip_end = clip.timeline_end_samples()?;
            if clip_end >= furthest_end {
                furthest_end = clip_end;
                outer_fade_out = clip.fade_out;
            }
        }

        let healed_length = furthest_end
            .checked_sub(first.timeline_start_samples)
            .ok_or(HealSeparationError::TimelineOverflow {
                clip_id: healed_clip_id,
            })?;

        let outer_fade_in = first.fade_in;
        if let Some(fade_in) = outer_fade_in
            && fade_in.length_samples > healed_length
        {
            return Err(HealSeparationError::OuterFadeExceedsHealedLength {
                fade_length: fade_in.length_samples,
                healed_length,
            });
        }
        if let Some(fade_out) = outer_fade_out
            && fade_out.length_samples > healed_length
        {
            return Err(HealSeparationError::OuterFadeExceedsHealedLength {
                fade_length: fade_out.length_samples,
                healed_length,
            });
        }

        let mut removed_internal_fades = Vec::new();
        let last_index = ordered.len() - 1;
        for (idx, clip) in ordered.iter().enumerate() {
            if idx > 0
                && let Some(fade_in) = clip.fade_in
            {
                removed_internal_fades.push(RemovedInternalFade {
                    clip_id: clip.clip_id,
                    side: RemovedFadeSide::FadeIn,
                    fade: fade_in,
                });
            }
            if idx < last_index
                && let Some(fade_out) = clip.fade_out
            {
                removed_internal_fades.push(RemovedInternalFade {
                    clip_id: clip.clip_id,
                    side: RemovedFadeSide::FadeOut,
                    fade: fade_out,
                });
            }
        }

        let healed_clip = TimelineClip {
            clip_id: healed_clip_id,
            source_media_id: first.source_media_id,
            timeline_start_samples: first.timeline_start_samples,
            length_samples: healed_length,
            source_offset_samples: first.source_offset_samples,
            params: first.params,
            fade_in: outer_fade_in,
            fade_out: outer_fade_out,
        };

        let undo_snapshot = HealSeparationUndoSnapshot {
            healed_clip_id,
            original_clips: ordered.clone(),
            removed_internal_fades: removed_internal_fades.clone(),
        };

        for clip in &ordered {
            self.clips.remove(&clip.clip_id);
        }
        self.clips.insert(healed_clip_id, healed_clip.clone());

        Ok(HealSeparationOutcome {
            healed_clip,
            removed_internal_fades,
            undo_snapshot,
        })
    }

    pub fn undo_heal_separation(
        &mut self,
        snapshot: &HealSeparationUndoSnapshot,
    ) -> Result<Vec<TimelineClip>, HealSeparationError> {
        if snapshot.original_clips.is_empty() {
            return Err(HealSeparationError::EmptyUndoSnapshot);
        }
        if !self.clips.contains_key(&snapshot.healed_clip_id) {
            return Err(HealSeparationError::UndoStateMismatch {
                healed_clip_id: snapshot.healed_clip_id,
            });
        }

        self.clips.remove(&snapshot.healed_clip_id);
        for clip in &snapshot.original_clips {
            self.clips.insert(clip.clip_id, clip.clone());
        }
        Ok(snapshot.original_clips.clone())
    }

    pub fn redo_heal_separation(
        &mut self,
        snapshot: &HealSeparationUndoSnapshot,
    ) -> Result<HealSeparationOutcome, HealSeparationError> {
        let clip_ids: Vec<u64> = snapshot
            .original_clips
            .iter()
            .map(|clip| clip.clip_id)
            .collect();
        self.heal_separation(&clip_ids, snapshot.healed_clip_id)
    }
}

#[cfg(test)]
mod tests;
