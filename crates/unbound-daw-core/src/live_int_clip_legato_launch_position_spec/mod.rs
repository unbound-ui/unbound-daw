use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MAX_CROSSFADE_FRAMES: u32 = 48_000;
const PERMILLE_SCALE: u128 = 1_000;
const MINUTES_TO_SECONDS: u128 = 60;
const BPM_MILLI_SCALE: u128 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegatoLaunchError {
    InvalidClipLength {
        clip_id: u64,
        length_ticks: u64,
    },
    InvalidLoopRange {
        clip_id: u64,
        loop_start: u64,
        loop_end: u64,
        length_ticks: u64,
    },
    InvalidQuantizeGrid {
        quantize_ticks: u64,
    },
    InvalidStartOffset {
        clip_id: u64,
        start_offset: u64,
        length_ticks: u64,
    },
    InvalidPpq {
        ppq: u64,
    },
    InvalidBeatsPerBar {
        beats_per_bar: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidCrossfadeDuration {
        crossfade_frames: u32,
        max_crossfade_frames: u32,
    },
    InvalidTempoBpm {
        bpm_milli: u32,
    },
    DuplicateClip {
        track_id: u32,
        clip_id: u64,
    },
    ClipNotFound {
        track_id: u32,
        clip_id: u64,
    },
    TrackNotFound {
        track_id: u32,
    },
    EmptyTrackClipSet {
        track_id: u32,
    },
    InvalidAnchorTick {
        current_tick: u64,
        trigger_tick: u64,
    },
}

impl fmt::Display for LegatoLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidClipLength {
                clip_id,
                length_ticks,
            } => write!(
                f,
                "片段 {} 长度非法：{} tick，必须大于 0",
                clip_id, length_ticks
            ),
            Self::InvalidLoopRange {
                clip_id,
                loop_start,
                loop_end,
                length_ticks,
            } => write!(
                f,
                "片段 {} 循环区间非法：[{}..{})，片段总长为 {} tick",
                clip_id, loop_start, loop_end, length_ticks
            ),
            Self::InvalidQuantizeGrid { quantize_ticks } => {
                write!(f, "量化网格长度非法：{} tick，必须大于 0", quantize_ticks)
            }
            Self::InvalidStartOffset {
                clip_id,
                start_offset,
                length_ticks,
            } => write!(
                f,
                "片段 {} 起始偏移非法：{} tick，必须小于总长 {} tick",
                clip_id, start_offset, length_ticks
            ),
            Self::InvalidPpq { ppq } => write!(f, "PPQ 分辨率非法：{}，必须大于 0", ppq),
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                write!(f, "每小节拍数非法：{}，必须大于 0", beats_per_bar)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{} Hz，必须大于 0", sample_rate_hz)
            }
            Self::InvalidCrossfadeDuration {
                crossfade_frames,
                max_crossfade_frames,
            } => write!(
                f,
                "交叉淡化时长非法：{} 帧，超过上限 {} 帧",
                crossfade_frames, max_crossfade_frames
            ),
            Self::InvalidTempoBpm { bpm_milli } => {
                write!(f, "速度非法：{} mBPM，必须大于 0", bpm_milli)
            }
            Self::DuplicateClip { track_id, clip_id } => {
                write!(f, "轨道 {} 已存在重复片段 {}", track_id, clip_id)
            }
            Self::ClipNotFound { track_id, clip_id } => {
                write!(f, "轨道 {} 未找到片段 {}", track_id, clip_id)
            }
            Self::TrackNotFound { track_id } => write!(f, "未找到轨道 {}", track_id),
            Self::EmptyTrackClipSet { track_id } => write!(f, "轨道 {} 下没有已注册片段", track_id),
            Self::InvalidAnchorTick {
                current_tick,
                trigger_tick,
            } => write!(
                f,
                "触发时刻非法：当前 {} tick 早于触发锚点 {} tick",
                current_tick, trigger_tick
            ),
        }
    }
}

