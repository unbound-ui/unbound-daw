use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BounceSpecError {
    EmptyProjectId,
    EmptyTrackId,
    EmptyClipId,
    EmptyEffectId,
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidClipRange {
        clip_id: String,
        start_frame: u64,
        end_frame: u64,
    },
    DuplicateClipId {
        clip_id: String,
    },
    DuplicateEffectId {
        effect_id: String,
    },
    DuplicateEffectSlot {
        slot_index: u32,
    },
    ClipOverlap {
        left_clip_id: String,
        right_clip_id: String,
    },
    NoClipsSelected,
    LockedTrackBounce {
        track_id: String,
    },
    InvalidTailLimit {
        max_allowed_frames: u64,
        requested_frames: u64,
    },
    InvalidTailThreshold {
        threshold_db_x100: i32,
    },
    InvalidFadeFrames {
        fade_frames: u64,
        available_frames: u64,
    },
    InvalidHoldFrames {
        hold_frames: u64,
    },
    FrameOverflow,
    NonFiniteSample {
        index: usize,
    },
    InvariantViolation {
        detail: String,
    },
    RollbackTrackMismatch {
        expected: String,
        actual: String,
    },
    RollbackClipMissing {
        clip_id: String,
    },
    RollbackEffectMissing {
        effect_id: String,
    },
}

impl fmt::Display for BounceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProjectId => write!(f, "工程标识不能为空"),
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::EmptyEffectId => write!(f, "效果器标识不能为空"),
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "无效采样率 {} 赫兹，必须在 8000 至 384000 之间", rate_hz)
            }
            Self::InvalidClipRange {
                clip_id,
                start_frame,
                end_frame,
            } => write!(
                f,
                "片段 {} 的帧区间无效：起点 {} 不小于终点 {}",
                clip_id, start_frame, end_frame
            ),
            Self::DuplicateClipId { clip_id } => write!(f, "存在重复的片段标识：{}", clip_id),
            Self::DuplicateEffectId { effect_id } => {
                write!(f, "存在重复的效果器标识：{}", effect_id)
            }
            Self::DuplicateEffectSlot { slot_index } => {
                write!(f, "效果链存在重复插槽索引：{}", slot_index)
            }
            Self::ClipOverlap {
                left_clip_id,
                right_clip_id,
            } => write!(
                f,
                "待并轨片段发生重叠：{} 与 {}",
                left_clip_id, right_clip_id
            ),
            Self::NoClipsSelected => write!(f, "未选中任何可用于原位并轨的片段"),
            Self::LockedTrackBounce { track_id } => {
                write!(f, "轨道 {} 处于锁定状态，禁止执行原位并轨", track_id)
            }
            Self::InvalidTailLimit {
                max_allowed_frames,
                requested_frames,
            } => write!(
                f,
                "尾音采样帧数 {} 超出上限 {}",
                requested_frames, max_allowed_frames
            ),
            Self::InvalidTailThreshold { threshold_db_x100 } => write!(
                f,
                "尾音静音检测阈值 {}（百分之一分贝）超出有效范围 [-12000, -100]",
                threshold_db_x100
            ),
            Self::InvalidFadeFrames {
                fade_frames,
                available_frames,
            } => write!(
                f,
                "尾音淡出帧数 {} 超出可用帧数 {}",
                fade_frames, available_frames
            ),
            Self::InvalidHoldFrames { hold_frames } => {
                write!(f, "尾音静音保持帧数无效：{}", hold_frames)
            }
            Self::FrameOverflow => write!(f, "帧位置计算发生整数溢出"),
            Self::NonFiniteSample { index } => {
                write!(f, "尾音检测样本索引 {} 处存在非有限数值", index)
            }
            Self::InvariantViolation { detail } => write!(f, "并轨规范不变量校验失败：{}", detail),
            Self::RollbackTrackMismatch { expected, actual } => {
                write!(f, "回滚快照轨道不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::RollbackClipMissing { clip_id } => {
                write!(f, "回滚检查缺少原片段：{}", clip_id)
            }
            Self::RollbackEffectMissing { effect_id } => {
                write!(f, "回滚检查缺少效果器：{}", effect_id)
            }
        }
    }
}

