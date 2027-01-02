use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurveKind {
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
}

impl FadeCurveKind {
    pub fn mirror(self) -> Self {
        match self {
            Self::Linear => Self::Linear,
            Self::EqualPower => Self::EqualPower,
            Self::Logarithmic => Self::Exponential,
            Self::Exponential => Self::Logarithmic,
            Self::SCurve => Self::SCurve,
        }
    }

    pub fn gain_at(self, progress: f64, curvature: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        let k = curvature.clamp(-1.0, 1.0);
        let base = match self {
            Self::Linear => t,
            Self::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
            Self::Logarithmic => (1.0 + 9.0 * t).log10(),
            Self::Exponential => ((10.0_f64).powf(t) - 1.0) / 9.0,
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        };
        if k == 0.0 {
            return base.clamp(0.0, 1.0);
        }
        let exp = (2.0_f64).powf(-k);
        base.clamp(0.0, 1.0).powf(exp).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeEnvelope {
    pub length_samples: u64,
    pub curve: FadeCurveKind,
    pub curvature: f64,
}

impl FadeEnvelope {
    pub fn new(
        length_samples: u64,
        curve: FadeCurveKind,
        curvature: f64,
    ) -> Result<Self, ReverseSlipError> {
        if !curvature.is_finite() || !(-1.0..=1.0).contains(&curvature) {
            return Err(ReverseSlipError::InvalidFadeCurvature);
        }
        let normalized = if curvature == 0.0 { 0.0 } else { curvature };
        Ok(Self {
            length_samples,
            curve,
            curvature: normalized,
        })
    }

    pub fn zero() -> Self {
        Self {
            length_samples: 0,
            curve: FadeCurveKind::Linear,
            curvature: 0.0,
        }
    }

    pub fn mirror(self) -> Self {
        let flipped = if self.curvature == 0.0 {
            0.0
        } else {
            -self.curvature
        };
        Self {
            length_samples: self.length_samples,
            curve: self.curve.mirror(),
            curvature: flipped,
        }
    }

    pub fn evaluate(self, offset_from_edge: u64) -> f64 {
        if self.length_samples == 0 || offset_from_edge >= self.length_samples {
            return 1.0;
        }
        let progress = (offset_from_edge as f64) / (self.length_samples as f64);
        self.curve.gain_at(progress, self.curvature)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSourceBounds {
    pub source_id: u64,
    pub total_frames: u64,
    pub sample_rate_hz: u32,
}

impl AudioSourceBounds {
    pub fn new(
        source_id: u64,
        total_frames: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, ReverseSlipError> {
        if total_frames == 0 {
            return Err(ReverseSlipError::InvalidSourceBounds(
                "音频源总帧数必须大于零",
            ));
        }
        if sample_rate_hz == 0 {
            return Err(ReverseSlipError::InvalidSourceBounds("采样率必须大于零"));
        }
        Ok(Self {
            source_id,
            total_frames,
            sample_rate_hz,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioClipState {
    pub clip_id: u64,
    pub source: AudioSourceBounds,
    pub timeline_start_frame: u64,
    pub clip_length_frames: u64,
    pub source_offset_frames: u64,
    pub reversed: bool,
    pub fade_in: FadeEnvelope,
    pub fade_out: FadeEnvelope,
    pub anchor_offset_frames: u64,
    pub gain_db: f64,
}

impl AudioClipState {
    pub fn validate(&self) -> Result<(), ReverseSlipError> {
        if self.source.total_frames == 0 {
            return Err(ReverseSlipError::InvalidSourceBounds(
                "音频源总帧数必须大于零",
            ));
        }
        if self.source.sample_rate_hz == 0 {
            return Err(ReverseSlipError::InvalidSourceBounds("采样率必须大于零"));
        }
        if self.clip_length_frames == 0 {
            return Err(ReverseSlipError::InvalidClipLength);
        }
        let end = self
            .source_offset_frames
            .checked_add(self.clip_length_frames)
            .ok_or(ReverseSlipError::SourceRangeOverflow)?;
        if end > self.source.total_frames {
            return Err(ReverseSlipError::SourceRangeOutOfBounds {
                end,
                total: self.source.total_frames,
            });
        }
        if !self.fade_in.curvature.is_finite()
            || !(-1.0..=1.0).contains(&self.fade_in.curvature)
            || !self.fade_out.curvature.is_finite()
            || !(-1.0..=1.0).contains(&self.fade_out.curvature)
        {
            return Err(ReverseSlipError::InvalidFadeCurvature);
        }
        let fade_sum = self
            .fade_in
            .length_samples
            .checked_add(self.fade_out.length_samples)
            .ok_or(ReverseSlipError::SourceRangeOverflow)?;
        if fade_sum > self.clip_length_frames {
            return Err(ReverseSlipError::FadeExceedsClip {
                fade_sum,
                clip_length: self.clip_length_frames,
            });
        }
        if self.anchor_offset_frames > self.clip_length_frames {
            return Err(ReverseSlipError::AnchorOutOfBounds {
                anchor: self.anchor_offset_frames,
                clip_length: self.clip_length_frames,
            });
        }
        if !self.gain_db.is_finite() {
            return Err(ReverseSlipError::InvalidGainDb);
        }
        Ok(())
    }

    pub fn max_source_offset(&self) -> u64 {
        self.source
            .total_frames
            .saturating_sub(self.clip_length_frames)
    }

    pub fn map_local_frame(&self, local_frame: u64) -> Result<u64, ReverseSlipError> {
        self.validate()?;
        if local_frame >= self.clip_length_frames {
            return Err(ReverseSlipError::SourceRangeOutOfBounds {
                end: local_frame.saturating_add(1),
                total: self.clip_length_frames,
            });
        }
        if self.reversed {
            let mirrored = self.clip_length_frames - 1 - local_frame;
            self.source_offset_frames
                .checked_add(mirrored)
                .ok_or(ReverseSlipError::SourceRangeOverflow)
        } else {
            self.source_offset_frames
                .checked_add(local_frame)
                .ok_or(ReverseSlipError::SourceRangeOverflow)
        }
    }

    pub fn evaluate_fade_gain(&self, local_frame: u64) -> Result<f64, ReverseSlipError> {
        self.validate()?;
        if local_frame >= self.clip_length_frames {
            return Err(ReverseSlipError::SourceRangeOutOfBounds {
                end: local_frame.saturating_add(1),
                total: self.clip_length_frames,
            });
        }
        let in_gain = self.fade_in.evaluate(local_frame);
        let dist_from_end = self.clip_length_frames - 1 - local_frame;
        let out_gain = self.fade_out.evaluate(dist_from_end);
        Ok((in_gain * out_gain).clamp(0.0, 1.0))
    }

    pub fn reversed_copy(&self, mirror_fades: bool, mirror_anchor: bool) -> Self {
        let (fade_in, fade_out) = if mirror_fades {
            (self.fade_out.mirror(), self.fade_in.mirror())
        } else {
            (self.fade_in, self.fade_out)
        };
        let anchor_offset_frames = if mirror_anchor {
            self.clip_length_frames
                .saturating_sub(self.anchor_offset_frames)
        } else {
            self.anchor_offset_frames
        };
        Self {
            clip_id: self.clip_id,
            source: self.source,
            timeline_start_frame: self.timeline_start_frame,
            clip_length_frames: self.clip_length_frames,
            source_offset_frames: self.source_offset_frames,
            reversed: !self.reversed,
            fade_in,
            fade_out,
            anchor_offset_frames,
            gain_db: self.gain_db,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReverseSlipError {
    InvalidSourceBounds(&'static str),
    InvalidClipLength,
    SourceRangeOverflow,
    SourceRangeOutOfBounds {
        end: u64,
        total: u64,
    },
    FadeExceedsClip {
        fade_sum: u64,
        clip_length: u64,
    },
    InvalidFadeCurvature,
    AnchorOutOfBounds {
        anchor: u64,
        clip_length: u64,
    },
    InvalidGainDb,
    ClipNotFound {
        clip_id: u64,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    EmptyBatch,
    SlipOutOfBounds {
        requested_offset: i128,
        min_offset: u64,
        max_offset: u64,
    },
    SlipDeltaOverflow,
}

impl fmt::Display for ReverseSlipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceBounds(reason) => write!(f, "音频源边界无效：{}", reason),
            Self::InvalidClipLength => write!(f, "片段长度必须大于零"),
            Self::SourceRangeOverflow => write!(f, "源采样范围计算发生整数溢出"),
            Self::SourceRangeOutOfBounds { end, total } => {
                write!(f, "采样范围越界：结束位置 {} 超过总数 {}", end, total)
            }
            Self::FadeExceedsClip {
                fade_sum,
                clip_length,
            } => write!(
                f,
                "淡入淡出总长度 {} 超过片段长度 {}",
                fade_sum, clip_length
            ),
            Self::InvalidFadeCurvature => write!(f, "淡变曲率必须位于 [-1.0, 1.0] 区间内"),
            Self::AnchorOutOfBounds {
                anchor,
                clip_length,
            } => write!(f, "锚点偏移 {} 超过片段长度 {}", anchor, clip_length),
            Self::InvalidGainDb => write!(f, "片段增益值必须为有限数值"),
            Self::ClipNotFound { clip_id } => write!(f, "未找到编号为 {} 的音频片段", clip_id),
            Self::DuplicateClipId { clip_id } => write!(f, "音频片段编号 {} 重复", clip_id),
            Self::EmptyBatch => write!(f, "批处理操作列表不能为空"),
            Self::SlipOutOfBounds {
                requested_offset,
                min_offset,
                max_offset,
            } => write!(
                f,
                "滑移偏移 {} 超出允许范围 [{}..={}]",
                requested_offset, min_offset, max_offset
            ),
            Self::SlipDeltaOverflow => write!(f, "滑移偏移差值超出有符号 64 位整数范围"),
        }
    }
}

impl std::error::Error for ReverseSlipError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlipClampPolicy {
    StrictError,
    ClampToSourceBounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReverseSlipOperation {
    ToggleReverse {
        clip_id: u64,
        mirror_fades: bool,
        mirror_anchor: bool,
    },
    SlipByFrames {
        clip_id: u64,
        delta_frames: i64,
        policy: SlipClampPolicy,
    },
    ReverseAndSlip {
        clip_id: u64,
        delta_frames: i64,
        mirror_fades: bool,
        mirror_anchor: bool,
        policy: SlipClampPolicy,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipEditRecord {
    pub clip_id: u64,
    pub before: AudioClipState,
    pub after: AudioClipState,
    pub applied_delta_frames: i64,
    pub clamped: bool,
    pub fades_mirrored: bool,
    pub anchor_mirrored: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditSummary {
    pub total_clips: usize,
    pub reversed_clips: usize,
    pub total_timeline_frames: u64,
    pub max_fade_ratio_bps: u32,
    pub clip_ids: BTreeSet<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct ReverseSlipSession {
    clips: BTreeMap<u64, AudioClipState>,
    history: Vec<ClipEditRecord>,
    undone: Vec<ClipEditRecord>,
    revision: u64,
}

impl ReverseSlipSession {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            history: Vec::new(),
            undone: Vec::new(),
            revision: 0,
        }
    }

    pub fn insert_clip(&mut self, clip: AudioClipState) -> Result<(), ReverseSlipError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(ReverseSlipError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        self.clips.insert(clip.clip_id, clip);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn clip(&self, clip_id: u64) -> Option<&AudioClipState> {
        self.clips.get(&clip_id)
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn undone_len(&self) -> usize {
        self.undone.len()
    }

    fn compute_transition(
        before: &AudioClipState,
        op: ReverseSlipOperation,
    ) -> Result<ClipEditRecord, ReverseSlipError> {
        before.validate()?;
        match op {
            ReverseSlipOperation::ToggleReverse {
                clip_id,
                mirror_fades,
                mirror_anchor,
            } => {
                let after = before.reversed_copy(mirror_fades, mirror_anchor);
                after.validate()?;
                Ok(ClipEditRecord {
                    clip_id,
                    before: *before,
                    after,
                    applied_delta_frames: 0,
                    clamped: false,
                    fades_mirrored: mirror_fades,
                    anchor_mirrored: mirror_anchor,
                })
            }
            ReverseSlipOperation::SlipByFrames {
                clip_id,
                delta_frames,
                policy,
            } => {
                let (new_offset, clamped, applied_delta) =
                    compute_slip_offset(before, delta_frames, policy)?;
                let mut after = *before;
                after.source_offset_frames = new_offset;
                after.validate()?;
                Ok(ClipEditRecord {
                    clip_id,
                    before: *before,
                    after,
                    applied_delta_frames: applied_delta,
                    clamped,
                    fades_mirrored: false,
                    anchor_mirrored: false,
                })
            }
            ReverseSlipOperation::ReverseAndSlip {
                clip_id,
                delta_frames,
                mirror_fades,
                mirror_anchor,
                policy,
            } => {
                let reversed = before.reversed_copy(mirror_fades, mirror_anchor);
                let (new_offset, clamped, applied_delta) =
                    compute_slip_offset(&reversed, delta_frames, policy)?;
                let mut after = reversed;
                after.source_offset_frames = new_offset;
                after.validate()?;
                Ok(ClipEditRecord {
                    clip_id,
                    before: *before,
                    after,
                    applied_delta_frames: applied_delta,
                    clamped,
                    fades_mirrored: mirror_fades,
                    anchor_mirrored: mirror_anchor,
                })
            }
        }
    }

    pub fn apply(&mut self, op: ReverseSlipOperation) -> Result<ClipEditRecord, ReverseSlipError> {
        let clip_id = operation_clip_id(op);
        let before = self
            .clips
            .get(&clip_id)
            .copied()
            .ok_or(ReverseSlipError::ClipNotFound { clip_id })?;
        let record = Self::compute_transition(&before, op)?;
        self.clips.insert(clip_id, record.after);
        self.history.push(record);
        self.undone.clear();
        self.revision = self.revision.saturating_add(1);
        Ok(record)
    }

    pub fn apply_batch(
        &mut self,
        ops: &[ReverseSlipOperation],
    ) -> Result<Vec<ClipEditRecord>, ReverseSlipError> {
        if ops.is_empty() {
            return Err(ReverseSlipError::EmptyBatch);
        }
        let mut staged = self.clips.clone();
        let mut records = Vec::with_capacity(ops.len());
        for &op in ops {
            let clip_id = operation_clip_id(op);
            let before = staged
                .get(&clip_id)
                .copied()
                .ok_or(ReverseSlipError::ClipNotFound { clip_id })?;
            let record = Self::compute_transition(&before, op)?;
            staged.insert(clip_id, record.after);
            records.push(record);
        }
        self.clips = staged;
        self.history.extend(records.iter().copied());
        self.undone.clear();
        self.revision = self.revision.saturating_add(1);
        Ok(records)
    }

    pub fn undo_last(&mut self) -> Option<ClipEditRecord> {
        let record = self.history.pop()?;
        self.clips.insert(record.clip_id, record.before);
        self.undone.push(record);
        self.revision = self.revision.saturating_add(1);
        Some(record)
    }

    pub fn redo_last(&mut self) -> Option<ClipEditRecord> {
        let record = self.undone.pop()?;
        self.clips.insert(record.clip_id, record.after);
        self.history.push(record);
        self.revision = self.revision.saturating_add(1);
        Some(record)
    }

    pub fn sample_mapping(&self, clip_id: u64, local_frame: u64) -> Result<u64, ReverseSlipError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(ReverseSlipError::ClipNotFound { clip_id })?;
        clip.map_local_frame(local_frame)
    }

    pub fn effective_fade_gain(
        &self,
        clip_id: u64,
        local_frame: u64,
    ) -> Result<f64, ReverseSlipError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(ReverseSlipError::ClipNotFound { clip_id })?;
        clip.evaluate_fade_gain(local_frame)
    }

    pub fn audit_invariants(&self) -> Result<AuditSummary, ReverseSlipError> {
        let mut reversed_clips = 0usize;
        let mut total_timeline_frames = 0u64;
        let mut max_fade_ratio_bps = 0u32;
        let mut clip_ids = BTreeSet::new();
        for (&id, clip) in &self.clips {
            clip.validate()?;
            clip_ids.insert(id);
            if clip.reversed {
                reversed_clips += 1;
            }
            total_timeline_frames = total_timeline_frames.saturating_add(clip.clip_length_frames);
            let fade_sum = clip.fade_in.length_samples + clip.fade_out.length_samples;
            let bps =
                ((u128::from(fade_sum) * 10_000) / u128::from(clip.clip_length_frames)) as u32;
            if bps > max_fade_ratio_bps {
                max_fade_ratio_bps = bps;
            }
        }
        Ok(AuditSummary {
            total_clips: self.clips.len(),
            reversed_clips,
            total_timeline_frames,
            max_fade_ratio_bps,
            clip_ids,
        })
    }

    pub fn snapshot_digest(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        hash = fnv1a_update(hash, &self.revision.to_le_bytes());
        hash = fnv1a_update(hash, &(self.clips.len() as u64).to_le_bytes());
        for (&id, clip) in &self.clips {
            hash = fnv1a_update(hash, &id.to_le_bytes());
            hash = fnv1a_update(hash, &clip.source.source_id.to_le_bytes());
            hash = fnv1a_update(hash, &clip.source.total_frames.to_le_bytes());
            hash = fnv1a_update(hash, &clip.timeline_start_frame.to_le_bytes());
            hash = fnv1a_update(hash, &clip.clip_length_frames.to_le_bytes());
            hash = fnv1a_update(hash, &clip.source_offset_frames.to_le_bytes());
            hash = fnv1a_update(hash, &[u8::from(clip.reversed)]);
            hash = fnv1a_update(hash, &clip.fade_in.length_samples.to_le_bytes());
            hash = fnv1a_update(hash, &clip.fade_out.length_samples.to_le_bytes());
            hash = fnv1a_update(hash, &clip.anchor_offset_frames.to_le_bytes());
            hash = fnv1a_update(hash, &clip.gain_db.to_bits().to_le_bytes());
        }
        hash
    }
}

fn operation_clip_id(op: ReverseSlipOperation) -> u64 {
    match op {
        ReverseSlipOperation::ToggleReverse { clip_id, .. }
        | ReverseSlipOperation::SlipByFrames { clip_id, .. }
        | ReverseSlipOperation::ReverseAndSlip { clip_id, .. } => clip_id,
    }
}

fn compute_slip_offset(
    clip: &AudioClipState,
    delta_frames: i64,
    policy: SlipClampPolicy,
) -> Result<(u64, bool, i64), ReverseSlipError> {
    let signed_source_delta = if clip.reversed {
        -i128::from(delta_frames)
    } else {
        i128::from(delta_frames)
    };
    let requested = i128::from(clip.source_offset_frames) + signed_source_delta;
    let max_offset = clip.max_source_offset();
    let min_i = 0_i128;
    let max_i = i128::from(max_offset);
    if requested < min_i || requested > max_i {
        return match policy {
            SlipClampPolicy::StrictError => Err(ReverseSlipError::SlipOutOfBounds {
                requested_offset: requested,
                min_offset: 0,
                max_offset,
            }),
            SlipClampPolicy::ClampToSourceBounds => {
                let clamped_offset = requested.clamp(min_i, max_i) as u64;
                let source_applied =
                    i128::from(clamped_offset) - i128::from(clip.source_offset_frames);
                let timeline_applied = if clip.reversed {
                    -source_applied
                } else {
                    source_applied
                };
                let applied = i64::try_from(timeline_applied)
                    .map_err(|_| ReverseSlipError::SlipDeltaOverflow)?;
                Ok((clamped_offset, true, applied))
            }
        };
    }
    let final_offset = requested as u64;
    Ok((final_offset, false, delta_frames))
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3_u64);
    }
    hash
}

#[cfg(test)]
mod tests;
