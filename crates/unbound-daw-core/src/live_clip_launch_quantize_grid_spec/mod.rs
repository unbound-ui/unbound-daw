use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const DEFAULT_PPQ: u32 = 960;
const MAX_PPQ: u32 = 19_200;
const MIN_PPQ: u32 = 4;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const DEFAULT_EARLY_TOLERANCE_TICKS: u64 = 60;
const MAX_BAR_NUMERATOR: u16 = 64;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Debug, PartialEq)]
pub enum ClipLaunchQuantizeError {
    InvalidPpq(u32),
    InvalidBpm,
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidEarlyTolerance {
        tolerance: u64,
        max_allowed: u64,
    },
    InvalidClipLengthTicks,
    InvalidLoopBounds {
        loop_start: u64,
        loop_end: u64,
        clip_length: u64,
    },
    TickArithmeticOverflow,
    DuplicateTrackId(u64),
    DuplicateClipId(u64),
    TrackNotFound(u64),
    ClipNotFound(u64),
    InvalidRange {
        start_tick: u64,
        end_tick: u64,
    },
    ActiveClipTrackMismatch {
        clip_id: u64,
        clip_track_id: u64,
        active_track_id: u64,
    },
    InvalidActiveClipState(u64),
}

impl ClipLaunchQuantizeError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq(ppq) => {
                format!("每拍分辨率无效：{ppq}（有效范围为 {MIN_PPQ}..={MAX_PPQ}）")
            }
            Self::InvalidBpm => {
                format!("速度数值无效：必须为有限正数且处于 {MIN_BPM}..={MAX_BPM} 范围内")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => format!(
                "拍号无效：{numerator}/{denominator}（分子须在 1..={MAX_BAR_NUMERATOR} 内，分母须为 1、2、4、8、16 或 32）"
            ),
            Self::InvalidEarlyTolerance {
                tolerance,
                max_allowed,
            } => format!(
                "提前容差窗无效：{tolerance} tick（不得超过半个量化步长 {max_allowed} tick）"
            ),
            Self::InvalidClipLengthTicks => "片段总长度必须大于 0 tick".to_string(),
            Self::InvalidLoopBounds {
                loop_start,
                loop_end,
                clip_length,
            } => format!(
                "循环区间无效：起点 {loop_start}、终点 {loop_end} 与片段长度 {clip_length} 不一致"
            ),
            Self::TickArithmeticOverflow => "节拍刻度计算发生整数溢出".to_string(),
            Self::DuplicateTrackId(track_id) => format!("音轨编号重复：{track_id}"),
            Self::DuplicateClipId(clip_id) => format!("演出现场片段编号重复：{clip_id}"),
            Self::TrackNotFound(track_id) => format!("未找到指定音轨：{track_id}"),
            Self::ClipNotFound(clip_id) => format!("未找到指定演出现场片段：{clip_id}"),
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => format!("查询区间无效：起点 {start_tick} 大于终点 {end_tick}"),
            Self::ActiveClipTrackMismatch {
                clip_id,
                clip_track_id,
                active_track_id,
            } => format!(
                "活动片段音轨不匹配：片段 {clip_id} 属于音轨 {clip_track_id}，但传入音轨为 {active_track_id}"
            ),
            Self::InvalidActiveClipState(clip_id) => {
                format!("活动片段状态无效：片段 {clip_id} 的循环或长度参数不合法")
            }
        }
    }
}