impl Error for BounceSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BounceTargetMode {
    SelectedClips,
    FullTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BounceDestination {
    ReplaceInPlace,
    NewAudioTrackBelow,
    NewAudioTrackAtEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OriginalClipDisposition {
    MuteAndRetain,
    DisableAndRetain,
    KeepActiveDry,
    DeleteAfterVerify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FxBypassPolicy {
    BypassAllAfterBounce,
    BypassIncludedOnly,
    KeepAllActive,
    RestoreOriginalStates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectKind {
    Instrument,
    Insert,
    Send,
    Analyzer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectTransitionReason {
    BypassedAfterIncludedRender,
    BypassedByFullChainPolicy,
    PreservedActiveByPolicy,
    PreservedAnalyzer,
    ExcludedSend,
    AlreadyBypassed,
    RestoredOriginalState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailModeKind {
    Disabled,
    FixedFrames,
    AutoDetectSilence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailSamplingMode {
    Disabled,
    FixedFrames {
        tail_frames: u64,
    },
    AutoDetectSilence {
        threshold_db_x100: i32,
        hold_frames: u64,
        max_tail_frames: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceClip {
    pub clip_id: String,
    pub track_id: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub was_muted: bool,
    pub was_disabled: bool,
    pub gain_db_x100: i32,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectSlot {
    pub effect_id: String,
    pub slot_index: u32,
    pub kind: EffectKind,
    pub was_bypassed: bool,
    pub include_in_bounce: bool,
    pub reported_tail_frames: u64,
    pub reported_latency_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceConfig {
    pub sample_rate_hz: u32,
    pub target_mode: BounceTargetMode,
    pub destination: BounceDestination,
    pub original_disposition: OriginalClipDisposition,
    pub fx_bypass_policy: FxBypassPolicy,
    pub tail_mode: TailSamplingMode,
    pub max_allowed_tail_frames: u64,
    pub include_sends: bool,
    pub tail_fade_out_frames: u64,
    pub preserve_original_clip_metadata: bool,
    pub track_locked: bool,
    pub latency_compensate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectTransition {
    pub effect_id: String,
    pub slot_index: u32,
    pub kind: EffectKind,
    pub previous_bypassed: bool,
    pub next_bypassed: bool,
    pub included_in_render: bool,
    pub reason: EffectTransitionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginalClipTransition {
    pub clip_id: String,
    pub previous_muted: bool,
    pub next_muted: bool,
    pub previous_disabled: bool,
    pub next_disabled: bool,
    pub retained_in_project: bool,
    pub disposition: OriginalClipDisposition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailSamplingPlan {
    pub mode_kind: TailModeKind,
    pub dry_start_frame: u64,
    pub dry_end_frame: u64,
    pub latency_preroll_frames: u64,
    pub estimated_tail_frames: u64,
    pub allocated_tail_frames: u64,
    pub render_start_frame: u64,
    pub render_end_frame: u64,
    pub tail_fade_out_frames: u64,
    pub tail_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedClipSpec {
    pub rendered_clip_id: String,
    pub target_track_id: String,
    pub source_clip_ids: Vec<String>,
    pub timeline_start_frame: u64,
    pub dry_end_frame: u64,
    pub timeline_end_frame: u64,
    pub sample_rate_hz: u32,
    pub tail_frames: u64,
    pub fade_out_frames: u64,
    pub latency_compensated_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipStateRecord {
    pub muted: bool,
    pub disabled: bool,
    pub retained: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceRollbackSnapshot {
    pub project_id: String,
    pub track_id: String,
    pub clip_states: BTreeMap<String, ClipStateRecord>,
    pub effect_states: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BouncePlan {
    pub project_id: String,
    pub track_id: String,
    pub config: BounceConfig,
    pub tail_plan: TailSamplingPlan,
    pub rendered_clip: RenderedClipSpec,
    pub effect_transitions: Vec<EffectTransition>,
    pub clip_transitions: Vec<OriginalClipTransition>,
    pub rollback_snapshot: BounceRollbackSnapshot,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailDetectResult {
    pub tail_frames: u64,
    pub hit_silence: bool,
    pub truncated_by_limit: bool,
    pub peak_abs: f64,
    pub threshold_linear: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackDiffReport {
    pub changed_clips: Vec<String>,
    pub changed_effects: Vec<String>,
    pub is_clean: bool,
}

pub fn default_bounce_config(sample_rate_hz: u32) -> BounceConfig {
    let four_seconds = u64::from(sample_rate_hz).saturating_mul(4);
    let max_thirty_seconds = u64::from(sample_rate_hz).saturating_mul(30);
    let default_fade = u64::from(sample_rate_hz) / 50;
    BounceConfig {
        sample_rate_hz,
        target_mode: BounceTargetMode::SelectedClips,
        destination: BounceDestination::ReplaceInPlace,
        original_disposition: OriginalClipDisposition::MuteAndRetain,
        fx_bypass_policy: FxBypassPolicy::BypassIncludedOnly,
        tail_mode: TailSamplingMode::AutoDetectSilence {
            threshold_db_x100: -6000,
            hold_frames: u64::from(sample_rate_hz) / 4,
            max_tail_frames: four_seconds,
        },
        max_allowed_tail_frames: max_thirty_seconds,
        include_sends: false,
        tail_fade_out_frames: default_fade,
        preserve_original_clip_metadata: true,
        track_locked: false,
        latency_compensate: true,
    }
}

pub fn db_x100_to_linear(db_x100: i32) -> f64 {
    let db = f64::from(db_x100) / 100.0;
    10.0_f64.powf(db / 20.0)
}

pub fn detect_silence_tail_end(
    samples: &[f64],
    threshold_db_x100: i32,
    hold_frames: u64,
    max_tail_frames: u64,
) -> Result<TailDetectResult, BounceSpecError> {
    if !(-12000..=-100).contains(&threshold_db_x100) {
        return Err(BounceSpecError::InvalidTailThreshold { threshold_db_x100 });
    }
    if hold_frames == 0 {
        return Err(BounceSpecError::InvalidHoldFrames { hold_frames });
    }

    let threshold_linear = db_x100_to_linear(threshold_db_x100);
    let scan_limit = (samples.len() as u64).min(max_tail_frames) as usize;
    let mut peak_abs = 0.0_f64;
    let mut consecutive_silent = 0_u64;
    let mut last_active_frame = 0_u64;

    for (index, sample) in samples.iter().take(scan_limit).enumerate() {
        if !sample.is_finite() {
            return Err(BounceSpecError::NonFiniteSample { index });
        }
        let abs_val = sample.abs();
        if abs_val > peak_abs {
            peak_abs = abs_val;
        }
        if abs_val <= threshold_linear {
            consecutive_silent = consecutive_silent.saturating_add(1);
            if consecutive_silent >= hold_frames {
                let end_frame = last_active_frame
                    .saturating_add(hold_frames)
                    .min(scan_limit as u64);
                return Ok(TailDetectResult {
                    tail_frames: end_frame,
                    hit_silence: true,
                    truncated_by_limit: false,
                    peak_abs,
                    threshold_linear,
                });
            }
        } else {
            consecutive_silent = 0;
            last_active_frame = (index as u64).saturating_add(1);
        }
    }

    let truncated_by_limit = (samples.len() as u64) > max_tail_frames;
    Ok(TailDetectResult {
        tail_frames: scan_limit as u64,
        hit_silence: false,
        truncated_by_limit,
        peak_abs,
        threshold_linear,
    })
}

pub fn build_bounce_plan(
    project_id: &str,
    track_id: &str,
    clips: &[SourceClip],
    effects: &[EffectSlot],
    config: &BounceConfig,
) -> Result<BouncePlan, BounceSpecError> {
    if project_id.trim().is_empty() {
        return Err(BounceSpecError::EmptyProjectId);
    }
    if track_id.trim().is_empty() {
        return Err(BounceSpecError::EmptyTrackId);
    }
    if config.track_locked {
        return Err(BounceSpecError::LockedTrackBounce {
            track_id: track_id.to_owned(),
        });
    }
    if !(8000..=384000).contains(&config.sample_rate_hz) {
        return Err(BounceSpecError::InvalidSampleRate {
            rate_hz: config.sample_rate_hz,
        });
    }

    let mut seen_clip_ids = BTreeSet::new();
    let mut target_clips = Vec::new();
    let mut clip_states = BTreeMap::new();

    for clip in clips {
        if clip.clip_id.trim().is_empty() {
            return Err(BounceSpecError::EmptyClipId);
        }
        if !seen_clip_ids.insert(clip.clip_id.clone()) {
            return Err(BounceSpecError::DuplicateClipId {
                clip_id: clip.clip_id.clone(),
            });
        }
        if clip.start_frame >= clip.end_frame {
            return Err(BounceSpecError::InvalidClipRange {
                clip_id: clip.clip_id.clone(),
                start_frame: clip.start_frame,
                end_frame: clip.end_frame,
            });
        }
        clip_states.insert(
            clip.clip_id.clone(),
            ClipStateRecord {
                muted: clip.was_muted,
                disabled: clip.was_disabled,
                retained: true,
            },
        );
        let matches_mode = match config.target_mode {
            BounceTargetMode::SelectedClips => clip.selected,
            BounceTargetMode::FullTrack => true,
        };
        if matches_mode && clip.track_id == track_id {
            target_clips.push(clip);
        }
    }

    if target_clips.is_empty() {
        return Err(BounceSpecError::NoClipsSelected);
    }

    target_clips.sort_by_key(|c| (c.start_frame, c.end_frame, c.clip_id.as_str()));
    for pair in target_clips.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if left.end_frame > right.start_frame {
            return Err(BounceSpecError::ClipOverlap {
                left_clip_id: left.clip_id.clone(),
                right_clip_id: right.clip_id.clone(),
            });
        }
    }

    let mut seen_effect_ids = BTreeSet::new();
    let mut seen_slots = BTreeSet::new();
    let mut sorted_effects: Vec<&EffectSlot> = Vec::with_capacity(effects.len());
    let mut effect_states = BTreeMap::new();

    for effect in effects {
        if effect.effect_id.trim().is_empty() {
            return Err(BounceSpecError::EmptyEffectId);
        }
        if !seen_effect_ids.insert(effect.effect_id.clone()) {
            return Err(BounceSpecError::DuplicateEffectId {
                effect_id: effect.effect_id.clone(),
            });
        }
        if !seen_slots.insert(effect.slot_index) {
            return Err(BounceSpecError::DuplicateEffectSlot {
                slot_index: effect.slot_index,
            });
        }
        effect_states.insert(effect.effect_id.clone(), effect.was_bypassed);
        sorted_effects.push(effect);
    }

    sorted_effects.sort_by_key(|e| (e.slot_index, e.effect_id.as_str()));

    let mut effect_transitions = Vec::with_capacity(sorted_effects.len());
    let mut max_reported_tail = 0_u64;
    let mut total_latency = 0_u64;

    for effect in &sorted_effects {
        let is_send = effect.kind == EffectKind::Send;
        let is_analyzer = effect.kind == EffectKind::Analyzer;
        let included_in_render = !effect.was_bypassed
            && effect.include_in_bounce
            && !is_analyzer
            && (!is_send || config.include_sends);

        if included_in_render {
            if effect.reported_tail_frames > max_reported_tail {
                max_reported_tail = effect.reported_tail_frames;
            }
            total_latency = total_latency
                .checked_add(effect.reported_latency_frames)
                .ok_or(BounceSpecError::FrameOverflow)?;
        }

        let (next_bypassed, reason) = if effect.was_bypassed {
            (true, EffectTransitionReason::AlreadyBypassed)
        } else if is_analyzer {
            (false, EffectTransitionReason::PreservedAnalyzer)
        } else if is_send && !config.include_sends {
            (false, EffectTransitionReason::ExcludedSend)
        } else {
            match config.fx_bypass_policy {
                FxBypassPolicy::BypassAllAfterBounce => {
                    (true, EffectTransitionReason::BypassedByFullChainPolicy)
                }
                FxBypassPolicy::BypassIncludedOnly => {
                    if included_in_render {
                        (true, EffectTransitionReason::BypassedAfterIncludedRender)
                    } else {
                        (false, EffectTransitionReason::PreservedActiveByPolicy)
                    }
                }
                FxBypassPolicy::KeepAllActive => {
                    (false, EffectTransitionReason::PreservedActiveByPolicy)
                }
                FxBypassPolicy::RestoreOriginalStates => (
                    effect.was_bypassed,
                    EffectTransitionReason::RestoredOriginalState,
                ),
            }
        };

        effect_transitions.push(EffectTransition {
            effect_id: effect.effect_id.clone(),
            slot_index: effect.slot_index,
            kind: effect.kind,
            previous_bypassed: effect.was_bypassed,
            next_bypassed,
            included_in_render,
            reason,
        });
    }

    let dry_start_frame = target_clips[0].start_frame;
    let dry_end_frame = target_clips[target_clips.len() - 1].end_frame;

    let (mode_kind, requested_tail, tail_truncated) = match config.tail_mode {
        TailSamplingMode::Disabled => (TailModeKind::Disabled, 0, false),
        TailSamplingMode::FixedFrames { tail_frames } => {
            if tail_frames > config.max_allowed_tail_frames {
                return Err(BounceSpecError::InvalidTailLimit {
                    max_allowed_frames: config.max_allowed_tail_frames,
                    requested_frames: tail_frames,
                });
            }
            (TailModeKind::FixedFrames, tail_frames, false)
        }
        TailSamplingMode::AutoDetectSilence {
            threshold_db_x100,
            hold_frames,
            max_tail_frames,
        } => {
            if !(-12000..=-100).contains(&threshold_db_x100) {
                return Err(BounceSpecError::InvalidTailThreshold { threshold_db_x100 });
            }
            if hold_frames == 0 {
                return Err(BounceSpecError::InvalidHoldFrames { hold_frames });
            }
            if max_tail_frames > config.max_allowed_tail_frames {
                return Err(BounceSpecError::InvalidTailLimit {
                    max_allowed_frames: config.max_allowed_tail_frames,
                    requested_frames: max_tail_frames,
                });
            }
            let raw_est = max_reported_tail.max(hold_frames);
            let truncated = raw_est > max_tail_frames;
            let clamped = raw_est.min(max_tail_frames);
            (TailModeKind::AutoDetectSilence, clamped, truncated)
        }
    };

    let render_end_frame = dry_end_frame
        .checked_add(requested_tail)
        .ok_or(BounceSpecError::FrameOverflow)?;

    let latency_preroll_frames = if config.latency_compensate {
        total_latency
    } else {
        0
    };
    let render_start_frame = dry_start_frame.saturating_sub(latency_preroll_frames);

    let total_rendered_frames = render_end_frame
        .checked_sub(dry_start_frame)
        .ok_or(BounceSpecError::FrameOverflow)?;
    if config.tail_fade_out_frames > total_rendered_frames {
        return Err(BounceSpecError::InvalidFadeFrames {
            fade_frames: config.tail_fade_out_frames,
            available_frames: total_rendered_frames,
        });
    }
    let tail_fade_out_frames = if requested_tail == 0 {
        0
    } else {
        config.tail_fade_out_frames.min(requested_tail)
    };

    let mut clip_transitions = Vec::with_capacity(target_clips.len());
    let mut source_clip_ids = Vec::with_capacity(target_clips.len());
    for clip in &target_clips {
        source_clip_ids.push(clip.clip_id.clone());
        let (next_muted, next_disabled, retained_in_project) = match config.original_disposition {
            OriginalClipDisposition::MuteAndRetain => (true, clip.was_disabled, true),
            OriginalClipDisposition::DisableAndRetain => (clip.was_muted, true, true),
            OriginalClipDisposition::KeepActiveDry => (clip.was_muted, clip.was_disabled, true),
            OriginalClipDisposition::DeleteAfterVerify => (true, true, false),
        };
        clip_transitions.push(OriginalClipTransition {
            clip_id: clip.clip_id.clone(),
            previous_muted: clip.was_muted,
            next_muted,
            previous_disabled: clip.was_disabled,
            next_disabled,
            retained_in_project,
            disposition: config.original_disposition,
        });
    }

    let target_track_id = match config.destination {
        BounceDestination::ReplaceInPlace => track_id.to_owned(),
        BounceDestination::NewAudioTrackBelow => format!("{}-bip-below", track_id),
        BounceDestination::NewAudioTrackAtEnd => format!("{}-bip-end", track_id),
    };

    let tail_plan = TailSamplingPlan {
        mode_kind,
        dry_start_frame,
        dry_end_frame,
        latency_preroll_frames,
        estimated_tail_frames: max_reported_tail,
        allocated_tail_frames: requested_tail,
        render_start_frame,
        render_end_frame,
        tail_fade_out_frames,
        tail_truncated,
    };

    let rendered_clip_id = format!("bip-{}-{}-{}", track_id, dry_start_frame, render_end_frame);
    let rendered_clip = RenderedClipSpec {
        rendered_clip_id,
        target_track_id,
        source_clip_ids,
        timeline_start_frame: dry_start_frame,
        dry_end_frame,
        timeline_end_frame: render_end_frame,
        sample_rate_hz: config.sample_rate_hz,
        tail_frames: requested_tail,
        fade_out_frames: tail_fade_out_frames,
        latency_compensated_frames: latency_preroll_frames,
    };

    let rollback_snapshot = BounceRollbackSnapshot {
        project_id: project_id.to_owned(),
        track_id: track_id.to_owned(),
        clip_states,
        effect_states,
    };

    let fingerprint_hex = compute_plan_fingerprint(
        project_id,
        track_id,
        &tail_plan,
        &rendered_clip,
        &effect_transitions,
        &clip_transitions,
    );

    let plan = BouncePlan {
        project_id: project_id.to_owned(),
        track_id: track_id.to_owned(),
        config: config.clone(),
        tail_plan,
        rendered_clip,
        effect_transitions,
        clip_transitions,
        rollback_snapshot,
        fingerprint_hex,
    };

    verify_bounce_invariants(&plan)?;
    Ok(plan)
}

pub fn verify_bounce_invariants(plan: &BouncePlan) -> Result<(), BounceSpecError> {
    if plan.rendered_clip.timeline_start_frame != plan.tail_plan.dry_start_frame {
        return Err(BounceSpecError::InvariantViolation {
            detail: "并轨输出起点与干声起点不一致".to_owned(),
        });
    }
    if plan.rendered_clip.timeline_end_frame != plan.tail_plan.render_end_frame {
        return Err(BounceSpecError::InvariantViolation {
            detail: "并轨输出终点与尾音渲染终点不一致".to_owned(),
        });
    }
    let expected_end = plan
        .tail_plan
        .dry_end_frame
        .checked_add(plan.tail_plan.allocated_tail_frames)
        .ok_or(BounceSpecError::FrameOverflow)?;
    if plan.tail_plan.render_end_frame != expected_end {
        return Err(BounceSpecError::InvariantViolation {
            detail: "尾音渲染终点不等于干声终点与尾音帧数之和".to_owned(),
        });
    }
    if plan.tail_plan.allocated_tail_frames > plan.config.max_allowed_tail_frames {
        return Err(BounceSpecError::InvariantViolation {
            detail: "分配尾音帧数超过允许上限".to_owned(),
        });
    }
    if plan.tail_plan.tail_fade_out_frames > plan.tail_plan.allocated_tail_frames {
        return Err(BounceSpecError::InvariantViolation {
            detail: "尾音淡出长度超过分配尾音帧数".to_owned(),
        });
    }
    if plan.clip_transitions.is_empty() {
        return Err(BounceSpecError::InvariantViolation {
            detail: "原片段状态变更记录为空".to_owned(),
        });
    }
    if plan.config.original_disposition == OriginalClipDisposition::MuteAndRetain {
        for transition in &plan.clip_transitions {
            if !transition.next_muted || !transition.retained_in_project {
                return Err(BounceSpecError::InvariantViolation {
                    detail: format!("原片段 {} 未满足静音保留策略", transition.clip_id),
                });
            }
        }
    }
    if plan.config.fx_bypass_policy == FxBypassPolicy::BypassIncludedOnly {
        for transition in &plan.effect_transitions {
            if transition.included_in_render && !transition.next_bypassed {
                return Err(BounceSpecError::InvariantViolation {
                    detail: format!("效果器 {} 已参与渲染但未被旁通", transition.effect_id),
                });
            }
        }
    }
    if plan.fingerprint_hex.len() != 16 {
        return Err(BounceSpecError::InvariantViolation {
            detail: "确定性指纹长度必须为 16 位十六进制字符".to_owned(),
        });
    }
    Ok(())
}

pub fn compute_rollback_diff(
    snapshot: &BounceRollbackSnapshot,
    current_clips: &[SourceClip],
    current_effects: &[EffectSlot],
) -> Result<RollbackDiffReport, BounceSpecError> {
    let mut clip_map = BTreeMap::new();
    for clip in current_clips {
        if clip.track_id != snapshot.track_id {
            return Err(BounceSpecError::RollbackTrackMismatch {
                expected: snapshot.track_id.clone(),
                actual: clip.track_id.clone(),
            });
        }
        clip_map.insert(clip.clip_id.as_str(), clip);
    }

    let mut effect_map = BTreeMap::new();
    for effect in current_effects {
        effect_map.insert(effect.effect_id.as_str(), effect);
    }

    let mut changed_clips = Vec::new();
    for (clip_id, saved) in &snapshot.clip_states {
        let Some(current) = clip_map.get(clip_id.as_str()) else {
            return Err(BounceSpecError::RollbackClipMissing {
                clip_id: clip_id.clone(),
            });
        };
        if current.was_muted != saved.muted || current.was_disabled != saved.disabled {
            changed_clips.push(clip_id.clone());
        }
    }

    let mut changed_effects = Vec::new();
    for (effect_id, saved_bypassed) in &snapshot.effect_states {
        let Some(current) = effect_map.get(effect_id.as_str()) else {
            return Err(BounceSpecError::RollbackEffectMissing {
                effect_id: effect_id.clone(),
            });
        };
        if current.was_bypassed != *saved_bypassed {
            changed_effects.push(effect_id.clone());
        }
    }

    let is_clean = changed_clips.is_empty() && changed_effects.is_empty();
    Ok(RollbackDiffReport {
        changed_clips,
        changed_effects,
        is_clean,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn compute_plan_fingerprint(
    project_id: &str,
    track_id: &str,
    tail_plan: &TailSamplingPlan,
    rendered_clip: &RenderedClipSpec,
    effect_transitions: &[EffectTransition],
    clip_transitions: &[OriginalClipTransition],
) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    fnv1a_update(&mut hash, project_id.as_bytes());
    fnv1a_update(&mut hash, b"|");
    fnv1a_update(&mut hash, track_id.as_bytes());
    fnv1a_update(&mut hash, b"|");
    fnv1a_update(&mut hash, &tail_plan.dry_start_frame.to_le_bytes());
    fnv1a_update(&mut hash, &tail_plan.dry_end_frame.to_le_bytes());
    fnv1a_update(&mut hash, &tail_plan.allocated_tail_frames.to_le_bytes());
    fnv1a_update(&mut hash, &tail_plan.latency_preroll_frames.to_le_bytes());
    fnv1a_update(&mut hash, rendered_clip.rendered_clip_id.as_bytes());
    for eff in effect_transitions {
        fnv1a_update(&mut hash, eff.effect_id.as_bytes());
        fnv1a_update(&mut hash, &[u8::from(eff.next_bypassed)]);
        fnv1a_update(&mut hash, &[u8::from(eff.included_in_render)]);
    }
    for clip in clip_transitions {
        fnv1a_update(&mut hash, clip.clip_id.as_bytes());
        fnv1a_update(&mut hash, &[u8::from(clip.next_muted)]);
        fnv1a_update(&mut hash, &[u8::from(clip.retained_in_project)]);
    }
    format!("{:016x}", hash)
}

#[cfg(test)]
mod tests;
