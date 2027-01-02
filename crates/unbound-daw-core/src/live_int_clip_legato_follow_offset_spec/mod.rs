use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClipPlaybackMode {
    Loop,
    OneShot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegatoQuantization {
    None,
    Beat1,
    Beat2,
    Bar1,
    Bar2,
    Bar4,
}

impl LegatoQuantization {
    pub fn to_ticks(self, time_signature: TimeSignatureSpec) -> Result<u64, LegatoSpecError> {
        time_signature.validate()?;
        let beat = time_signature.ppq;
        let bar = beat
            .checked_mul(u64::from(time_signature.beats_per_bar))
            .ok_or_else(|| LegatoSpecError::ArithmeticOverflow {
                message: "小节刻度计算溢出".to_string(),
            })?;
        let ticks = match self {
            Self::None => 0,
            Self::Beat1 => beat,
            Self::Beat2 => {
                beat.checked_mul(2)
                    .ok_or_else(|| LegatoSpecError::ArithmeticOverflow {
                        message: "两拍量化刻度计算溢出".to_string(),
                    })?
            }
            Self::Bar1 => bar,
            Self::Bar2 => {
                bar.checked_mul(2)
                    .ok_or_else(|| LegatoSpecError::ArithmeticOverflow {
                        message: "两小节量化刻度计算溢出".to_string(),
                    })?
            }
            Self::Bar4 => {
                bar.checked_mul(4)
                    .ok_or_else(|| LegatoSpecError::ArithmeticOverflow {
                        message: "四小节量化刻度计算溢出".to_string(),
                    })?
            }
        };
        Ok(ticks)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegatoTargetOutcome {
    Continued,
    WrappedInLoop,
    StoppedAtEnd,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LegatoSpecError {
    InvalidTimebase {
        message: String,
    },
    InvalidClipId {
        message: String,
    },
    InvalidClipRange {
        clip_id: String,
        message: String,
    },
    InvalidLoopRange {
        clip_id: String,
        message: String,
    },
    SourcePlayheadOutOfBounds {
        clip_id: String,
        playhead_rel_tick: u64,
        length_ticks: u64,
    },
    ClipMismatch {
        expected: String,
        actual: String,
    },
    DuplicateClipId {
        clip_id: String,
    },
    ClipNotFound {
        clip_id: String,
    },
    ArithmeticOverflow {
        message: String,
    },
}

impl fmt::Display for LegatoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimebase { message } => write!(f, "时基参数无效: {message}"),
            Self::InvalidClipId { message } => write!(f, "片段标识无效: {message}"),
            Self::InvalidClipRange { clip_id, message } => {
                write!(f, "片段[{clip_id}]区间无效: {message}")
            }
            Self::InvalidLoopRange { clip_id, message } => {
                write!(f, "片段[{clip_id}]循环区间无效: {message}")
            }
            Self::SourcePlayheadOutOfBounds {
                clip_id,
                playhead_rel_tick,
                length_ticks,
            } => write!(
                f,
                "源片段[{clip_id}]相对播放头越界: {playhead_rel_tick} > {length_ticks}"
            ),
            Self::ClipMismatch { expected, actual } => {
                write!(f, "片段标识不匹配: 期望[{expected}]，实际[{actual}]")
            }
            Self::DuplicateClipId { clip_id } => write!(f, "片段标识重复注册: [{clip_id}]"),
            Self::ClipNotFound { clip_id } => write!(f, "未找到片段: [{clip_id}]"),
            Self::ArithmeticOverflow { message } => write!(f, "数值计算溢出: {message}"),
        }
    }
}

impl Error for LegatoSpecError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimeSignatureSpec {
    pub beats_per_bar: u32,
    pub ppq: u64,
}

impl TimeSignatureSpec {
    pub fn validate(self) -> Result<(), LegatoSpecError> {
        if self.beats_per_bar == 0 {
            return Err(LegatoSpecError::InvalidTimebase {
                message: "每小节拍数必须大于零".to_string(),
            });
        }
        if self.ppq == 0 {
            return Err(LegatoSpecError::InvalidTimebase {
                message: "每拍刻度数必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipLegatoSpec {
    pub clip_id: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub loop_start_tick: u64,
    pub loop_end_tick: u64,
    pub playback_mode: ClipPlaybackMode,
    pub offset_inherit_enabled: bool,
}

impl ClipLegatoSpec {
    pub fn validate(&self) -> Result<(), LegatoSpecError> {
        if self.clip_id.trim().is_empty() {
            return Err(LegatoSpecError::InvalidClipId {
                message: "片段标识不能为空".to_string(),
            });
        }
        if self.end_tick <= self.start_tick {
            return Err(LegatoSpecError::InvalidClipRange {
                clip_id: self.clip_id.clone(),
                message: "结束刻度必须大于起始刻度".to_string(),
            });
        }
        if self.playback_mode == ClipPlaybackMode::Loop {
            if self.loop_end_tick <= self.loop_start_tick {
                return Err(LegatoSpecError::InvalidLoopRange {
                    clip_id: self.clip_id.clone(),
                    message: "循环结束刻度必须大于循环起始刻度".to_string(),
                });
            }
            if self.loop_start_tick < self.start_tick || self.loop_end_tick > self.end_tick {
                return Err(LegatoSpecError::InvalidLoopRange {
                    clip_id: self.clip_id.clone(),
                    message: "循环区间必须完全位于片段起止区间内".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn clip_length_ticks(&self) -> Result<u64, LegatoSpecError> {
        self.validate()?;
        self.end_tick.checked_sub(self.start_tick).ok_or_else(|| {
            LegatoSpecError::InvalidClipRange {
                clip_id: self.clip_id.clone(),
                message: "片段长度下溢".to_string(),
            }
        })
    }

    pub fn loop_length_ticks(&self) -> Result<u64, LegatoSpecError> {
        self.validate()?;
        if self.playback_mode != ClipPlaybackMode::Loop {
            return Ok(0);
        }
        self.loop_end_tick
            .checked_sub(self.loop_start_tick)
            .ok_or_else(|| LegatoSpecError::InvalidLoopRange {
                clip_id: self.clip_id.clone(),
                message: "循环长度下溢".to_string(),
            })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegatoSwitchRequest {
    pub source_clip_id: String,
    pub target_clip_id: String,
    pub source_playhead_rel_tick: u64,
    pub transport_tick: u64,
    pub quantization: LegatoQuantization,
    pub preserve_source_offset: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegatoSwitchPlan {
    pub source_clip_id: String,
    pub target_clip_id: String,
    pub trigger_tick: u64,
    pub quantize_wait_ticks: u64,
    pub projected_source_offset_ticks: u64,
    pub resolved_target_offset_ticks: Option<u64>,
    pub loop_wrap_count: u64,
    pub outcome: LegatoTargetOutcome,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegatoSessionCatalog {
    time_signature: TimeSignatureSpec,
    clips: BTreeMap<String, ClipLegatoSpec>,
    active_clips: BTreeSet<String>,
}

impl LegatoSessionCatalog {
    pub fn new(time_signature: TimeSignatureSpec) -> Result<Self, LegatoSpecError> {
        time_signature.validate()?;
        Ok(Self {
            time_signature,
            clips: BTreeMap::new(),
            active_clips: BTreeSet::new(),
        })
    }

    pub fn register_clip(&mut self, spec: ClipLegatoSpec) -> Result<(), LegatoSpecError> {
        spec.validate()?;
        if self.clips.contains_key(&spec.clip_id) {
            return Err(LegatoSpecError::DuplicateClipId {
                clip_id: spec.clip_id,
            });
        }
        self.clips.insert(spec.clip_id.clone(), spec);
        Ok(())
    }

    pub fn mark_playing(&mut self, clip_id: &str) -> Result<(), LegatoSpecError> {
        if !self.clips.contains_key(clip_id) {
            return Err(LegatoSpecError::ClipNotFound {
                clip_id: clip_id.to_string(),
            });
        }
        self.active_clips.insert(clip_id.to_string());
        Ok(())
    }

    pub fn active_clip_ids(&self) -> &BTreeSet<String> {
        &self.active_clips
    }

    pub fn evaluate_switch(
        &self,
        request: &LegatoSwitchRequest,
    ) -> Result<LegatoSwitchPlan, LegatoSpecError> {
        let source = self.clips.get(&request.source_clip_id).ok_or_else(|| {
            LegatoSpecError::ClipNotFound {
                clip_id: request.source_clip_id.clone(),
            }
        })?;
        let target = self.clips.get(&request.target_clip_id).ok_or_else(|| {
            LegatoSpecError::ClipNotFound {
                clip_id: request.target_clip_id.clone(),
            }
        })?;
        resolve_legato_switch(source, target, request, self.time_signature)
    }

    pub fn evaluate_batch(
        &self,
        requests: &[LegatoSwitchRequest],
    ) -> Result<Vec<LegatoSwitchPlan>, LegatoSpecError> {
        let mut plans = Vec::with_capacity(requests.len());
        for request in requests {
            plans.push(self.evaluate_switch(request)?);
        }
        Ok(plans)
    }
}

pub fn align_trigger_tick(
    transport_tick: u64,
    quantization: LegatoQuantization,
    time_signature: TimeSignatureSpec,
) -> Result<(u64, u64), LegatoSpecError> {
    let grid = quantization.to_ticks(time_signature)?;
    if grid == 0 {
        return Ok((transport_tick, 0));
    }
    let remainder = transport_tick % grid;
    if remainder == 0 {
        return Ok((transport_tick, 0));
    }
    let wait = grid - remainder;
    let trigger =
        transport_tick
            .checked_add(wait)
            .ok_or_else(|| LegatoSpecError::ArithmeticOverflow {
                message: "量化触发刻度计算溢出".to_string(),
            })?;
    Ok((trigger, wait))
}

fn wrap_offset_in_loop(
    offset_rel: u64,
    clip: &ClipLegatoSpec,
) -> Result<(u64, u64, LegatoTargetOutcome), LegatoSpecError> {
    let loop_start_rel = clip
        .loop_start_tick
        .checked_sub(clip.start_tick)
        .ok_or_else(|| LegatoSpecError::InvalidLoopRange {
            clip_id: clip.clip_id.clone(),
            message: "相对循环起点下溢".to_string(),
        })?;
    let loop_end_rel = clip
        .loop_end_tick
        .checked_sub(clip.start_tick)
        .ok_or_else(|| LegatoSpecError::InvalidLoopRange {
            clip_id: clip.clip_id.clone(),
            message: "相对循环终点下溢".to_string(),
        })?;
    let loop_len = clip.loop_length_ticks()?;
    if offset_rel < loop_end_rel {
        return Ok((offset_rel, 0, LegatoTargetOutcome::Continued));
    }
    let into_loop = offset_rel.checked_sub(loop_start_rel).ok_or_else(|| {
        LegatoSpecError::ArithmeticOverflow {
            message: "循环回绕偏移下溢".to_string(),
        }
    })?;
    let wraps = into_loop / loop_len;
    let rem = into_loop % loop_len;
    let wrapped_rel =
        loop_start_rel
            .checked_add(rem)
            .ok_or_else(|| LegatoSpecError::ArithmeticOverflow {
                message: "循环回绕结果溢出".to_string(),
            })?;
    Ok((wrapped_rel, wraps, LegatoTargetOutcome::WrappedInLoop))
}

pub fn resolve_legato_switch(
    source: &ClipLegatoSpec,
    target: &ClipLegatoSpec,
    request: &LegatoSwitchRequest,
    time_signature: TimeSignatureSpec,
) -> Result<LegatoSwitchPlan, LegatoSpecError> {
    time_signature.validate()?;
    let source_len = source.clip_length_ticks()?;
    let target_len = target.clip_length_ticks()?;
    if request.source_clip_id != source.clip_id {
        return Err(LegatoSpecError::ClipMismatch {
            expected: source.clip_id.clone(),
            actual: request.source_clip_id.clone(),
        });
    }
    if request.target_clip_id != target.clip_id {
        return Err(LegatoSpecError::ClipMismatch {
            expected: target.clip_id.clone(),
            actual: request.target_clip_id.clone(),
        });
    }
    if request.source_playhead_rel_tick > source_len {
        return Err(LegatoSpecError::SourcePlayheadOutOfBounds {
            clip_id: source.clip_id.clone(),
            playhead_rel_tick: request.source_playhead_rel_tick,
            length_ticks: source_len,
        });
    }
    let (trigger_tick, quantize_wait_ticks) =
        align_trigger_tick(request.transport_tick, request.quantization, time_signature)?;
    let inherit = request.preserve_source_offset && target.offset_inherit_enabled;
    if !inherit {
        return Ok(LegatoSwitchPlan {
            source_clip_id: source.clip_id.clone(),
            target_clip_id: target.clip_id.clone(),
            trigger_tick,
            quantize_wait_ticks,
            projected_source_offset_ticks: 0,
            resolved_target_offset_ticks: Some(0),
            loop_wrap_count: 0,
            outcome: LegatoTargetOutcome::Continued,
        });
    }
    let raw_projected = request
        .source_playhead_rel_tick
        .checked_add(quantize_wait_ticks)
        .ok_or_else(|| LegatoSpecError::ArithmeticOverflow {
            message: "源播放头投影刻度计算溢出".to_string(),
        })?;
    let projected_source_offset_ticks = match source.playback_mode {
        ClipPlaybackMode::Loop => {
            let (wrapped, _, _) = wrap_offset_in_loop(raw_projected, source)?;
            wrapped
        }
        ClipPlaybackMode::OneShot => raw_projected.min(source_len),
    };
    let (resolved_target_offset_ticks, loop_wrap_count, outcome) = match target.playback_mode {
        ClipPlaybackMode::OneShot => {
            if projected_source_offset_ticks >= target_len {
                (None, 0, LegatoTargetOutcome::StoppedAtEnd)
            } else {
                (
                    Some(projected_source_offset_ticks),
                    0,
                    LegatoTargetOutcome::Continued,
                )
            }
        }
        ClipPlaybackMode::Loop => {
            let (wrapped, wraps, status) =
                wrap_offset_in_loop(projected_source_offset_ticks, target)?;
            (Some(wrapped), wraps, status)
        }
    };
    Ok(LegatoSwitchPlan {
        source_clip_id: source.clip_id.clone(),
        target_clip_id: target.clip_id.clone(),
        trigger_tick,
        quantize_wait_ticks,
        projected_source_offset_ticks,
        resolved_target_offset_ticks,
        loop_wrap_count,
        outcome,
    })
}

#[cfg(test)]
mod tests;