impl std::error::Error for LegatoLaunchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
    Legato,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    None,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar,
    TwoBars,
    FourBars,
    CustomTicks(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseAlignmentPolicy {
    RelativeModulo,
    LoopRelativeNormalized,
    GlobalBarPhase,
    PreserveStartOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnequalLoopWrapMode {
    ModuloWrap,
    ClampToLoopStart,
    OneShotTailStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchTransitionKind {
    SeamlessCrossfade,
    HardCutAtBoundary,
    FadeOutTailOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipPlaybackState {
    Stopped,
    Queued,
    Playing,
    Stopping,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipTimingSpec {
    pub clip_id: u64,
    pub track_id: u32,
    pub length_ticks: u64,
    pub loop_enabled: bool,
    pub loop_start_tick: u64,
    pub loop_end_tick: u64,
    pub start_offset_tick: u64,
    pub launch_mode: LaunchMode,
    pub default_quantization: LaunchQuantization,
}

impl ClipTimingSpec {
    pub fn validate(&self) -> Result<(), LegatoLaunchError> {
        if self.length_ticks == 0 {
            return Err(LegatoLaunchError::InvalidClipLength {
                clip_id: self.clip_id,
                length_ticks: self.length_ticks,
            });
        }
        if self.start_offset_tick >= self.length_ticks {
            return Err(LegatoLaunchError::InvalidStartOffset {
                clip_id: self.clip_id,
                start_offset: self.start_offset_tick,
                length_ticks: self.length_ticks,
            });
        }
        if self.loop_enabled
            && (self.loop_start_tick >= self.loop_end_tick
                || self.loop_end_tick > self.length_ticks)
        {
            return Err(LegatoLaunchError::InvalidLoopRange {
                clip_id: self.clip_id,
                loop_start: self.loop_start_tick,
                loop_end: self.loop_end_tick,
                length_ticks: self.length_ticks,
            });
        }
        Ok(())
    }

    pub fn loop_length_ticks(&self) -> u64 {
        if self.loop_enabled {
            self.loop_end_tick.saturating_sub(self.loop_start_tick)
        } else {
            self.length_ticks.saturating_sub(self.start_offset_tick)
        }
    }

    pub fn resolve_position(
        &self,
        raw_phase_ticks: u64,
        wrap_mode: UnequalLoopWrapMode,
    ) -> ResolvedClipPosition {
        if self.loop_enabled {
            let loop_len = self.loop_length_ticks();
            if loop_len == 0 {
                return ResolvedClipPosition {
                    clip_tick: self.loop_start_tick,
                    loop_cycle_index: 0,
                    wrapped_around: false,
                    ended_one_shot: false,
                    phase_in_loop_ticks: 0,
                    phase_permille: 0,
                };
            }
            match wrap_mode {
                UnequalLoopWrapMode::ModuloWrap => {
                    let phase_in_loop = raw_phase_ticks % loop_len;
                    let cycle = raw_phase_ticks / loop_len;
                    let permille = ((phase_in_loop as u128) * PERMILLE_SCALE / (loop_len as u128))
                        .min(PERMILLE_SCALE) as u16;
                    ResolvedClipPosition {
                        clip_tick: self.loop_start_tick + phase_in_loop,
                        loop_cycle_index: cycle,
                        wrapped_around: cycle > 0,
                        ended_one_shot: false,
                        phase_in_loop_ticks: phase_in_loop,
                        phase_permille: permille,
                    }
                }
                UnequalLoopWrapMode::ClampToLoopStart => {
                    if raw_phase_ticks >= loop_len {
                        ResolvedClipPosition {
                            clip_tick: self.loop_start_tick,
                            loop_cycle_index: raw_phase_ticks / loop_len,
                            wrapped_around: true,
                            ended_one_shot: false,
                            phase_in_loop_ticks: 0,
                            phase_permille: 0,
                        }
                    } else {
                        let permille = ((raw_phase_ticks as u128) * PERMILLE_SCALE
                            / (loop_len as u128))
                            .min(PERMILLE_SCALE) as u16;
                        ResolvedClipPosition {
                            clip_tick: self.loop_start_tick + raw_phase_ticks,
                            loop_cycle_index: 0,
                            wrapped_around: false,
                            ended_one_shot: false,
                            phase_in_loop_ticks: raw_phase_ticks,
                            phase_permille: permille,
                        }
                    }
                }
                UnequalLoopWrapMode::OneShotTailStop => {
                    if raw_phase_ticks >= loop_len {
                        ResolvedClipPosition {
                            clip_tick: self.loop_end_tick,
                            loop_cycle_index: 0,
                            wrapped_around: false,
                            ended_one_shot: true,
                            phase_in_loop_ticks: 0,
                            phase_permille: PERMILLE_SCALE as u16,
                        }
                    } else {
                        let permille = ((raw_phase_ticks as u128) * PERMILLE_SCALE
                            / (loop_len as u128))
                            .min(PERMILLE_SCALE) as u16;
                        ResolvedClipPosition {
                            clip_tick: self.loop_start_tick + raw_phase_ticks,
                            loop_cycle_index: 0,
                            wrapped_around: false,
                            ended_one_shot: false,
                            phase_in_loop_ticks: raw_phase_ticks,
                            phase_permille: permille,
                        }
                    }
                }
            }
        } else {
            let candidate = self.start_offset_tick.saturating_add(raw_phase_ticks);
            if candidate >= self.length_ticks {
                ResolvedClipPosition {
                    clip_tick: self.length_ticks,
                    loop_cycle_index: 0,
                    wrapped_around: false,
                    ended_one_shot: true,
                    phase_in_loop_ticks: 0,
                    phase_permille: PERMILLE_SCALE as u16,
                }
            } else {
                let span = self.length_ticks.saturating_sub(self.start_offset_tick);
                let permille = if span == 0 {
                    0
                } else {
                    ((raw_phase_ticks as u128) * PERMILLE_SCALE / (span as u128))
                        .min(PERMILLE_SCALE) as u16
                };
                ResolvedClipPosition {
                    clip_tick: candidate,
                    loop_cycle_index: 0,
                    wrapped_around: false,
                    ended_one_shot: false,
                    phase_in_loop_ticks: raw_phase_ticks,
                    phase_permille: permille,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedClipPosition {
    pub clip_tick: u64,
    pub loop_cycle_index: u64,
    pub wrapped_around: bool,
    pub ended_one_shot: bool,
    pub phase_in_loop_ticks: u64,
    pub phase_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoLaunchConfig {
    pub ppq: u64,
    pub beats_per_bar: u64,
    pub sample_rate_hz: u32,
    pub tempo_bpm_milli: u32,
    pub crossfade_frames: u32,
    pub max_crossfade_frames: u32,
    pub alignment_policy: PhaseAlignmentPolicy,
    pub unequal_wrap_mode: UnequalLoopWrapMode,
    pub preserve_muted_phase: bool,
}

impl Default for LegatoLaunchConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            beats_per_bar: 4,
            sample_rate_hz: 48_000,
            tempo_bpm_milli: 120_000,
            crossfade_frames: 256,
            max_crossfade_frames: DEFAULT_MAX_CROSSFADE_FRAMES,
            alignment_policy: PhaseAlignmentPolicy::RelativeModulo,
            unequal_wrap_mode: UnequalLoopWrapMode::ModuloWrap,
            preserve_muted_phase: true,
        }
    }
}

impl LegatoLaunchConfig {
    pub fn validate(&self) -> Result<(), LegatoLaunchError> {
        if self.ppq == 0 {
            return Err(LegatoLaunchError::InvalidPpq { ppq: self.ppq });
        }
        if self.beats_per_bar == 0 {
            return Err(LegatoLaunchError::InvalidBeatsPerBar {
                beats_per_bar: self.beats_per_bar,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(LegatoLaunchError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.tempo_bpm_milli == 0 {
            return Err(LegatoLaunchError::InvalidTempoBpm {
                bpm_milli: self.tempo_bpm_milli,
            });
        }
        if self.max_crossfade_frames == 0 || self.crossfade_frames > self.max_crossfade_frames {
            return Err(LegatoLaunchError::InvalidCrossfadeDuration {
                crossfade_frames: self.crossfade_frames,
                max_crossfade_frames: self.max_crossfade_frames,
            });
        }
        Ok(())
    }

    pub fn bar_ticks(&self) -> u64 {
        self.ppq.saturating_mul(self.beats_per_bar)
    }

    pub fn quantization_ticks(&self, q: LaunchQuantization) -> Result<u64, LegatoLaunchError> {
        let ticks = match q {
            LaunchQuantization::None => 0,
            LaunchQuantization::Sixteenth => self.ppq / 4,
            LaunchQuantization::Eighth => self.ppq / 2,
            LaunchQuantization::Quarter => self.ppq,
            LaunchQuantization::Half => self.ppq.saturating_mul(2),
            LaunchQuantization::Bar => self.bar_ticks(),
            LaunchQuantization::TwoBars => self.bar_ticks().saturating_mul(2),
            LaunchQuantization::FourBars => self.bar_ticks().saturating_mul(4),
            LaunchQuantization::CustomTicks(custom) => {
                if custom == 0 {
                    return Err(LegatoLaunchError::InvalidQuantizeGrid {
                        quantize_ticks: custom,
                    });
                }
                custom
            }
        };
        if !matches!(q, LaunchQuantization::None) && ticks == 0 {
            return Err(LegatoLaunchError::InvalidQuantizeGrid {
                quantize_ticks: ticks,
            });
        }
        Ok(ticks)
    }

    pub fn align_trigger_tick(
        &self,
        trigger_tick: u64,
        quantization: LaunchQuantization,
    ) -> Result<u64, LegatoLaunchError> {
        let grid = self.quantization_ticks(quantization)?;
        if grid == 0 {
            return Ok(trigger_tick);
        }
        let remainder = trigger_tick % grid;
        if remainder == 0 {
            Ok(trigger_tick)
        } else {
            Ok(trigger_tick.saturating_add(grid - remainder))
        }
    }

    pub fn ticks_to_frames(&self, ticks: u64) -> u64 {
        let numerator = (ticks as u128)
            .saturating_mul(self.sample_rate_hz as u128)
            .saturating_mul(MINUTES_TO_SECONDS)
            .saturating_mul(BPM_MILLI_SCALE);
        let denominator = (self.ppq as u128).saturating_mul(self.tempo_bpm_milli as u128);
        if denominator == 0 {
            return 0;
        }
        (numerator / denominator).min(u64::MAX as u128) as u64
    }

    pub fn equal_power_gains(&self, frame_index: u32) -> (f64, f64) {
        if self.crossfade_frames == 0 {
            return (0.0, 1.0);
        }
        let clamped = frame_index.min(self.crossfade_frames) as f64;
        let t = clamped / (self.crossfade_frames as f64);
        let angle = t * core::f64::consts::FRAC_PI_2;
        (angle.cos(), angle.sin())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveClipSnapshot {
    pub clip_id: u64,
    pub track_id: u32,
    pub playback_state: ClipPlaybackState,
    pub current_tick: u64,
    pub elapsed_since_launch_ticks: u64,
    pub loop_cycle_index: u64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoSwitchRequest {
    pub track_id: u32,
    pub target_clip_id: u64,
    pub trigger_tick: u64,
    pub quantization_override: Option<LaunchQuantization>,
    pub alignment_override: Option<PhaseAlignmentPolicy>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoSwitchPlan {
    pub track_id: u32,
    pub source_clip_id: Option<u64>,
    pub target_clip_id: u64,
    pub scheduled_switch_tick: u64,
    pub wait_ticks: u64,
    pub inherited_phase_ticks: u64,
    pub target_start_tick: u64,
    pub target_loop_cycle_index: u64,
    pub target_phase_permille: u16,
    pub unequal_loop_folded: bool,
    pub target_ended_one_shot: bool,
    pub transition_kind: SwitchTransitionKind,
    pub crossfade_frames: u32,
    pub source_exit_tick: Option<u64>,
    pub phase_continuity_error_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoLaunchEvent {
    pub sequence: u64,
    pub track_id: u32,
    pub source_clip_id: Option<u64>,
    pub target_clip_id: u64,
    pub switch_tick: u64,
    pub target_start_tick: u64,
    pub alignment_policy: PhaseAlignmentPolicy,
    pub transition_kind: SwitchTransitionKind,
    pub unequal_loop_folded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoLaunchAuditSummary {
    pub track_count: usize,
    pub registered_clip_count: usize,
    pub playing_track_count: usize,
    pub queued_switch_count: usize,
    pub executed_switch_count: u64,
    pub unequal_loop_fold_count: u64,
    pub max_phase_error_ticks: u64,
    pub active_track_ids: BTreeSet<u32>,
}

pub struct LegatoLaunchEngine {
    config: LegatoLaunchConfig,
    tracks: BTreeMap<u32, BTreeMap<u64, ClipTimingSpec>>,
    active_clips: BTreeMap<u32, ActiveClipSnapshot>,
    queued_plans: BTreeMap<u32, LegatoSwitchPlan>,
    event_log: Vec<LegatoLaunchEvent>,
    next_sequence: u64,
    unequal_loop_fold_count: u64,
    max_phase_error_ticks: u64,
}

impl LegatoLaunchEngine {
    pub fn new(config: LegatoLaunchConfig) -> Result<Self, LegatoLaunchError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            active_clips: BTreeMap::new(),
            queued_plans: BTreeMap::new(),
            event_log: Vec::new(),
            next_sequence: 1,
            unequal_loop_fold_count: 0,
            max_phase_error_ticks: 0,
        })
    }

    pub fn config(&self) -> &LegatoLaunchConfig {
        &self.config
    }

    pub fn register_clip(&mut self, clip: ClipTimingSpec) -> Result<(), LegatoLaunchError> {
        clip.validate()?;
        let track_map = self.tracks.entry(clip.track_id).or_default();
        if track_map.contains_key(&clip.clip_id) {
            return Err(LegatoLaunchError::DuplicateClip {
                track_id: clip.track_id,
                clip_id: clip.clip_id,
            });
        }
        track_map.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn set_active_clip(
        &mut self,
        track_id: u32,
        clip_id: u64,
        current_tick: u64,
        elapsed_ticks: u64,
        muted: bool,
    ) -> Result<ActiveClipSnapshot, LegatoLaunchError> {
        let clip = self.lookup_clip(track_id, clip_id)?;
        let resolved = clip.resolve_position(elapsed_ticks, self.config.unequal_wrap_mode);
        let state = if resolved.ended_one_shot {
            ClipPlaybackState::Stopped
        } else {
            ClipPlaybackState::Playing
        };
        let snapshot = ActiveClipSnapshot {
            clip_id,
            track_id,
            playback_state: state,
            current_tick,
            elapsed_since_launch_ticks: elapsed_ticks,
            loop_cycle_index: resolved.loop_cycle_index,
            muted,
        };
        self.active_clips.insert(track_id, snapshot.clone());
        Ok(snapshot)
    }

    pub fn plan_switch(
        &self,
        request: &LegatoSwitchRequest,
    ) -> Result<LegatoSwitchPlan, LegatoLaunchError> {
        let target_clip = self.lookup_clip(request.track_id, request.target_clip_id)?;
        let quantization = request
            .quantization_override
            .unwrap_or(target_clip.default_quantization);
        let scheduled_switch_tick = self
            .config
            .align_trigger_tick(request.trigger_tick, quantization)?;
        let wait_ticks = scheduled_switch_tick.saturating_sub(request.trigger_tick);
        let policy = request
            .alignment_override
            .unwrap_or(self.config.alignment_policy);

        let source_snapshot = self.active_clips.get(&request.track_id);
        let use_legato = matches!(target_clip.launch_mode, LaunchMode::Legato)
            && source_snapshot.is_some_and(|s| {
                matches!(s.playback_state, ClipPlaybackState::Playing)
                    && (!s.muted || self.config.preserve_muted_phase)
            });

        let (source_clip_id, source_exit_tick, inherited_phase_ticks) = if let Some(source) =
            source_snapshot
        {
            let source_spec = self.lookup_clip(request.track_id, source.clip_id)?;
            if scheduled_switch_tick < source.current_tick {
                return Err(LegatoLaunchError::InvalidAnchorTick {
                    current_tick: source.current_tick,
                    trigger_tick: scheduled_switch_tick,
                });
            }
            let advance = scheduled_switch_tick.saturating_sub(source.current_tick);
            let source_elapsed_at_switch =
                source.elapsed_since_launch_ticks.saturating_add(advance);
            let source_pos_at_switch = source_spec
                .resolve_position(source_elapsed_at_switch, self.config.unequal_wrap_mode);
            let phase = if use_legato {
                match policy {
                    PhaseAlignmentPolicy::RelativeModulo => source_elapsed_at_switch,
                    PhaseAlignmentPolicy::LoopRelativeNormalized => {
                        let target_loop_len = target_clip.loop_length_ticks();
                        let source_loop_len = source_spec.loop_length_ticks();
                        if source_loop_len == 0 || target_loop_len == 0 {
                            0
                        } else {
                            ((source_pos_at_switch.phase_in_loop_ticks as u128)
                                .saturating_mul(target_loop_len as u128)
                                / (source_loop_len as u128)) as u64
                        }
                    }
                    PhaseAlignmentPolicy::GlobalBarPhase => {
                        let bar = self.config.bar_ticks();
                        if bar == 0 {
                            0
                        } else {
                            scheduled_switch_tick % bar
                        }
                    }
                    PhaseAlignmentPolicy::PreserveStartOffset => 0,
                }
            } else if matches!(policy, PhaseAlignmentPolicy::GlobalBarPhase) {
                let bar = self.config.bar_ticks();
                if bar == 0 {
                    0
                } else {
                    scheduled_switch_tick % bar
                }
            } else {
                0
            };
            (
                Some(source.clip_id),
                Some(source_pos_at_switch.clip_tick),
                phase,
            )
        } else {
            let phase = if matches!(policy, PhaseAlignmentPolicy::GlobalBarPhase) {
                let bar = self.config.bar_ticks();
                if bar == 0 {
                    0
                } else {
                    scheduled_switch_tick % bar
                }
            } else {
                0
            };
            (None, None, phase)
        };

        let resolved_target =
            target_clip.resolve_position(inherited_phase_ticks, self.config.unequal_wrap_mode);

        let phase_continuity_error_ticks =
            if use_legato && !matches!(policy, PhaseAlignmentPolicy::PreserveStartOffset) {
                let target_len = target_clip.loop_length_ticks();
                if target_len == 0 {
                    0
                } else {
                    let expected = inherited_phase_ticks % target_len;
                    resolved_target.phase_in_loop_ticks.abs_diff(expected)
                }
            } else {
                0
            };

        let (transition_kind, crossfade_frames) = if source_clip_id.is_some()
            && self.config.crossfade_frames > 0
            && !resolved_target.ended_one_shot
        {
            (
                SwitchTransitionKind::SeamlessCrossfade,
                self.config.crossfade_frames,
            )
        } else if source_clip_id.is_some() && resolved_target.ended_one_shot {
            (
                SwitchTransitionKind::FadeOutTailOnly,
                self.config.crossfade_frames,
            )
        } else {
            (SwitchTransitionKind::HardCutAtBoundary, 0)
        };

        Ok(LegatoSwitchPlan {
            track_id: request.track_id,
            source_clip_id,
            target_clip_id: request.target_clip_id,
            scheduled_switch_tick,
            wait_ticks,
            inherited_phase_ticks,
            target_start_tick: resolved_target.clip_tick,
            target_loop_cycle_index: resolved_target.loop_cycle_index,
            target_phase_permille: resolved_target.phase_permille,
            unequal_loop_folded: resolved_target.wrapped_around,
            target_ended_one_shot: resolved_target.ended_one_shot,
            transition_kind,
            crossfade_frames,
            source_exit_tick,
            phase_continuity_error_ticks,
        })
    }

    pub fn queue_switch(
        &mut self,
        request: &LegatoSwitchRequest,
    ) -> Result<LegatoSwitchPlan, LegatoLaunchError> {
        let plan = self.plan_switch(request)?;
        self.queued_plans.insert(request.track_id, plan.clone());
        Ok(plan)
    }

    pub fn cancel_queued_switch(&mut self, track_id: u32) -> Option<LegatoSwitchPlan> {
        self.queued_plans.remove(&track_id)
    }

    pub fn advance_to(
        &mut self,
        current_tick: u64,
    ) -> Result<Vec<LegatoLaunchEvent>, LegatoLaunchError> {
        let due_tracks: Vec<u32> = self
            .queued_plans
            .iter()
            .filter(|(_, plan)| plan.scheduled_switch_tick <= current_tick)
            .map(|(track_id, _)| *track_id)
            .collect();

        let mut executed = Vec::new();
        for track_id in due_tracks {
            if let Some(plan) = self.queued_plans.remove(&track_id) {
                let target_clip = self.lookup_clip(track_id, plan.target_clip_id)?;
                let overshoot = current_tick.saturating_sub(plan.scheduled_switch_tick);
                let total_elapsed = plan.inherited_phase_ticks.saturating_add(overshoot);
                let resolved =
                    target_clip.resolve_position(total_elapsed, self.config.unequal_wrap_mode);
                let state = if resolved.ended_one_shot {
                    ClipPlaybackState::Stopped
                } else {
                    ClipPlaybackState::Playing
                };

                self.active_clips.insert(
                    track_id,
                    ActiveClipSnapshot {
                        clip_id: plan.target_clip_id,
                        track_id,
                        playback_state: state,
                        current_tick,
                        elapsed_since_launch_ticks: total_elapsed,
                        loop_cycle_index: resolved.loop_cycle_index,
                        muted: false,
                    },
                );

                if plan.unequal_loop_folded {
                    self.unequal_loop_fold_count = self.unequal_loop_fold_count.saturating_add(1);
                }
                if plan.phase_continuity_error_ticks > self.max_phase_error_ticks {
                    self.max_phase_error_ticks = plan.phase_continuity_error_ticks;
                }

                let event = LegatoLaunchEvent {
                    sequence: self.next_sequence,
                    track_id,
                    source_clip_id: plan.source_clip_id,
                    target_clip_id: plan.target_clip_id,
                    switch_tick: plan.scheduled_switch_tick,
                    target_start_tick: plan.target_start_tick,
                    alignment_policy: self.config.alignment_policy,
                    transition_kind: plan.transition_kind,
                    unequal_loop_folded: plan.unequal_loop_folded,
                };
                self.next_sequence = self.next_sequence.saturating_add(1);
                self.event_log.push(event.clone());
                executed.push(event);
            }
        }
        Ok(executed)
    }

    pub fn stop_track(&mut self, track_id: u32) -> Result<(), LegatoLaunchError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LegatoLaunchError::TrackNotFound { track_id });
        }
        self.queued_plans.remove(&track_id);
        if let Some(active) = self.active_clips.get_mut(&track_id) {
            active.playback_state = ClipPlaybackState::Stopped;
        }
        Ok(())
    }

    pub fn active_clip(&self, track_id: u32) -> Option<&ActiveClipSnapshot> {
        self.active_clips.get(&track_id)
    }

    pub fn queued_plan(&self, track_id: u32) -> Option<&LegatoSwitchPlan> {
        self.queued_plans.get(&track_id)
    }

    pub fn event_log(&self) -> &[LegatoLaunchEvent] {
        &self.event_log
    }

    pub fn audit_summary(&self) -> LegatoLaunchAuditSummary {
        let registered_clip_count = self.tracks.values().map(|clips| clips.len()).sum();
        let active_track_ids: BTreeSet<u32> = self
            .active_clips
            .iter()
            .filter(|(_, snap)| matches!(snap.playback_state, ClipPlaybackState::Playing))
            .map(|(track_id, _)| *track_id)
            .collect();
        LegatoLaunchAuditSummary {
            track_count: self.tracks.len(),
            registered_clip_count,
            playing_track_count: active_track_ids.len(),
            queued_switch_count: self.queued_plans.len(),
            executed_switch_count: self.event_log.len() as u64,
            unequal_loop_fold_count: self.unequal_loop_fold_count,
            max_phase_error_ticks: self.max_phase_error_ticks,
            active_track_ids,
        }
    }

    fn lookup_clip(
        &self,
        track_id: u32,
        clip_id: u64,
    ) -> Result<&ClipTimingSpec, LegatoLaunchError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LegatoLaunchError::TrackNotFound { track_id })?;
        if track.is_empty() {
            return Err(LegatoLaunchError::EmptyTrackClipSet { track_id });
        }
        track
            .get(&clip_id)
            .ok_or(LegatoLaunchError::ClipNotFound { track_id, clip_id })
    }
}

#[cfg(test)]
mod tests;