impl Display for ClipLaunchQuantizeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ClipLaunchQuantizeError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, ClipLaunchQuantizeError> {
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > MAX_BAR_NUMERATOR || !valid_den {
            return Err(ClipLaunchQuantizeError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn beat_ticks(&self, ppq: u32) -> Result<u64, ClipLaunchQuantizeError> {
        validate_ppq(ppq)?;
        let quarter_ticks = u64::from(ppq);
        let scaled = quarter_ticks
            .checked_mul(4)
            .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow)?;
        let beat = scaled / u64::from(self.denominator);
        if beat == 0 {
            return Err(ClipLaunchQuantizeError::InvalidPpq(ppq));
        }
        Ok(beat)
    }

    pub fn bar_ticks(&self, ppq: u32) -> Result<u64, ClipLaunchQuantizeError> {
        let beat = self.beat_ticks(ppq)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow)
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self::four_four()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LaunchQuantization {
    None,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

impl LaunchQuantization {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "立即触发",
            Self::Sixteenth => "1/16 音符",
            Self::Eighth => "1/8 音符",
            Self::Quarter => "1/4 音符",
            Self::Half => "1/2 音符",
            Self::Bar1 => "1 小节",
            Self::Bar2 => "2 小节",
            Self::Bar4 => "4 小节",
            Self::Bar8 => "8 小节",
        }
    }

    pub fn is_immediate(&self) -> bool {
        matches!(self, Self::None)
    }

    pub fn all_presets() -> [Self; 9] {
        [
            Self::None,
            Self::Sixteenth,
            Self::Eighth,
            Self::Quarter,
            Self::Half,
            Self::Bar1,
            Self::Bar2,
            Self::Bar4,
            Self::Bar8,
        ]
    }

    pub fn step_ticks(&self, ppq: u32, sig: TimeSignature) -> Result<u64, ClipLaunchQuantizeError> {
        validate_ppq(ppq)?;
        let quarter = u64::from(ppq);
        match self {
            Self::None => Ok(0),
            Self::Sixteenth => Ok(quarter / 4),
            Self::Eighth => Ok(quarter / 2),
            Self::Quarter => Ok(quarter),
            Self::Half => quarter
                .checked_mul(2)
                .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow),
            Self::Bar1 => sig.bar_ticks(ppq),
            Self::Bar2 => sig
                .bar_ticks(ppq)?
                .checked_mul(2)
                .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow),
            Self::Bar4 => sig
                .bar_ticks(ppq)?
                .checked_mul(4)
                .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow),
            Self::Bar8 => sig
                .bar_ticks(ppq)?
                .checked_mul(8)
                .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow),
        }
    }

    fn code(&self) -> u8 {
        match self {
            Self::None => 0,
            Self::Sixteenth => 1,
            Self::Eighth => 2,
            Self::Quarter => 3,
            Self::Half => 4,
            Self::Bar1 => 5,
            Self::Bar2 => 6,
            Self::Bar4 => 7,
            Self::Bar8 => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

impl LaunchMode {
    fn code(&self) -> u8 {
        match self {
            Self::Trigger => 0,
            Self::Gate => 1,
            Self::Toggle => 2,
            Self::Repeat => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum QuantizeSource {
    GlobalDefault,
    TrackOverride,
    ClipOverride,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BoundaryAlignMode {
    NextBoundary,
    ExactOrNext,
    SnapWithEarlyTolerance,
}

impl BoundaryAlignMode {
    fn code(&self) -> u8 {
        match self {
            Self::NextBoundary => 0,
            Self::ExactOrNext => 1,
            Self::SnapWithEarlyTolerance => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegatoConfig {
    pub enabled: bool,
    pub preserve_offset: bool,
    pub wrap_to_loop: bool,
}

impl Default for LegatoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preserve_offset: true,
            wrap_to_loop: true,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackLaunchSpec {
    pub track_id: u64,
    pub quantization_override: Option<LaunchQuantization>,
    pub legato_override: Option<bool>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipLaunchSpec {
    pub clip_id: u64,
    pub track_id: u64,
    pub quantization_override: Option<LaunchQuantization>,
    pub launch_mode: LaunchMode,
    pub legato: LegatoConfig,
    pub loop_start_ticks: u64,
    pub loop_end_ticks: u64,
    pub clip_length_ticks: u64,
}

impl ClipLaunchSpec {
    pub fn validate(&self) -> Result<(), ClipLaunchQuantizeError> {
        if self.clip_length_ticks == 0 {
            return Err(ClipLaunchQuantizeError::InvalidClipLengthTicks);
        }
        if self.loop_start_ticks >= self.loop_end_ticks
            || self.loop_end_ticks > self.clip_length_ticks
        {
            return Err(ClipLaunchQuantizeError::InvalidLoopBounds {
                loop_start: self.loop_start_ticks,
                loop_end: self.loop_end_ticks,
                clip_length: self.clip_length_ticks,
            });
        }
        Ok(())
    }

    pub fn loop_len(&self) -> u64 {
        self.loop_end_ticks.saturating_sub(self.loop_start_ticks)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GlobalLaunchGridConfig {
    pub ppq: u32,
    pub bpm: f64,
    pub time_signature: TimeSignature,
    pub global_quantization: LaunchQuantization,
    pub align_mode: BoundaryAlignMode,
    pub early_tolerance_ticks: u64,
    pub default_legato: LegatoConfig,
}

impl Default for GlobalLaunchGridConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            bpm: 120.0,
            time_signature: TimeSignature::four_four(),
            global_quantization: LaunchQuantization::Bar1,
            align_mode: BoundaryAlignMode::ExactOrNext,
            early_tolerance_ticks: DEFAULT_EARLY_TOLERANCE_TICKS,
            default_legato: LegatoConfig::default(),
        }
    }
}

impl GlobalLaunchGridConfig {
    pub fn validate(&self) -> Result<(), ClipLaunchQuantizeError> {
        validate_ppq(self.ppq)?;
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(ClipLaunchQuantizeError::InvalidBpm);
        }
        let validated_sig = TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        let step = self
            .global_quantization
            .step_ticks(self.ppq, validated_sig)?;
        if step > 0 {
            let max_allowed = step / 2;
            if self.early_tolerance_ticks > max_allowed {
                return Err(ClipLaunchQuantizeError::InvalidEarlyTolerance {
                    tolerance: self.early_tolerance_ticks,
                    max_allowed,
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveClipState {
    pub clip_id: u64,
    pub track_id: u64,
    pub started_at_tick: u64,
    pub initial_phase_ticks: u64,
    pub loop_start_ticks: u64,
    pub loop_end_ticks: u64,
    pub clip_length_ticks: u64,
}

impl ActiveClipState {
    pub fn validate(&self) -> Result<(), ClipLaunchQuantizeError> {
        if self.clip_length_ticks == 0
            || self.loop_start_ticks >= self.loop_end_ticks
            || self.loop_end_ticks > self.clip_length_ticks
        {
            return Err(ClipLaunchQuantizeError::InvalidActiveClipState(
                self.clip_id,
            ));
        }
        Ok(())
    }

    pub fn playhead_at(&self, transport_tick: u64) -> u64 {
        let elapsed = transport_tick.saturating_sub(self.started_at_tick);
        let raw = self.initial_phase_ticks.saturating_add(elapsed);
        let loop_len = self.loop_end_ticks.saturating_sub(self.loop_start_ticks);
        if loop_len == 0 {
            return 0;
        }
        if raw < self.loop_end_ticks {
            raw
        } else {
            let offset_from_start = raw.saturating_sub(self.loop_start_ticks);
            self.loop_start_ticks
                .saturating_add(offset_from_start % loop_len)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResolvedQuantization {
    pub quantization: LaunchQuantization,
    pub source: QuantizeSource,
    pub step_ticks: u64,
    pub legato_enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchScheduleResult {
    pub clip_id: u64,
    pub track_id: u64,
    pub requested_tick: u64,
    pub scheduled_tick: u64,
    pub wait_ticks: u64,
    pub wait_seconds: f64,
    pub quantization: LaunchQuantization,
    pub source: QuantizeSource,
    pub align_mode: BoundaryAlignMode,
    pub snapped_early: bool,
    pub exact_boundary_hit: bool,
    pub legato_applied: bool,
    pub start_offset_ticks: u64,
    pub phase_preserved_from_clip_id: Option<u64>,
    pub bar_index: u64,
    pub beat_in_bar: u16,
    pub tick_in_beat: u64,
}

#[derive(Clone, Debug)]
pub struct LaunchGridPlanner {
    config: GlobalLaunchGridConfig,
    tracks: BTreeMap<u64, TrackLaunchSpec>,
    clips: BTreeMap<u64, ClipLaunchSpec>,
    active_by_track: BTreeMap<u64, ActiveClipState>,
}

impl LaunchGridPlanner {
    pub fn new(config: GlobalLaunchGridConfig) -> Result<Self, ClipLaunchQuantizeError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            active_by_track: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &GlobalLaunchGridConfig {
        &self.config
    }

    pub fn set_global_quantization(
        &mut self,
        quantization: LaunchQuantization,
    ) -> Result<(), ClipLaunchQuantizeError> {
        let mut next = self.config.clone();
        next.global_quantization = quantization;
        let step = next
            .global_quantization
            .step_ticks(next.ppq, next.time_signature)?;
        if step > 0 && next.early_tolerance_ticks > step / 2 {
            next.early_tolerance_ticks = step / 2;
        }
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn register_track(
        &mut self,
        track: TrackLaunchSpec,
    ) -> Result<(), ClipLaunchQuantizeError> {
        if self.tracks.contains_key(&track.track_id) {
            return Err(ClipLaunchQuantizeError::DuplicateTrackId(track.track_id));
        }
        self.tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn register_clip(&mut self, clip: ClipLaunchSpec) -> Result<(), ClipLaunchQuantizeError> {
        clip.validate()?;
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(ClipLaunchQuantizeError::TrackNotFound(clip.track_id));
        }
        if self.clips.contains_key(&clip.clip_id) {
            return Err(ClipLaunchQuantizeError::DuplicateClipId(clip.clip_id));
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn set_active_clip(
        &mut self,
        state: ActiveClipState,
    ) -> Result<(), ClipLaunchQuantizeError> {
        state.validate()?;
        if let Some(clip) = self.clips.get(&state.clip_id) {
            if clip.track_id != state.track_id {
                return Err(ClipLaunchQuantizeError::ActiveClipTrackMismatch {
                    clip_id: state.clip_id,
                    clip_track_id: clip.track_id,
                    active_track_id: state.track_id,
                });
            }
        } else {
            return Err(ClipLaunchQuantizeError::ClipNotFound(state.clip_id));
        }
        self.active_by_track.insert(state.track_id, state);
        Ok(())
    }

    pub fn active_clip(&self, track_id: u64) -> Option<&ActiveClipState> {
        self.active_by_track.get(&track_id)
    }

    pub fn resolve_quantization(
        &self,
        clip_id: u64,
    ) -> Result<ResolvedQuantization, ClipLaunchQuantizeError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(ClipLaunchQuantizeError::ClipNotFound(clip_id))?;
        let track = self
            .tracks
            .get(&clip.track_id)
            .ok_or(ClipLaunchQuantizeError::TrackNotFound(clip.track_id))?;

        let (quantization, source) = if let Some(q) = clip.quantization_override {
            (q, QuantizeSource::ClipOverride)
        } else if let Some(q) = track.quantization_override {
            (q, QuantizeSource::TrackOverride)
        } else {
            (
                self.config.global_quantization,
                QuantizeSource::GlobalDefault,
            )
        };

        let step_ticks = quantization.step_ticks(self.config.ppq, self.config.time_signature)?;
        let legato_enabled = if clip.legato.enabled {
            true
        } else if let Some(track_legato) = track.legato_override {
            track_legato
        } else {
            self.config.default_legato.enabled
        };

        Ok(ResolvedQuantization {
            quantization,
            source,
            step_ticks,
            legato_enabled,
        })
    }

    pub fn compute_aligned_tick(
        &self,
        requested_tick: u64,
        step_ticks: u64,
    ) -> Result<(u64, bool, bool), ClipLaunchQuantizeError> {
        if step_ticks == 0 {
            return Ok((requested_tick, true, false));
        }
        let remainder = requested_tick % step_ticks;
        if remainder == 0 {
            return match self.config.align_mode {
                BoundaryAlignMode::NextBoundary => {
                    let next = requested_tick
                        .checked_add(step_ticks)
                        .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow)?;
                    Ok((next, true, false))
                }
                BoundaryAlignMode::ExactOrNext | BoundaryAlignMode::SnapWithEarlyTolerance => {
                    Ok((requested_tick, true, false))
                }
            };
        }

        let distance_to_prev = remainder;
        let distance_to_next = step_ticks - remainder;
        let next_tick = requested_tick
            .checked_add(distance_to_next)
            .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow)?;

        match self.config.align_mode {
            BoundaryAlignMode::NextBoundary | BoundaryAlignMode::ExactOrNext => {
                Ok((next_tick, false, false))
            }
            BoundaryAlignMode::SnapWithEarlyTolerance => {
                let effective_tolerance = self.config.early_tolerance_ticks.min(step_ticks / 2);
                if distance_to_prev <= effective_tolerance {
                    let prev_tick = requested_tick - distance_to_prev;
                    Ok((prev_tick, false, true))
                } else {
                    Ok((next_tick, false, false))
                }
            }
        }
    }

    pub fn compute_legato_offset(
        &self,
        target: &ClipLaunchSpec,
        active: Option<&ActiveClipState>,
        scheduled_tick: u64,
        legato_enabled: bool,
    ) -> Result<(u64, bool, Option<u64>), ClipLaunchQuantizeError> {
        if !legato_enabled {
            return Ok((0, false, None));
        }
        let Some(prev) = active else {
            return Ok((0, false, None));
        };
        let preserve = target.legato.preserve_offset || self.config.default_legato.preserve_offset;
        if !preserve {
            return Ok((0, false, None));
        }

        let prev_playhead = prev.playhead_at(scheduled_tick);
        let loop_len = target.loop_len();
        let wrap = target.legato.wrap_to_loop || self.config.default_legato.wrap_to_loop;
        let offset = if wrap && loop_len > 0 {
            let relative = prev_playhead % loop_len;
            target.loop_start_ticks.saturating_add(relative)
        } else {
            prev_playhead.min(target.clip_length_ticks.saturating_sub(1))
        };
        Ok((offset, true, Some(prev.clip_id)))
    }

    pub fn position_from_tick(
        &self,
        tick: u64,
    ) -> Result<(u64, u16, u64), ClipLaunchQuantizeError> {
        let bar_ticks = self.config.time_signature.bar_ticks(self.config.ppq)?;
        let beat_ticks = self.config.time_signature.beat_ticks(self.config.ppq)?;
        let bar_index = tick / bar_ticks;
        let rem_bar = tick % bar_ticks;
        let beat_in_bar_u64 = rem_bar / beat_ticks;
        let beat_in_bar = u16::try_from(beat_in_bar_u64)
            .map_err(|_| ClipLaunchQuantizeError::TickArithmeticOverflow)?;
        let tick_in_beat = rem_bar % beat_ticks;
        Ok((bar_index, beat_in_bar, tick_in_beat))
    }

    pub fn schedule_launch(
        &self,
        clip_id: u64,
        requested_tick: u64,
    ) -> Result<LaunchScheduleResult, ClipLaunchQuantizeError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(ClipLaunchQuantizeError::ClipNotFound(clip_id))?;
        let resolved = self.resolve_quantization(clip_id)?;
        let (scheduled_tick, exact_boundary_hit, snapped_early) =
            self.compute_aligned_tick(requested_tick, resolved.step_ticks)?;
        let wait_ticks = scheduled_tick.saturating_sub(requested_tick);
        let wait_seconds =
            (wait_ticks as f64) * 60.0 / (self.config.bpm * f64::from(self.config.ppq));
        let active = self.active_by_track.get(&clip.track_id);
        let (start_offset_ticks, legato_applied, phase_preserved_from_clip_id) =
            self.compute_legato_offset(clip, active, scheduled_tick, resolved.legato_enabled)?;
        let (bar_index, beat_in_bar, tick_in_beat) = self.position_from_tick(scheduled_tick)?;

        Ok(LaunchScheduleResult {
            clip_id,
            track_id: clip.track_id,
            requested_tick,
            scheduled_tick,
            wait_ticks,
            wait_seconds,
            quantization: resolved.quantization,
            source: resolved.source,
            align_mode: self.config.align_mode,
            snapped_early,
            exact_boundary_hit,
            legato_applied,
            start_offset_ticks,
            phase_preserved_from_clip_id,
            bar_index,
            beat_in_bar,
            tick_in_beat,
        })
    }

    pub fn schedule_and_commit(
        &mut self,
        clip_id: u64,
        requested_tick: u64,
    ) -> Result<LaunchScheduleResult, ClipLaunchQuantizeError> {
        let result = self.schedule_launch(clip_id, requested_tick)?;
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(ClipLaunchQuantizeError::ClipNotFound(clip_id))?;
        let new_state = ActiveClipState {
            clip_id: clip.clip_id,
            track_id: clip.track_id,
            started_at_tick: result.scheduled_tick,
            initial_phase_ticks: result.start_offset_ticks,
            loop_start_ticks: clip.loop_start_ticks,
            loop_end_ticks: clip.loop_end_ticks,
            clip_length_ticks: clip.clip_length_ticks,
        };
        new_state.validate()?;
        self.active_by_track.insert(clip.track_id, new_state);
        Ok(result)
    }

    pub fn grid_boundaries_in_range(
        &self,
        start_tick: u64,
        end_tick: u64,
        quantization: LaunchQuantization,
    ) -> Result<Vec<u64>, ClipLaunchQuantizeError> {
        if start_tick > end_tick {
            return Err(ClipLaunchQuantizeError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        let step = quantization.step_ticks(self.config.ppq, self.config.time_signature)?;
        if step == 0 {
            return Ok(Vec::new());
        }
        let rem = start_tick % step;
        let mut cursor = if rem == 0 {
            start_tick
        } else {
            start_tick
                .checked_add(step - rem)
                .ok_or(ClipLaunchQuantizeError::TickArithmeticOverflow)?
        };
        let mut points = Vec::new();
        while cursor <= end_tick {
            points.push(cursor);
            match cursor.checked_add(step) {
                Some(next) => cursor = next,
                None => break,
            }
        }
        Ok(points)
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = hash_u32(h, self.config.ppq);
        h = hash_u64(h, self.config.bpm.to_bits());
        h = hash_u16(h, self.config.time_signature.numerator);
        h = hash_u16(h, self.config.time_signature.denominator);
        h = hash_u8(h, self.config.global_quantization.code());
        h = hash_u8(h, self.config.align_mode.code());
        h = hash_u64(h, self.config.early_tolerance_ticks);
        h = hash_bool(h, self.config.default_legato.enabled);
        h = hash_bool(h, self.config.default_legato.preserve_offset);
        h = hash_bool(h, self.config.default_legato.wrap_to_loop);

        for track in self.tracks.values() {
            h = hash_u64(h, track.track_id);
            h = hash_opt_u8(h, track.quantization_override.map(|q| q.code()));
            h = hash_opt_bool(h, track.legato_override);
        }

        for clip in self.clips.values() {
            h = hash_u64(h, clip.clip_id);
            h = hash_u64(h, clip.track_id);
            h = hash_opt_u8(h, clip.quantization_override.map(|q| q.code()));
            h = hash_u8(h, clip.launch_mode.code());
            h = hash_bool(h, clip.legato.enabled);
            h = hash_bool(h, clip.legato.preserve_offset);
            h = hash_bool(h, clip.legato.wrap_to_loop);
            h = hash_u64(h, clip.loop_start_ticks);
            h = hash_u64(h, clip.loop_end_ticks);
            h = hash_u64(h, clip.clip_length_ticks);
        }

        for active in self.active_by_track.values() {
            h = hash_u64(h, active.clip_id);
            h = hash_u64(h, active.track_id);
            h = hash_u64(h, active.started_at_tick);
            h = hash_u64(h, active.initial_phase_ticks);
            h = hash_u64(h, active.loop_start_ticks);
            h = hash_u64(h, active.loop_end_ticks);
            h = hash_u64(h, active.clip_length_ticks);
        }
        h
    }
}

fn validate_ppq(ppq: u32) -> Result<(), ClipLaunchQuantizeError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(ClipLaunchQuantizeError::InvalidPpq(ppq));
    }
    Ok(())
}

fn hash_u8(mut state: u64, value: u8) -> u64 {
    state ^= u64::from(value);
    state.wrapping_mul(FNV_PRIME)
}

fn hash_bool(state: u64, value: bool) -> u64 {
    hash_u8(state, u8::from(value))
}

fn hash_opt_u8(state: u64, value: Option<u8>) -> u64 {
    match value {
        Some(v) => hash_u8(hash_u8(state, 1), v),
        None => hash_u8(state, 0),
    }
}

fn hash_opt_bool(state: u64, value: Option<bool>) -> u64 {
    hash_opt_u8(state, value.map(u8::from))
}

fn hash_u16(state: u64, value: u16) -> u64 {
    let mut s = state;
    for byte in value.to_le_bytes() {
        s = hash_u8(s, byte);
    }
    s
}

fn hash_u32(state: u64, value: u32) -> u64 {
    let mut s = state;
    for byte in value.to_le_bytes() {
        s = hash_u8(s, byte);
    }
    s
}

fn hash_u64(state: u64, value: u64) -> u64 {
    let mut s = state;
    for byte in value.to_le_bytes() {
        s = hash_u8(s, byte);
    }
    s
}

#[cfg(test)]
mod tests;
